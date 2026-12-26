use crate::{db::BackupReceipt, sync_engine::DiscoveredMediaFile};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PendingReason {
    New,
    Changed,
    MissingCopy,
    NeedsCheck,
}

pub fn pending_reason(
    file: &DiscoveredMediaFile,
    receipt: Option<&BackupReceipt>,
) -> Option<PendingReason> {
    let Some(receipt) = receipt else {
        return Some(PendingReason::New);
    };
    if !fs::metadata(&receipt.path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() == receipt.bytes)
    {
        return Some(PendingReason::MissingCopy);
    }
    if file.expected_size.is_some_and(|size| size != receipt.bytes) {
        return Some(PendingReason::Changed);
    }
    match (&file.fingerprint, &receipt.fingerprint) {
        (Some(current), Some(verified)) if current != verified => Some(PendingReason::Changed),
        (Some(_), Some(_)) if file.expected_size.is_some() => None,
        _ => Some(PendingReason::NeedsCheck),
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Change {
    Found {
        file: DiscoveredMediaFile,
        reason: PendingReason,
    },
    Resolved {
        path: String,
    },
}

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    #[default]
    Idle,
    Scanning,
    Ready,
    Error,
}

#[derive(Default)]
struct Scan {
    generation: u64,
    changes: Vec<Change>,
    pending: HashMap<String, usize>,
    status: Status,
    warning: Option<String>,
    inspected: usize,
    saved: usize,
}

#[derive(Serialize)]
pub struct ScanUpdate {
    generation: u64,
    offset: usize,
    changes: Vec<Change>,
    status: Status,
    warning: Option<String>,
    inspected: usize,
    saved: usize,
}

#[derive(Default)]
pub struct Inventory {
    serial: u64,
    devices: HashMap<String, Scan>,
}

impl Inventory {
    pub fn begin(&mut self, device: &str) -> u64 {
        self.serial += 1;
        let saved = self.devices.get(device).map_or(0, |scan| scan.saved);
        self.devices.insert(
            device.into(),
            Scan {
                generation: self.serial,
                status: Status::Scanning,
                saved,
                ..Scan::default()
            },
        );
        self.serial
    }

    pub fn cached(&self, device: &str) -> bool {
        self.devices
            .get(device)
            .is_some_and(|scan| scan.status != Status::Idle)
    }

    pub fn record(
        &mut self,
        device: &str,
        generation: u64,
        inspected: usize,
        files: Vec<(DiscoveredMediaFile, PendingReason)>,
    ) {
        let Some(scan) = self
            .devices
            .get_mut(device)
            .filter(|scan| scan.generation == generation)
        else {
            return;
        };
        scan.inspected = inspected;
        for (file, reason) in files {
            scan.pending
                .insert(file.source_path.clone(), scan.changes.len());
            scan.changes.push(Change::Found { file, reason });
        }
    }

    pub fn finish(
        &mut self,
        device: &str,
        generation: u64,
        result: Result<Option<String>, String>,
        cancelled: bool,
    ) {
        let Some(scan) = self
            .devices
            .get_mut(device)
            .filter(|scan| scan.generation == generation)
        else {
            return;
        };
        (scan.status, scan.warning) = match result {
            _ if cancelled => (Status::Idle, None),
            Ok(warning) => (Status::Ready, warning),
            Err(error) => (Status::Error, Some(error)),
        };
    }

    pub fn resolve(&mut self, device: &str, path: &str, copied: bool) {
        let Some(scan) = self.devices.get_mut(device) else {
            return;
        };
        scan.saved += usize::from(copied);
        if scan.pending.remove(path).is_some() {
            scan.changes.push(Change::Resolved { path: path.into() });
        }
    }

    pub fn poll(&self, device: &str, generation: u64, offset: usize) -> ScanUpdate {
        let Some(scan) = self.devices.get(device) else {
            return ScanUpdate {
                generation: 0,
                offset: 0,
                changes: Vec::new(),
                status: Status::Idle,
                warning: None,
                inspected: 0,
                saved: 0,
            };
        };
        let offset = if generation == scan.generation {
            offset.min(scan.changes.len())
        } else {
            0
        };
        ScanUpdate {
            generation: scan.generation,
            offset: scan.changes.len(),
            changes: scan.changes[offset..].to_vec(),
            status: scan.status,
            warning: scan.warning.clone(),
            inspected: scan.inspected,
            saved: scan.saved,
        }
    }

    pub fn thumbnail_files(
        &self,
        device: &str,
        generation: u64,
        paths: &[String],
    ) -> Vec<DiscoveredMediaFile> {
        let Some(scan) = self
            .devices
            .get(device)
            .filter(|scan| scan.generation == generation)
        else {
            return Vec::new();
        };
        paths
            .iter()
            .take(8)
            .filter_map(|path| {
                let Change::Found { file, .. } = scan.changes.get(*scan.pending.get(path)?)? else {
                    return None;
                };
                Some(file.clone())
            })
            .collect()
    }

    pub fn retain_connected(&mut self, connected: &[crate::wpd::DeviceInfo]) {
        self.devices
            .retain(|id, _| connected.iter().any(|device| &device.id == id));
    }

    pub fn invalidate(&mut self) {
        self.devices.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media(path: &str, fingerprint: Option<&str>) -> DiscoveredMediaFile {
        DiscoveredMediaFile {
            name: "IMG.jpg".into(),
            source_path: path.into(),
            source_folder: "DCIM".into(),
            file_size_bytes: 3,
            created_at: None,
            is_video: false,
            is_media: true,
            is_synced: false,
            expected_size: Some(3),
            fingerprint: fingerprint.map(str::to_owned),
            object_id: None,
            persistent_id: None,
        }
    }

    #[test]
    fn discovery_distinguishes_pending_files_from_missing_metadata_and_backed_up_files() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("copy.jpg");
        let receipt = BackupReceipt {
            path: path.clone(),
            hash: "test".into(),
            bytes: 3,
            fingerprint: Some("old".into()),
            source_folder: None,
        };
        let known = media("DCIM/IMG.jpg", Some("old"));
        assert_eq!(pending_reason(&known, None), Some(PendingReason::New));
        assert_eq!(
            pending_reason(&known, Some(&receipt)),
            Some(PendingReason::MissingCopy)
        );
        fs::write(path, b"abc").unwrap();
        assert_eq!(pending_reason(&known, Some(&receipt)), None);
        assert_eq!(
            pending_reason(&media("DCIM/IMG.jpg", Some("new")), Some(&receipt)),
            Some(PendingReason::Changed)
        );
        assert_eq!(
            pending_reason(&media("DCIM/IMG.jpg", None), Some(&receipt)),
            Some(PendingReason::NeedsCheck)
        );
    }

    #[test]
    fn partial_batches_are_visible_and_resolved_items_cannot_request_thumbnails() {
        let mut inventory = Inventory::default();
        let first = inventory.begin("phone");
        inventory.record(
            "phone",
            first,
            1,
            vec![(media("DCIM/IMG.jpg", None), PendingReason::New)],
        );
        let update = inventory.poll("phone", 0, 0);
        assert!(update.status == Status::Scanning);
        assert_eq!(update.changes.len(), 1);
        let paths = ["DCIM/IMG.jpg".to_owned()];
        assert_eq!(inventory.thumbnail_files("phone", first, &paths).len(), 1);
        inventory.resolve("phone", &paths[0], true);
        assert!(inventory.thumbnail_files("phone", first, &paths).is_empty());
        let update = inventory.poll("phone", first, update.offset);
        assert_eq!(update.saved, 1);
        assert!(matches!(
            update.changes.as_slice(),
            [Change::Resolved { .. }]
        ));
        let second = inventory.begin("phone");
        inventory.record(
            "phone",
            first,
            9,
            vec![(media("stale.jpg", None), PendingReason::New)],
        );
        let update = inventory.poll("phone", first, 2);
        assert_eq!(update.generation, second);
        assert_eq!(update.inspected, 0);
        assert!(update.changes.is_empty());
        assert_eq!(update.saved, 1);
    }
}
