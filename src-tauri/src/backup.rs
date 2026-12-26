use crate::sync_engine::{
    destination_path, scan_directory, select_files, DiscoveredMediaFile, SourceScan,
    SyncProgressEvent, Vault,
};
use crate::wpd::{self, DeviceInfo};
use crate::AppState;
use crate::{db, device_library};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub const BUSY: &str = "Another backup is already running.";

struct Options {
    destination: PathBuf,
    min_battery: u32,
    notify: bool,
}

impl Options {
    fn read(conn: &rusqlite::Connection) -> Self {
        Self {
            destination: db::get_setting(conn, "destination_folder", "").into(),
            min_battery: db::get_setting(conn, "min_battery_threshold", "20")
                .parse()
                .unwrap_or(20),
            notify: db::get_setting(conn, "enable_notifications", "true") == "true",
        }
    }
}

enum Source {
    Directory(PathBuf),
    #[cfg(windows)]
    Portable(wpd::PortableSource),
}

impl Source {
    fn connect(device: &DeviceInfo) -> Result<Self, String> {
        if let Some(root) = &device.mount_path {
            return Ok(Self::Directory(PathBuf::from(root)));
        }
        #[cfg(windows)]
        {
            wpd::PortableSource::open(&device.id)
                .map(Self::Portable)
                .map_err(|e| {
                    format!(
                        "Cannot open {}. Unlock it and allow USB file transfer. {e}",
                        device.name
                    )
                })
        }
        #[cfg(not(windows))]
        Err("Windows Portable Devices are only available on Windows.".into())
    }

    fn battery(&self) -> Option<u32> {
        match self {
            Self::Directory(_) => None,
            #[cfg(windows)]
            Self::Portable(source) => source.battery_level(),
        }
    }

    fn scan(
        &self,
        vault: &Path,
        observe: &mut impl FnMut(&DiscoveredMediaFile),
        cancelled: &impl Fn() -> bool,
    ) -> Result<SourceScan, String> {
        let mut scan = match self {
            Self::Directory(root) => {
                if vault.starts_with(root.canonicalize().map_err(|error| error.to_string())?) {
                    return Err(
                        "Choose a backup folder on a different drive from the source.".into(),
                    );
                }
                scan_directory(root, vault, observe, cancelled)?
            }
            #[cfg(windows)]
            Self::Portable(source) => source.scan(observe, cancelled)?,
        };
        scan.files.sort_by(|a, b| a.source_path.cmp(&b.source_path));
        Ok(scan)
    }

    fn reader(&self, file: &DiscoveredMediaFile) -> io::Result<Box<dyn Read>> {
        match self {
            Self::Directory(root) => Ok(Box::new(File::open(root.join(&file.source_path))?)),
            #[cfg(windows)]
            Self::Portable(source) => {
                source.reader(file.object_id.as_deref().ok_or_else(|| {
                    io::Error::other("No readable device object was listed for this file")
                })?)
            }
        }
    }
}

const MAX_THUMBNAIL_SOURCE: u64 = 16 * 1024 * 1024;

fn thumbnail_jpeg(reader: impl Read) -> Option<String> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_THUMBNAIL_SOURCE + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_THUMBNAIL_SOURCE {
        return None;
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits.max_image_width = Some(16_000);
    limits.max_image_height = Some(16_000);
    reader.limits(limits);
    let thumb = reader.decode().ok()?.thumbnail(300, 300).into_rgb8();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 78)
        .encode_image(&thumb)
        .ok()?;
    Some(STANDARD.encode(jpeg))
}

pub fn device_thumbnails(
    app: &AppHandle,
    device_id: &str,
    generation: u64,
    paths: &[String],
) -> Result<HashMap<String, String>, String> {
    let state = app.state::<AppState>();
    let _guard = state
        .thumbnail_io
        .lock()
        .map_err(|error| error.to_string())?;
    let files = state
        .inventory
        .lock()
        .unwrap()
        .thumbnail_files(device_id, generation, paths);
    if files.is_empty() {
        return Ok(HashMap::new());
    }
    let source = Source::connect(&connected_device(device_id)?)?;
    let mut result = HashMap::new();
    for file in files {
        let small_image = !file.is_video
            && file
                .expected_size
                .is_some_and(|size| size <= MAX_THUMBNAIL_SOURCE);
        let thumb = match &source {
            Source::Directory(_) if small_image => {
                source.reader(&file).ok().and_then(thumbnail_jpeg)
            }
            #[cfg(windows)]
            Source::Portable(phone) => phone.thumbnail_object(&file).and_then(|id| {
                phone
                    .thumbnail_reader(&id)
                    .ok()
                    .and_then(thumbnail_jpeg)
                    .or_else(|| {
                        if small_image {
                            phone.reader(&id).ok().and_then(thumbnail_jpeg)
                        } else {
                            None
                        }
                    })
            }),
            _ => None,
        };
        if let Some(thumb) = thumb {
            result.insert(file.source_path, thumb);
        }
    }
    Ok(result)
}

fn connected_device(device_id: &str) -> Result<DeviceInfo, String> {
    wpd::get_connected_devices()?
        .into_iter()
        .find(|device| device.id == device_id)
        .ok_or_else(|| "The device disconnected. Reconnect it and allow file transfer.".into())
}

fn discover(
    state: &AppState,
    device_id: &str,
    source: &Source,
    root: &Path,
    receipts: &HashMap<String, db::BackupReceipt>,
    cancelled: impl Fn() -> bool,
) -> Result<SourceScan, String> {
    let generation = state.inventory.lock().unwrap().begin(device_id);
    let mut inspected = 0;
    let mut changes = Vec::new();
    let mut last_update = Instant::now();
    let scan = source.scan(
        root,
        &mut |file| {
            inspected += 1;
            if let Some(reason) =
                device_library::pending_reason(file, receipts.get(&file.source_path))
            {
                changes.push((file.clone(), reason));
            }
            if inspected == 1
                || changes.len() >= 64
                || last_update.elapsed() >= Duration::from_millis(150)
            {
                state.inventory.lock().unwrap().record(
                    device_id,
                    generation,
                    inspected,
                    std::mem::take(&mut changes),
                );
                last_update = Instant::now();
            }
        },
        &cancelled,
    );
    let mut inventory = state.inventory.lock().unwrap();
    inventory.record(device_id, generation, inspected, changes);
    inventory.finish(
        device_id,
        generation,
        scan.as_ref().map(SourceScan::warning).map_err(Clone::clone),
        cancelled(),
    );
    scan
}

pub fn browse(app: &AppHandle, device_id: &str, refresh: bool) -> Result<bool, String> {
    let state = app.state::<AppState>();
    if !refresh && state.inventory.lock().unwrap().cached(device_id) {
        return Ok(true);
    }
    // A backup may interrupt browsing and use its own enumeration to update the same list.
    let Ok(backup_gate) = state.backup.try_lock() else {
        return Ok(false);
    };
    let Ok(_source_guard) = state.device_io.try_lock() else {
        return Ok(false);
    };
    state.cancel_browse.store(false, Ordering::Relaxed);
    drop(backup_gate);
    let options = state.with_db(|conn| Ok(Options::read(conn)))?;
    let vault = options
        .destination
        .canonicalize()
        .unwrap_or(options.destination);
    let receipts = state.with_db(|conn| db::backup_receipts(conn, device_id, &vault))?;
    let source = match connected_device(device_id).and_then(|device| Source::connect(&device)) {
        Ok(source) => source,
        Err(error) => {
            let mut inventory = state.inventory.lock().unwrap();
            let generation = inventory.begin(device_id);
            inventory.finish(device_id, generation, Err(error), false);
            return Ok(true);
        }
    };
    discover(&state, device_id, &source, &vault, &receipts, || {
        state.cancel_browse.load(Ordering::Relaxed)
    })?;
    Ok(true)
}

pub fn run(
    app: &AppHandle,
    device_id: &str,
    selected: Option<&[String]>,
    automatic: bool,
    last_error: Option<&str>,
) -> Result<SyncProgressEvent, String> {
    let state = app.state::<AppState>();
    let _guard = state.backup.try_lock().map_err(|_| BUSY)?;
    state.cancel_backup.store(false, Ordering::Relaxed);
    state.cancel_browse.store(true, Ordering::Relaxed);
    let options = state.with_db(|conn| Ok(Options::read(conn)))?;
    let mut progress = SyncProgressEvent {
        device_id: device_id.into(),
        status: "Scanning device…".into(),
        ..Default::default()
    };
    emit(app, &progress);
    let _source_guard = state.device_io.lock().map_err(|e| e.to_string())?;
    let result = transfer(
        app,
        &state,
        device_id,
        selected,
        automatic,
        &options,
        &mut progress,
    );
    if let Err(error) = result {
        progress.error = Some(error);
    }
    progress.completed = true;
    progress.status = if progress.error.is_some() {
        if state.cancel_backup.load(Ordering::Relaxed) {
            "Backup stopped".into()
        } else {
            "Backup incomplete".into()
        }
    } else if progress.total_files == 0 {
        "No files found".into()
    } else {
        progress.percent = 100;
        "Backup complete".into()
    };
    emit(app, &progress);
    let changed_error = progress
        .error
        .as_deref()
        .is_some_and(|error| Some(error) != last_error);
    if options.notify && (changed_error || (progress.error.is_none() && progress.copied > 0)) {
        let body = match &progress.error {
            Some(error) => format!("{} · {} saved · {error}", progress.status, progress.copied),
            None => format!(
                "{} saved · {} already in the vault.",
                progress.copied, progress.already_backed_up
            ),
        };
        let _ = app
            .notification()
            .builder()
            .title("SnapHarbor")
            .body(body)
            .show();
    }
    Ok(progress)
}

fn emit(app: &AppHandle, progress: &SyncProgressEvent) {
    let _ = app.emit("sync://progress", progress);
}

fn transfer(
    app: &AppHandle,
    state: &AppState,
    device_id: &str,
    selected: Option<&[String]>,
    automatic: bool,
    options: &Options,
    progress: &mut SyncProgressEvent,
) -> Result<(), String> {
    let device = connected_device(device_id)?;
    let source = Source::connect(&device)?;
    if let Some(level) = source
        .battery()
        .filter(|level| automatic && *level < options.min_battery)
    {
        return Err(format!(
            "Backup paused at {level}% battery. It will retry automatically."
        ));
    }
    if !options.destination.is_absolute() {
        return Err("Choose an absolute backup folder in Settings.".into());
    }
    fs::create_dir_all(&options.destination)
        .map_err(|e| format!("Cannot create the vault: {e}"))?;
    let root = options
        .destination
        .canonicalize()
        .map_err(|e| format!("Cannot open the vault: {e}"))?;
    let receipts = state.with_db(|conn| {
        db::register_or_update_device(
            conn,
            &device.id,
            &device.name,
            device.manufacturer.as_deref(),
        )?;
        db::backup_receipts(conn, &device.id, &root)
    })?;
    let scan = discover(state, device_id, &source, &root, &receipts, || {
        state.cancel_backup.load(Ordering::Relaxed)
    })?;
    if state.cancel_backup.load(Ordering::Relaxed) {
        return Err("Backup stopped by the user.".into());
    }
    let warning = scan.warning();
    let files = select_files(scan.files, selected)?;
    if files.is_empty() {
        if let Some(warning) = warning {
            return Err(warning);
        }
        if device.is_wpd {
            return Err("No photos or videos are visible over USB. Unlock the device and allow file transfer.".into());
        }
        return Ok(());
    }
    progress.total_files = files.len();
    progress.total_bytes = files.iter().map(|file| file.file_size_bytes).sum();
    let mut vault = Vault::open(root, &state.cancel_backup)?;
    let mut first_error = None;
    let mut consecutive_errors = 0;
    let mut last_update = Instant::now() - Duration::from_secs(1);
    for file in &files {
        if state.cancel_backup.load(Ordering::Relaxed) {
            first_error.get_or_insert_with(|| "Backup stopped by the user.".into());
            break;
        }
        progress.current_file.clone_from(&file.name);
        progress.source_path = Some(file.source_path.clone());
        progress.status = format!("Checking {} of {}", progress.current_index + 1, files.len());
        if last_update.elapsed() >= Duration::from_millis(150) {
            emit(app, progress);
            last_update = Instant::now();
        }
        let saved = (|| -> Result<_, String> {
            let verified = match receipts.get(&file.source_path).filter(|receipt| {
                automatic
                    && file.fingerprint.is_some()
                    && file.fingerprint == receipt.fingerprint
                    && file.expected_size == Some(receipt.bytes)
            }) {
                Some(receipt) => vault
                    .find(receipt.bytes, &receipt.hash)
                    .map_err(|e| e.to_string())?,
                None => None,
            };
            let saved = match verified {
                Some(verified) => verified,
                None => {
                    let target = destination_path(&vault.root, &device.name, file);
                    vault
                        .store(file.expected_size, &target, || source.reader(file))
                        .map_err(|e| e.to_string())?
                }
            };
            let same_receipt = receipts.get(&file.source_path).is_some_and(|receipt| {
                receipt.path == saved.path
                    && receipt.hash == saved.hash
                    && receipt.fingerprint == file.fingerprint
                    && receipt.source_folder.as_deref() == Some(&file.source_folder)
            });
            if !same_receipt {
                state.with_db(|conn| {
                    db::record_verified_file(conn, &device.id, &vault.root, file, &saved)
                })?;
            }
            Ok(saved)
        })();
        match saved {
            Ok(saved) => {
                state
                    .inventory
                    .lock()
                    .unwrap()
                    .resolve(device_id, &file.source_path, saved.copied);
                consecutive_errors = 0;
                if saved.copied {
                    progress.copied += 1;
                    progress.bytes_copied += saved.bytes;
                } else {
                    progress.already_backed_up += 1;
                }
            }
            Err(error) => {
                consecutive_errors += 1;
                first_error.get_or_insert_with(|| format!("{}: {error}", file.name));
            }
        }
        progress.current_index += 1;
        progress.percent = (progress.current_index * 100 / files.len()) as u32;
        if consecutive_errors >= 3 && connected_device(device_id).is_err() {
            break;
        }
    }
    progress.failed = files.len() - progress.copied - progress.already_backed_up;
    match (first_error, warning) {
        (Some(error), Some(warning)) => Err(format!(
            "{} files could not be verified. {error} · {warning}",
            progress.failed
        )),
        (Some(error), None) => Err(format!(
            "{} files could not be verified. {error}",
            progress.failed
        )),
        (None, Some(warning)) if selected.is_none() => Err(warning),
        _ => Ok(()),
    }
}

#[derive(Default)]
struct Schedule {
    last_attempt: Option<Instant>,
    error: Option<String>,
    paused: bool,
}

pub fn watch_devices(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut schedule = HashMap::<String, Schedule>::new();
    let mut last_config = None;
    loop {
        // The Rust worker keeps polling when the webview is minimized or suspended.
        std::thread::sleep(Duration::from_secs(4));
        let config = state.with_db(|conn| {
            Ok((
                db::get_setting(conn, "auto_sync_on_connect", "false") == "true",
                db::get_setting(conn, "auto_sync_interval_mins", "0")
                    .parse::<u64>()
                    .unwrap_or(0)
                    .min(1440),
                db::get_setting(conn, "destination_folder", ""),
            ))
        });
        let Ok(config) = config else { continue };
        let (on_connect, interval, ref destination, ..) = config;
        if last_config.as_ref() != Some(&config) {
            schedule.clear();
            last_config = Some(config.clone());
        }
        if !on_connect && interval == 0 {
            continue;
        }
        let Ok(devices) = wpd::get_connected_devices() else {
            continue;
        };
        schedule.retain(|id, _| devices.iter().any(|device| device.id == *id));
        let vault = Path::new(destination).canonicalize().ok();
        for device in devices {
            if device
                .mount_path
                .as_ref()
                .and_then(|path| Path::new(path).canonicalize().ok())
                .zip(vault.as_ref())
                .is_some_and(|(source, vault)| vault.starts_with(source))
            {
                continue;
            }
            let task = schedule.entry(device.id.clone()).or_default();
            if task.paused {
                continue;
            }
            let due = match task.last_attempt {
                None => on_connect || interval > 0,
                Some(at) if task.error.is_some() => at.elapsed() >= Duration::from_secs(60),
                Some(at) => interval != 0 && at.elapsed() >= Duration::from_secs(interval * 60),
            };
            if due {
                if let Ok(result) = run(&app, &device.id, None, true, task.error.as_deref()) {
                    task.paused = result.status == "Backup stopped";
                    task.error = result.error;
                    task.last_attempt = Some(Instant::now());
                }
            }
        }
    }
}
