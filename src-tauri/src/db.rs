use crate::sync_engine::{file_kind, folder_from_source_path};
use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct SyncedMediaItem {
    pub id: i64,
    pub device_id: String,
    pub remote_path: Option<String>,
    pub local_path: String,
    pub file_size_bytes: i64,
    pub file_hash_sha256: String,
    pub media_created_at: Option<String>,
    pub synced_at: String,
    pub deleted_from_phone: bool,
    pub is_favorite: bool,
    pub is_video: bool,
    pub folders: Vec<SourceFolder>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceFolder {
    pub device_id: String,
    pub device_name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageStats {
    pub total_files_synced: i64,
    pub total_bytes_synced: i64,
    pub total_devices_connected: i64,
    pub last_sync_timestamp: Option<String>,
}

pub fn init_db(db_path: PathBuf) -> Result<Connection> {
    let conn = Connection::open(db_path)?;

    // Optimize SQLite
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;
         PRAGMA foreign_keys = ON;",
    )?;

    // Create the devices table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS devices (
            device_id TEXT PRIMARY KEY,
            friendly_name TEXT NOT NULL,
            manufacturer TEXT,
            last_synced_at DATETIME,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        (),
    )?;

    // Create the synced_media table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS synced_media (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            device_id TEXT NOT NULL,
            remote_object_id TEXT,
            remote_path TEXT,
            local_path TEXT NOT NULL,
            file_size_bytes INTEGER NOT NULL,
            file_hash_sha256 TEXT NOT NULL,
            media_created_at DATETIME,
            synced_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            deleted_from_phone INTEGER DEFAULT 0,
            is_favorite INTEGER DEFAULT 0,
            FOREIGN KEY(device_id) REFERENCES devices(device_id)
        )",
        (),
    )?;

    // Safe migration if is_favorite column does not exist
    let _ = conn.execute(
        "ALTER TABLE synced_media ADD COLUMN is_favorite INTEGER DEFAULT 0",
        (),
    );

    // Create indexes for fast lookup
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_media_hash ON synced_media(file_hash_sha256)",
        (),
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_device_remote ON synced_media(device_id, remote_path)",
        (),
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_media_fav ON synced_media(is_favorite)",
        (),
    )?;

    // Create app_settings table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
        (),
    )?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS backup_sources (
            device_id TEXT NOT NULL,
            source_path TEXT NOT NULL,
            vault_root TEXT NOT NULL,
            fingerprint TEXT,
            source_folder TEXT,
            media_id INTEGER NOT NULL REFERENCES synced_media(id) ON DELETE CASCADE,
            PRIMARY KEY (device_id, source_path, vault_root)
        );
        CREATE INDEX IF NOT EXISTS idx_backup_media ON backup_sources(media_id);
        DELETE FROM synced_media WHERE file_hash_sha256 GLOB 'sim_hash_*';",
    )?;

    let has_folder: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('backup_sources') WHERE name = 'source_folder')",
        [],
        |row| row.get(0),
    )?;
    if !has_folder {
        conn.execute(
            "ALTER TABLE backup_sources ADD COLUMN source_folder TEXT",
            [],
        )?;
    }

    // Seed default settings if not existing
    seed_default_settings(&conn)?;

    Ok(conn)
}

fn seed_default_settings(conn: &Connection) -> Result<()> {
    let default_destination = dirs_next_or_default();

    let defaults = [
        ("destination_folder", default_destination.as_str()),
        ("theme", "system"),
        ("auto_sync_on_connect", "false"),
        ("auto_sync_interval_mins", "0"),
        ("min_battery_threshold", "20"),
        ("sound_alerts_enabled", "true"),
        ("enable_notifications", "true"),
        ("minimize_to_tray", "true"),
    ];

    for (key, val) in defaults {
        conn.execute(
            "INSERT OR IGNORE INTO app_settings (key, value) VALUES (?1, ?2)",
            params![key, val],
        )?;
    }

    Ok(())
}

fn dirs_next_or_default() -> String {
    if let Some(user_dirs) = std::env::var_os("USERPROFILE") {
        let mut p = PathBuf::from(user_dirs);
        p.push("Pictures");
        p.push("SnapHarbor");
        return p.to_string_lossy().to_string();
    }
    "./SnapHarbor_Backups".to_string()
}

pub fn get_setting(conn: &Connection, key: &str, default_value: &str) -> String {
    let mut stmt = match conn.prepare("SELECT value FROM app_settings WHERE key = ?1") {
        Ok(s) => s,
        Err(_) => return default_value.to_string(),
    };

    stmt.query_row(params![key], |row| row.get::<_, String>(0))
        .unwrap_or_else(|_| default_value.to_string())
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn register_or_update_device(
    conn: &Connection,
    device_id: &str,
    friendly_name: &str,
    manufacturer: Option<&str>,
) -> Result<()> {
    conn.execute(
        "INSERT INTO devices (device_id, friendly_name, manufacturer, last_synced_at)
         VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP)
         ON CONFLICT(device_id) DO UPDATE SET
            friendly_name = excluded.friendly_name,
            manufacturer = COALESCE(excluded.manufacturer, devices.manufacturer),
            last_synced_at = CURRENT_TIMESTAMP",
        params![device_id, friendly_name, manufacturer],
    )?;
    Ok(())
}

pub struct BackupReceipt {
    pub path: PathBuf,
    pub hash: String,
    pub bytes: u64,
    pub fingerprint: Option<String>,
    pub source_folder: Option<String>,
}

pub fn backup_receipts(
    conn: &Connection,
    device: &str,
    vault: &Path,
) -> Result<std::collections::HashMap<String, BackupReceipt>> {
    let mut stmt = conn.prepare(
        "SELECT source_path, local_path, file_hash_sha256, file_size_bytes, fingerprint, source_folder
         FROM backup_sources JOIN synced_media ON media_id = id
         WHERE backup_sources.device_id = ?1 AND vault_root = ?2",
    )?;
    let rows = stmt.query_map(params![device, vault.to_string_lossy()], |row| {
        Ok((
            row.get(0)?,
            BackupReceipt {
                path: PathBuf::from(row.get::<_, String>(1)?),
                hash: row.get(2)?,
                bytes: row.get(3)?,
                fingerprint: row.get(4)?,
                source_folder: row.get(5)?,
            },
        ))
    })?;
    rows.collect()
}

pub fn unsync_media_by_remote_path(
    conn: &Connection,
    device_id: &str,
    remote_path: &str,
) -> Result<usize> {
    let transaction = conn.unchecked_transaction()?;
    let aliases = transaction.execute(
        "DELETE FROM backup_sources WHERE device_id = ?1 AND source_path = ?2",
        params![device_id, remote_path],
    )?;
    let records = transaction.execute(
        "DELETE FROM synced_media WHERE device_id = ?1 AND remote_path = ?2
         AND NOT EXISTS (SELECT 1 FROM backup_sources WHERE media_id = synced_media.id)",
        params![device_id, remote_path],
    )?;
    transaction.commit()?;
    Ok(aliases + records)
}

pub fn record_verified_file(
    conn: &mut Connection,
    device: &str,
    vault: &Path,
    source: &crate::sync_engine::DiscoveredMediaFile,
    saved: &crate::sync_engine::VerifiedFile,
) -> Result<()> {
    let transaction = conn.transaction()?;
    let path = saved.path.to_string_lossy();
    let existing = {
        let mut stmt = transaction.prepare(
            "SELECT id, local_path FROM synced_media WHERE file_hash_sha256 = ?1
             ORDER BY is_favorite DESC, id",
        )?;
        let candidates = stmt.query_map([&saved.hash], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut found = None;
        for candidate in candidates {
            let (id, name) = candidate?;
            let candidate = Path::new(&name);
            if candidate == saved.path
                || candidate
                    .canonicalize()
                    .is_ok_and(|path| path == saved.path)
            {
                found = Some(id);
                break;
            }
        }
        found
    };
    let previous_receipt = transaction
        .query_row(
            "SELECT media_id FROM backup_sources JOIN synced_media ON media_id = id
         WHERE backup_sources.device_id = ?1 AND source_path = ?2 AND vault_root = ?3
         AND file_hash_sha256 = ?4",
            params![
                device,
                source.source_path,
                vault.to_string_lossy(),
                saved.hash
            ],
            |row| row.get::<_, i64>(0),
        )
        .optional()?;
    let media_id = if let Some(id) = existing.or(previous_receipt) {
        transaction.execute(
            "UPDATE synced_media SET local_path = ?1, file_size_bytes = ?2 WHERE id = ?3",
            params![path, saved.bytes, id],
        )?;
        id
    } else {
        transaction.execute(
            "INSERT INTO synced_media (device_id, remote_object_id, remote_path, local_path,
                file_size_bytes, file_hash_sha256, media_created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                device,
                source.object_id,
                source.source_path,
                path,
                saved.bytes,
                saved.hash,
                source.created_at
            ],
        )?;
        transaction.last_insert_rowid()
    };
    transaction.execute(
        "INSERT INTO backup_sources (device_id, source_path, vault_root, fingerprint, media_id, source_folder)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(device_id, source_path, vault_root) DO UPDATE SET
            fingerprint = excluded.fingerprint, media_id = excluded.media_id, source_folder = excluded.source_folder",
        params![
            device,
            source.source_path,
            vault.to_string_lossy(),
            source.fingerprint,
            media_id,
            source.source_folder
        ],
    )?;
    transaction.commit()
}

pub fn toggle_favorite(conn: &Connection, media_id: i64) -> Result<bool> {
    conn.execute(
        "UPDATE synced_media SET is_favorite = CASE WHEN is_favorite = 1 THEN 0 ELSE 1 END WHERE id = ?1",
        params![media_id],
    )?;

    let mut stmt = conn.prepare("SELECT is_favorite FROM synced_media WHERE id = ?1")?;
    let fav: i32 = stmt
        .query_row(params![media_id], |row| row.get(0))
        .unwrap_or(0);
    Ok(fav == 1)
}

pub fn get_recent_synced_media(conn: &Connection, limit: usize) -> Result<Vec<SyncedMediaItem>> {
    get_synced_media(conn, Some(limit), None, false)
}

pub fn get_synced_media(
    conn: &Connection,
    limit: Option<usize>,
    device_id: Option<&str>,
    favorites_only: bool,
) -> Result<Vec<SyncedMediaItem>> {
    let mut query = String::from(
        "SELECT id, device_id, remote_path, local_path, file_size_bytes, file_hash_sha256, media_created_at, synced_at, deleted_from_phone, COALESCE(is_favorite, 0)
         FROM synced_media
         WHERE (?1 IS NULL OR device_id = ?1) "
    );

    if favorites_only {
        query.push_str(" AND is_favorite = 1 ");
    }

    query.push_str(" ORDER BY id DESC ");

    let mut stmt = conn.prepare(&query)?;

    let rows = stmt.query_map([device_id.filter(|value| !value.is_empty())], |row| {
        let deleted_int: i32 = row.get(8)?;
        let fav_int: i32 = row.get(9)?;
        let local_path: String = row.get(3)?;
        let (is_media, is_video) = file_kind(&local_path);
        let item = SyncedMediaItem {
            id: row.get(0)?,
            device_id: row.get(1)?,
            remote_path: row.get(2)?,
            local_path,
            file_size_bytes: row.get(4)?,
            file_hash_sha256: row.get(5)?,
            media_created_at: row.get(6)?,
            synced_at: row.get(7)?,
            deleted_from_phone: deleted_int == 1,
            is_favorite: fav_int == 1,
            is_video,
            folders: Vec::new(),
        };
        Ok(is_media.then_some(item))
    })?;

    rows.filter_map(Result::transpose)
        .take(limit.unwrap_or(usize::MAX))
        .collect()
}

pub fn get_gallery(
    conn: &Connection,
    device_id: Option<&str>,
    favorites_only: bool,
) -> Result<Vec<SyncedMediaItem>> {
    let mut records = get_synced_media(conn, None, None, favorites_only)?;
    let mut stmt = conn.prepare(
        "SELECT sources.media_id, sources.device_id, devices.friendly_name, sources.source_path, sources.source_folder
         FROM backup_sources sources JOIN devices ON devices.device_id = sources.device_id
         UNION ALL
         SELECT media.id, media.device_id, devices.friendly_name, media.remote_path, NULL
         FROM synced_media media JOIN devices ON devices.device_id = media.device_id
         WHERE NOT EXISTS (SELECT 1 FROM backup_sources WHERE media_id = media.id)",
    )?;
    let folders = stmt.query_map([], |row| {
        let stored: Option<String> = row.get(4)?;
        let raw: Option<String> = row.get(3)?;
        let path = stored.unwrap_or_else(|| folder_from_source_path(raw.as_deref().unwrap_or("")));
        Ok((
            row.get::<_, i64>(0)?,
            SourceFolder {
                device_id: row.get(1)?,
                device_name: row.get(2)?,
                path,
            },
        ))
    })?;
    let mut by_media = HashMap::<i64, Vec<SourceFolder>>::new();
    for row in folders {
        let (media_id, folder) = row?;
        let list = by_media.entry(media_id).or_default();
        if !list.contains(&folder) {
            list.push(folder);
        }
    }
    for item in &mut records {
        item.folders = by_media.remove(&item.id).unwrap_or_default();
    }
    if let Some(device) = device_id {
        records.retain(|item| item.folders.iter().any(|folder| folder.device_id == device));
    }
    Ok(records)
}

pub fn media_path(conn: &Connection, id: i64) -> Result<Option<PathBuf>> {
    conn.query_row(
        "SELECT local_path FROM synced_media WHERE id = ?1",
        [id],
        |row| Ok(PathBuf::from(row.get::<_, String>(0)?)),
    )
    .optional()
}

pub fn clear_all_sync_history(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM synced_media", ())?;
    Ok(())
}

pub fn get_storage_stats(conn: &Connection) -> Result<StorageStats> {
    let total_files: i64 = conn
        .query_row("SELECT COUNT(*) FROM synced_media", (), |row| row.get(0))
        .unwrap_or(0);

    let total_bytes: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(file_size_bytes), 0) FROM synced_media",
            (),
            |row| row.get(0),
        )
        .unwrap_or(0);

    let total_devices: i64 = conn.query_row(
        "SELECT COUNT(*) FROM (SELECT device_id FROM synced_media UNION SELECT device_id FROM backup_sources)",
        (),
        |row| row.get(0),
    )?;

    let last_sync: Option<String> =
        conn.query_row("SELECT MAX(synced_at) FROM synced_media", (), |row| {
            row.get(0)
        })?;

    Ok(StorageStats {
        total_files_synced: total_files,
        total_bytes_synced: total_bytes,
        total_devices_connected: total_devices,
        last_sync_timestamp: last_sync,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync_engine::{DiscoveredMediaFile, VerifiedFile};

    #[test]
    fn identical_sources_share_one_vault_file_and_keep_individual_receipts() {
        let mut conn = init_db(PathBuf::from(":memory:")).unwrap();
        register_or_update_device(&conn, "phone", "Phone", None).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let saved = VerifiedFile {
            path: root.join("backup.jpg"),
            hash: "verified_hash".into(),
            bytes: 4,
            copied: false,
        };
        let mut source = DiscoveredMediaFile {
            name: "first.jpg".into(),
            source_path: "DCIM/first.jpg".into(),
            source_folder: "DCIM".into(),
            file_size_bytes: 4,
            created_at: None,
            is_video: false,
            is_media: true,
            is_synced: false,
            expected_size: Some(4),
            fingerprint: Some("date".into()),
            object_id: None,
            persistent_id: None,
        };
        record_verified_file(&mut conn, "phone", root, &source, &saved).unwrap();
        source.source_path = "Download/second.jpg".into();
        source.source_folder = "Download".into();
        record_verified_file(&mut conn, "phone", root, &source, &saved).unwrap();
        assert_eq!(get_storage_stats(&conn).unwrap().total_files_synced, 1);
        assert_eq!(backup_receipts(&conn, "phone", root).unwrap().len(), 2);
        let gallery = get_gallery(&conn, None, false).unwrap();
        assert_eq!(gallery.len(), 1);
        assert_eq!(gallery[0].folders.len(), 2);
        assert!(gallery[0]
            .folders
            .iter()
            .any(|folder| folder.path == "Download"));
        unsync_media_by_remote_path(&conn, "phone", "DCIM/first.jpg").unwrap();
        assert_eq!(get_storage_stats(&conn).unwrap().total_files_synced, 1);
        assert_eq!(backup_receipts(&conn, "phone", root).unwrap().len(), 1);
        clear_all_sync_history(&conn).unwrap();
        assert!(backup_receipts(&conn, "phone", root).unwrap().is_empty());
    }
}
