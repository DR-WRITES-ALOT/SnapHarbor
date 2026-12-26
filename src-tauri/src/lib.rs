mod backup;
mod db;
mod device_library;
mod preview;
mod sync_engine;
mod wpd;

use db::{StorageStats, SyncedMediaItem};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use sync_engine::SyncProgressEvent;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use wpd::DeviceInfo;

// Shared application state
pub struct AppState {
    db_conn: Mutex<Option<rusqlite::Connection>>,
    backup: Mutex<()>,
    device_io: Mutex<()>,
    cancel_backup: AtomicBool,
    cancel_browse: AtomicBool,
    inventory: Mutex<device_library::Inventory>,
    thumbnail_io: Mutex<()>,
    instance: Mutex<Option<std::fs::File>>,
}

impl AppState {
    fn with_db<T>(
        &self,
        operation: impl FnOnce(&mut rusqlite::Connection) -> rusqlite::Result<T>,
    ) -> Result<T, String> {
        let mut guard = self.db_conn.lock().map_err(|e| e.to_string())?;
        operation(guard.as_mut().ok_or("Database not initialized")?).map_err(|e| e.to_string())
    }
}

#[tauri::command]
async fn get_devices(app: AppHandle) -> Result<Vec<DeviceInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let devices = wpd::get_connected_devices()?;
        app.state::<AppState>()
            .inventory
            .lock()
            .unwrap()
            .retain_connected(&devices);
        Ok(devices)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(windows)]
fn startup_key() -> std::io::Result<winreg::RegKey> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_READ | KEY_WRITE,
    )
}

#[cfg(windows)]
fn set_start_at_login(enabled: bool) -> std::io::Result<()> {
    let key = startup_key()?;
    if enabled {
        let exe = std::env::current_exe()?;
        key.set_value("SnapHarbor", &format!("\"{}\" --background", exe.display()))
    } else {
        match key.delete_value("SnapHarbor") {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

fn starts_at_login() -> bool {
    #[cfg(windows)]
    {
        startup_key()
            .and_then(|key| key.get_value::<String, _>("SnapHarbor"))
            .is_ok()
    }
    #[cfg(not(windows))]
    false
}

#[tauri::command]
fn get_app_settings(state: State<'_, AppState>) -> Result<HashMap<String, String>, String> {
    let lock = state.db_conn.lock().map_err(|e| e.to_string())?;
    let conn = lock.as_ref().ok_or("Database not initialized")?;

    let keys = [
        "destination_folder",
        "theme",
        "auto_sync_on_connect",
        "auto_sync_interval_mins",
        "min_battery_threshold",
        "sound_alerts_enabled",
        "enable_notifications",
        "minimize_to_tray",
    ];

    let mut map = HashMap::new();
    for k in keys {
        let val = db::get_setting(conn, k, "");
        map.insert(k.to_string(), val);
    }

    map.insert("start_at_login".into(), starts_at_login().to_string());
    Ok(map)
}

#[tauri::command]
fn update_app_setting(
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> Result<bool, String> {
    if key == "theme" && !matches!(value.as_str(), "system" | "light" | "dark") {
        return Err("Choose System, Light, or Dark.".into());
    }
    if key == "destination_folder" {
        let path = std::path::Path::new(&value);
        if !path.is_absolute() || path.parent().is_none() {
            return Err("Choose a dedicated, absolute folder for the vault.".into());
        }
    }
    if key == "start_at_login" {
        #[cfg(windows)]
        {
            set_start_at_login(value == "true").map_err(|e| e.to_string())?;
            return Ok(true);
        }
        #[cfg(not(windows))]
        return Err("Start at sign-in is only available on Windows.".into());
    }
    let lock = state.db_conn.lock().map_err(|e| e.to_string())?;
    let conn = lock.as_ref().ok_or("Database not initialized")?;

    db::set_setting(conn, &key, &value).map_err(|e| e.to_string())?;
    if key == "destination_folder" {
        state.cancel_browse.store(true, Ordering::Relaxed);
        state.inventory.lock().unwrap().invalidate();
    }
    Ok(true)
}

#[tauri::command]
fn get_storage_stats(state: State<'_, AppState>) -> Result<StorageStats, String> {
    let lock = state.db_conn.lock().map_err(|e| e.to_string())?;
    let conn = lock.as_ref().ok_or("Database not initialized")?;

    db::get_storage_stats(conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_recent_media(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<SyncedMediaItem>, String> {
    let lock = state.db_conn.lock().map_err(|e| e.to_string())?;
    let conn = lock.as_ref().ok_or("Database not initialized")?;

    db::get_recent_synced_media(conn, limit.unwrap_or(24)).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_vault_gallery(
    app: AppHandle,
    device_id: Option<String>,
    favorites_only: Option<bool>,
) -> Result<Vec<SyncedMediaItem>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let records = state.with_db(|conn| {
            db::get_gallery(conn, device_id.as_deref(), favorites_only.unwrap_or(false))
        })?;
        let mut by_path = HashMap::<PathBuf, usize>::new();
        let mut gallery: Vec<SyncedMediaItem> = Vec::new();
        for mut item in records {
            let Ok(path) = Path::new(&item.local_path).canonicalize() else {
                continue;
            };
            if !path.is_file() {
                continue;
            }
            if let Some(index) = by_path.get(&path) {
                let entry = &mut gallery[*index];
                for folder in item.folders {
                    if !entry.folders.contains(&folder) {
                        entry.folders.push(folder);
                    }
                }
                continue;
            }
            item.local_path = dunce::simplified(&path).to_string_lossy().into_owned();
            by_path.insert(path, gallery.len());
            gallery.push(item);
        }
        Ok(gallery)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_backup_path(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    let destination = state.with_db(|conn| Ok(db::get_setting(conn, "destination_folder", "")))?;
    if path == destination {
        let path = Path::new(&path);
        if !path.is_absolute() || path.parent().is_none() {
            return Err("Choose a dedicated, absolute backup folder first.".into());
        }
        std::fs::create_dir_all(path).map_err(|e| e.to_string())?;
        return app
            .opener()
            .open_path(path.to_string_lossy().into_owned(), None::<String>)
            .map_err(|e| e.to_string());
    }
    Err("Choose a backup folder before opening it.".into())
}

#[tauri::command]
fn open_vault_media(app: AppHandle, id: i64, reveal: bool) -> Result<(), String> {
    let canonical = preview::indexed_path(&app, id)?;
    let path = dunce::simplified(&canonical);
    if reveal {
        app.opener()
            .reveal_item_in_dir(path)
            .map_err(|error| error.to_string())
    } else {
        app.opener()
            .open_path(path.to_string_lossy().into_owned(), None::<String>)
            .map_err(|error| error.to_string())
    }
}

#[tauri::command]
async fn choose_backup_folder(window: tauri::WebviewWindow) -> Option<String> {
    #[cfg(windows)]
    {
        rfd::AsyncFileDialog::new()
            .set_parent(&window)
            .set_title("Choose the SnapHarbor backup folder")
            .pick_folder()
            .await
            .map(|folder| folder.path().to_string_lossy().into_owned())
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        None
    }
}

#[tauri::command]
fn toggle_media_favorite(state: State<'_, AppState>, media_id: i64) -> Result<bool, String> {
    let lock = state.db_conn.lock().map_err(|e| e.to_string())?;
    let conn = lock.as_ref().ok_or("Database not initialized")?;

    db::toggle_favorite(conn, media_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn unsync_media_item(
    state: State<'_, AppState>,
    device_id: String,
    remote_path: String,
) -> Result<bool, String> {
    let _guard = state.backup.try_lock().map_err(|_| backup::BUSY)?;
    let lock = state.db_conn.lock().map_err(|e| e.to_string())?;
    let conn = lock.as_ref().ok_or("Database not initialized")?;

    db::unsync_media_by_remote_path(conn, &device_id, &remote_path).map_err(|e| e.to_string())?;
    state.cancel_browse.store(true, Ordering::Relaxed);
    state.inventory.lock().unwrap().invalidate();
    Ok(true)
}

#[tauri::command]
fn clear_sync_history(state: State<'_, AppState>) -> Result<bool, String> {
    let _guard = state.backup.try_lock().map_err(|_| backup::BUSY)?;
    let lock = state.db_conn.lock().map_err(|e| e.to_string())?;
    let conn = lock.as_ref().ok_or("Database not initialized")?;

    db::clear_all_sync_history(conn).map_err(|e| e.to_string())?;
    state.cancel_browse.store(true, Ordering::Relaxed);
    state.inventory.lock().unwrap().invalidate();
    Ok(true)
}

#[tauri::command]
async fn browse_device_media(
    app: AppHandle,
    device_id: String,
    refresh: bool,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || backup::browse(&app, &device_id, refresh))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn poll_device_media(
    state: State<'_, AppState>,
    device_id: String,
    generation: u64,
    offset: usize,
) -> device_library::ScanUpdate {
    state
        .inventory
        .lock()
        .unwrap()
        .poll(&device_id, generation, offset)
}

#[tauri::command]
async fn load_device_thumbnails(
    app: AppHandle,
    device_id: String,
    generation: u64,
    paths: Vec<String>,
) -> Result<HashMap<String, String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        backup::device_thumbnails(&app, &device_id, generation, &paths)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn cancel_sync(state: State<'_, AppState>) {
    state.cancel_backup.store(true, Ordering::Relaxed);
}

#[tauri::command]
async fn start_sync(
    app: AppHandle,
    device_id: String,
    selected_paths: Option<Vec<String>>,
) -> Result<SyncProgressEvent, String> {
    tauri::async_runtime::spawn_blocking(move || {
        backup::run(&app, &device_id, selected_paths.as_deref(), false, None)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("harbor-media", |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(preview::respond(&app, request))
            });
        })
        .manage(AppState {
            db_conn: Mutex::new(None),
            backup: Mutex::new(()),
            device_io: Mutex::new(()),
            cancel_backup: AtomicBool::new(false),
            cancel_browse: AtomicBool::new(false),
            inventory: Default::default(),
            thumbnail_io: Mutex::new(()),
            instance: Mutex::new(None),
        })
        .setup(|app| {
            // Setup SQLite Database in app data dir
            let app_data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            std::fs::create_dir_all(&app_data_dir)?;
            let instance = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(app_data_dir.join("snapharbor.lock"))?;
            match instance.try_lock() {
                Ok(()) => {}
                Err(std::fs::TryLockError::WouldBlock) => {
                    app.handle().exit(0);
                    return Ok(());
                }
                Err(std::fs::TryLockError::Error(error)) => return Err(error.into()),
            }
            let state = app.state::<AppState>();
            *state.instance.lock().unwrap() = Some(instance);
            *state.db_conn.lock().unwrap() = Some(db::init_db(app_data_dir.join("autosync.db"))?);

            // Setup System Tray Menu
            let show_item = MenuItem::with_id(app, "show", "Show SnapHarbor", true, None::<&str>)?;
            let sync_item =
                MenuItem::with_id(app, "start_sync", "Start 1-Click Sync", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit SnapHarbor", true, None::<&str>)?;

            let tray_menu = Menu::with_items(app, &[&show_item, &sync_item, &quit_item])?;

            let mut tray = TrayIconBuilder::new();
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.menu(&tray_menu)
                .tooltip("SnapHarbor AutoSync")
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "start_sync" => {
                        let _ = app.emit("tray://trigger-sync", ());
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;
            if std::env::args_os().any(|arg| arg == "--background") {
                if let Some(window) = app.get_webview_window("main") {
                    window.hide()?;
                }
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || backup::watch_devices(handle));
            Ok(())
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let should_minimize = {
                    if let Ok(lock) = state.db_conn.lock() {
                        if let Some(conn) = lock.as_ref() {
                            db::get_setting(conn, "minimize_to_tray", "true") == "true"
                        } else {
                            true
                        }
                    } else {
                        true
                    }
                };

                if should_minimize {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_devices,
            get_app_settings,
            update_app_setting,
            get_storage_stats,
            get_recent_media,
            get_vault_gallery,
            open_backup_path,
            open_vault_media,
            choose_backup_folder,
            toggle_media_favorite,
            browse_device_media,
            poll_device_media,
            load_device_thumbnails,
            clear_sync_history,
            unsync_media_item,
            start_sync,
            cancel_sync
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
