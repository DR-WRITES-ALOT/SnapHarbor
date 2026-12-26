use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use walkdir::WalkDir;

const PART_PREFIX: &str = ".snapharbor-part-";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredMediaFile {
    pub name: String,
    pub source_path: String,
    pub source_folder: String,
    pub file_size_bytes: u64,
    pub created_at: Option<String>,
    pub is_video: bool,
    pub is_media: bool,
    pub is_synced: bool,
    #[serde(skip)]
    pub expected_size: Option<u64>,
    #[serde(skip)]
    pub fingerprint: Option<String>,
    #[serde(skip)]
    pub object_id: Option<String>,
    #[serde(skip)]
    pub persistent_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SyncProgressEvent {
    pub device_id: String,
    pub current_file: String,
    pub source_path: Option<String>,
    pub current_index: usize,
    pub total_files: usize,
    pub percent: u32,
    pub bytes_copied: u64,
    pub total_bytes: u64,
    pub status: String,
    pub completed: bool,
    pub error: Option<String>,
    pub copied: usize,
    pub already_backed_up: usize,
    pub failed: usize,
}

pub fn file_kind(name: &str) -> (bool, bool) {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    let ext = ext.to_ascii_lowercase();
    let video = matches!(
        ext.as_str(),
        "mp4"
            | "mov"
            | "mkv"
            | "avi"
            | "webm"
            | "3gp"
            | "3g2"
            | "m4v"
            | "mts"
            | "m2ts"
            | "mpeg"
            | "mpg"
            | "wmv"
            | "mod"
            | "ts"
    );
    let photo = matches!(
        ext.as_str(),
        "jpg"
            | "jpeg"
            | "png"
            | "heic"
            | "heif"
            | "avif"
            | "webp"
            | "gif"
            | "bmp"
            | "tif"
            | "tiff"
            | "raw"
            | "cr2"
            | "cr3"
            | "nef"
            | "dng"
            | "arw"
            | "orf"
            | "raf"
            | "rw2"
            | "jxl"
    );
    (photo || video, video)
}

#[derive(Default)]
pub struct SourceScan {
    pub files: Vec<DiscoveredMediaFile>,
    unreadable: usize,
    first_error: Option<String>,
}

impl SourceScan {
    pub fn report_error(&mut self, error: String) {
        self.unreadable += 1;
        self.first_error.get_or_insert(error);
    }

    pub fn warning(&self) -> Option<String> {
        self.first_error.as_ref().map(|error| {
            format!(
                "{} items or folders could not be inspected. {error}",
                self.unreadable
            )
        })
    }
}

pub fn scan_directory(
    root: &Path,
    vault: &Path,
    observe: &mut impl FnMut(&DiscoveredMediaFile),
    cancelled: &impl Fn() -> bool,
) -> Result<SourceScan, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    if root.starts_with(vault) {
        return Err("The backup source is inside the vault. Choose another destination.".into());
    }
    let mut scan = SourceScan::default();
    for entry in WalkDir::new(&root).into_iter().filter_entry(|entry| {
        entry.path() != vault
            && !entry.file_name().to_string_lossy().starts_with(PART_PREFIX)
            && !(entry.depth() == 1
                && ["System Volume Information", "$RECYCLE.BIN"]
                    .iter()
                    .any(|name| {
                        entry
                            .file_name()
                            .to_string_lossy()
                            .eq_ignore_ascii_case(name)
                    }))
    }) {
        if cancelled() {
            break;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                scan.report_error(error.to_string());
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                scan.report_error(error.to_string());
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let (is_media, is_video) = file_kind(&name);
        if !is_media {
            continue;
        }
        let relative = entry
            .path()
            .strip_prefix(&root)
            .map_err(|e| e.to_string())?;
        let source_path = relative
            .to_str()
            .ok_or("A source path cannot be represented as text")?;
        let modified = metadata.modified().ok().map(DateTime::<Utc>::from);
        let created = metadata
            .created()
            .ok()
            .map(DateTime::<Utc>::from)
            .or(modified);
        let file = DiscoveredMediaFile {
            name,
            source_path: source_path.to_owned(),
            source_folder: folder_from_source_path(source_path),
            file_size_bytes: metadata.len(),
            created_at: created.map(|date| date.to_rfc3339()),
            is_video,
            is_media,
            is_synced: false,
            expected_size: Some(metadata.len()),
            fingerprint: modified.map(|date| date.to_rfc3339()),
            object_id: None,
            persistent_id: None,
        };
        observe(&file);
        scan.files.push(file);
    }
    Ok(scan)
}

fn check_cancelled(cancelled: &AtomicBool) -> io::Result<()> {
    if cancelled.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Backup stopped by the user",
        ));
    }
    Ok(())
}

fn digest(
    mut source: impl Read,
    mut destination: impl Write,
    cancelled: &AtomicBool,
) -> io::Result<(String, u64)> {
    let mut hasher = Sha256::new();
    let mut bytes = 0;
    let mut buffer = vec![0; 256 * 1024];
    loop {
        check_cancelled(cancelled)?;
        let count = source.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        destination.write_all(&buffer[..count])?;
        hasher.update(&buffer[..count]);
        bytes += count as u64;
    }
    Ok((format!("{:x}", hasher.finalize()), bytes))
}

pub fn safe_component(name: &str) -> String {
    let mut clean = String::new();
    for character in name.chars() {
        if clean.encode_utf16().count() + character.len_utf16() > 200 {
            break;
        }
        clean.push(
            if character.is_control() || "<>:\"/\\|?*".contains(character) {
                '_'
            } else {
                character
            },
        );
    }
    let clean = clean.trim_end_matches([' ', '.']);
    let stem = clean
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    });
    if clean.is_empty() {
        "_".into()
    } else if reserved || clean.starts_with(PART_PREFIX) {
        format!("_{clean}")
    } else {
        clean.into()
    }
}

pub fn folder_from_source_path(path: &str) -> String {
    path.rsplit_once(['/', '\\'])
        .map_or("", |(folder, _)| folder)
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && !part.ends_with(':'))
        .collect::<Vec<_>>()
        .join("/")
}

pub fn destination_path(root: &Path, device: &str, item: &DiscoveredMediaFile) -> PathBuf {
    let mut destination = root.join(safe_component(device));
    for folder in item
        .source_folder
        .split('/')
        .filter(|folder| !folder.is_empty())
    {
        destination.push(safe_component(folder));
    }
    destination.join(safe_component(&item.name))
}

pub struct Vault<'a> {
    cancelled: &'a AtomicBool,
    pub root: PathBuf,
    by_size: HashMap<u64, Vec<PathBuf>>,
    by_hash: HashMap<u64, HashMap<String, PathBuf>>,
}

pub struct VerifiedFile {
    pub path: PathBuf,
    pub hash: String,
    pub bytes: u64,
    pub copied: bool,
}

impl<'a> Vault<'a> {
    pub fn open(root: PathBuf, cancelled: &'a AtomicBool) -> Result<Self, String> {
        let mut by_size = HashMap::<u64, Vec<PathBuf>>::new();
        for entry in WalkDir::new(&root)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|entry| !entry.file_name().to_string_lossy().starts_with(PART_PREFIX))
        {
            check_cancelled(cancelled).map_err(|e| e.to_string())?;
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_type().is_file() {
                let size = entry.metadata().map_err(|e| e.to_string())?.len();
                by_size.entry(size).or_default().push(entry.into_path());
            }
        }
        // Pop in sorted order so the same existing copy is consistently reused.
        for paths in by_size.values_mut() {
            paths.reverse();
        }
        Ok(Self {
            cancelled,
            root,
            by_size,
            by_hash: HashMap::new(),
        })
    }

    pub fn find(&mut self, bytes: u64, hash: &str) -> io::Result<Option<VerifiedFile>> {
        if !self
            .by_hash
            .get(&bytes)
            .is_some_and(|paths| paths.contains_key(hash))
        {
            if let Some(paths) = self.by_size.get_mut(&bytes) {
                while let Some(path) = paths.last() {
                    let file = match File::open(path) {
                        Ok(file) => file,
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {
                            paths.pop();
                            continue;
                        }
                        Err(error) => return Err(error),
                    };
                    let (actual, length) = digest(file, io::sink(), self.cancelled)?;
                    let path = paths.pop().expect("candidate exists");
                    self.by_hash
                        .entry(length)
                        .or_default()
                        .entry(actual.clone())
                        .or_insert(path);
                    if length == bytes && actual == hash {
                        break;
                    }
                }
            }
        }
        Ok(self
            .by_hash
            .get(&bytes)
            .and_then(|paths| paths.get(hash))
            .map(|path| VerifiedFile {
                path: path.clone(),
                hash: hash.into(),
                bytes,
                copied: false,
            }))
    }

    pub fn store(
        &mut self,
        expected: Option<u64>,
        target: &Path,
        mut open: impl FnMut() -> io::Result<Box<dyn Read>>,
    ) -> io::Result<VerifiedFile> {
        let verify_size = |bytes| {
            if expected.is_some_and(|size| size != bytes) {
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Source length changed or the transfer was interrupted",
                ))
            } else {
                Ok(())
            }
        };

        // A duplicate can be verified even if the destination has no room for a second copy.
        if expected.is_some_and(|size| {
            self.by_size
                .get(&size)
                .is_some_and(|paths| !paths.is_empty())
                || self.by_hash.contains_key(&size)
        }) {
            let (hash, bytes) = digest(open()?, io::sink(), self.cancelled)?;
            verify_size(bytes)?;
            if let Some(existing) = self.find(bytes, &hash)? {
                return Ok(existing);
            }
        }

        let parent = target.parent().expect("vault path has a parent");
        let mut directory = self.root.clone();
        let relative = parent.strip_prefix(&self.root).map_err(io::Error::other)?;
        for component in relative.components() {
            directory.push(component);
            match fs::create_dir(&directory) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
            if directory.canonicalize()? != directory {
                return Err(io::Error::other(
                    "Vault subfolder redirects outside the expected path",
                ));
            }
        }

        let mut temporary = tempfile::Builder::new()
            .prefix(PART_PREFIX)
            .tempfile_in(parent)?;
        let (hash, bytes) = digest(open()?, temporary.as_file_mut(), self.cancelled)?;
        verify_size(bytes)?;
        if let Some(existing) = self.find(bytes, &hash)? {
            return Ok(existing);
        }
        temporary.as_file().sync_all()?;
        if digest(File::open(temporary.path())?, io::sink(), self.cancelled)?
            != (hash.clone(), bytes)
        {
            return Err(io::Error::other("The saved file failed verification"));
        }

        let stem = target
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("file");
        let extension = target
            .extension()
            .and_then(|s| s.to_str())
            .map(|ext| format!(".{ext}"))
            .unwrap_or_default();
        let mut path = target.to_owned();
        for suffix in 1.. {
            check_cancelled(self.cancelled)?;
            match temporary.persist_noclobber(&path) {
                Ok(_) => break,
                Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                    temporary = error.file;
                    path = target.with_file_name(format!("{stem}_{suffix}{extension}"));
                }
                Err(error) => return Err(error.error),
            }
        }
        self.by_hash
            .entry(bytes)
            .or_default()
            .insert(hash.clone(), path.clone());
        Ok(VerifiedFile {
            path,
            hash,
            bytes,
            copied: true,
        })
    }
}

pub fn select_files(
    files: Vec<DiscoveredMediaFile>,
    selected: Option<&[String]>,
) -> Result<Vec<DiscoveredMediaFile>, String> {
    let Some(selected) = selected else {
        return Ok(files);
    };
    let selected: HashSet<_> = selected.iter().collect();
    let files: Vec<_> = files
        .into_iter()
        .filter(|file| selected.contains(&file.source_path))
        .collect();
    if files.len() != selected.len() {
        return Err("Some selected files disappeared. Refresh the device and try again.".into());
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn save(vault: &mut Vault<'_>, name: &str, bytes: &'static [u8]) -> VerifiedFile {
        let target = vault.root.join(name);
        vault
            .store(Some(bytes.len() as u64), &target, || {
                Ok(Box::new(Cursor::new(bytes)))
            })
            .unwrap()
    }

    #[test]
    fn adopts_existing_bytes_across_folders_and_names() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().canonicalize().unwrap();
        fs::create_dir(root.join("Old")).unwrap();
        fs::write(root.join("Old/original.jpg"), b"image").unwrap();
        let cancelled = AtomicBool::new(false);
        let mut vault = Vault::open(root.clone(), &cancelled).unwrap();
        let saved = save(&mut vault, "renamed.png", b"image");
        assert!(!saved.copied);
        assert_eq!(saved.path, root.join("Old/original.jpg"));
        assert!(!root.join("renamed.png").exists());
    }

    #[test]
    fn conflicting_names_keep_distinct_contents_and_actual_paths() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().canonicalize().unwrap();
        let cancelled = AtomicBool::new(false);
        let mut vault = Vault::open(root.clone(), &cancelled).unwrap();
        let first = save(&mut vault, "a.jpg", b"one");
        let second = save(&mut vault, "a.jpg", b"two");
        assert_eq!(first.path, root.join("a.jpg"));
        assert_eq!(second.path, root.join("a_1.jpg"));
        assert_eq!(fs::read(first.path).unwrap(), b"one");
        assert_eq!(fs::read(&second.path).unwrap(), b"two");
        assert_eq!(save(&mut vault, "b.jpg", b"two").path, second.path);
    }

    #[test]
    fn missing_or_corrupt_backup_is_restored() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().canonicalize().unwrap();
        let cancelled = AtomicBool::new(false);
        let first = save(
            &mut Vault::open(root.clone(), &cancelled).unwrap(),
            "a.jpg",
            b"good",
        );
        fs::write(&first.path, b"lost").unwrap();
        let mut vault = Vault::open(root, &cancelled).unwrap();
        assert!(vault.find(first.bytes, &first.hash).unwrap().is_none());
        let repaired = save(&mut vault, "a.jpg", b"good");
        assert_ne!(repaired.path, first.path);
        assert_eq!(fs::read(repaired.path).unwrap(), b"good");
    }

    #[test]
    fn short_or_cancelled_transfers_leave_no_file() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().canonicalize().unwrap();
        let cancelled = AtomicBool::new(false);
        let mut vault = Vault::open(root.clone(), &cancelled).unwrap();
        let target = root.join("a.jpg");
        let error = vault
            .store(Some(8), &target, || Ok(Box::new(Cursor::new(b"short"))))
            .err()
            .unwrap();
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        let error = vault
            .store(Some(5), &target, || {
                cancelled.store(true, Ordering::Relaxed);
                Ok(Box::new(Cursor::new(b"short")))
            })
            .err()
            .unwrap();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
        assert_eq!(fs::read_dir(root).unwrap().count(), 0);
    }

    #[test]
    fn only_discovers_media_and_preserves_deep_phone_folders() {
        let folder = tempfile::tempdir().unwrap();
        let vault = tempfile::tempdir().unwrap();
        let deep = folder.path().join("a/b/c/d/e/f/g/h/i/j");
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("same.MOV"), "deep").unwrap();
        fs::write(folder.path().join("same.MOV"), "root").unwrap();
        fs::write(folder.path().join("notes.txt"), "ignored").unwrap();
        let files = scan_directory(folder.path(), vault.path(), &mut |_| {}, &|| false)
            .unwrap()
            .files;
        assert_eq!(files.len(), 2);
        let nested = files
            .iter()
            .find(|file| !file.source_folder.is_empty())
            .unwrap();
        assert!(nested.is_video);
        assert_eq!(nested.source_folder, "a/b/c/d/e/f/g/h/i/j");
        assert_eq!(
            destination_path(vault.path(), "My phone", nested),
            vault.path().join("My phone/a/b/c/d/e/f/g/h/i/j/same.MOV")
        );
        let selection = vec!["same.MOV".to_string()];
        let chosen = select_files(files.clone(), Some(&selection)).unwrap();
        assert_eq!(chosen.len(), 1);
        assert_eq!(chosen[0].source_path, selection[0]);
        assert!(chosen[0].is_media);
        assert!(select_files(files, Some(&["missing".into()])).is_err());
    }

    #[test]
    fn sanitizes_windows_names() {
        assert_eq!(safe_component("CON.jpg"), "_CON.jpg");
        assert_eq!(safe_component(".."), "_");
        assert_eq!(safe_component("phone:/CAMERA?"), "phone__CAMERA_");
        assert_eq!(safe_component("IMG_0001.JPG"), "IMG_0001.JPG");
    }
}
