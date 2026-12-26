# SnapHarbor

A local photo and video backup for Windows with a date-based gallery and albums that mirror your phone folders.

## Set up a backup

1. Open **Settings** and use **Change folder** to choose a dedicated vault on a drive with room for your photos and videos.
2. Connect and unlock the phone. On Android, select **File transfer**. On iPhone, accept **Trust This Computer** if prompted.
3. Open **Device** and select **Back up device** or **Choose files**. To automate future backups, enable **Back up when plugged in** and **Start at Windows sign-in** in Settings. You can also set a periodic check while the device stays connected.
4. Review the backup result and open copies in **Photos** before deleting originals from the phone.

## Device and Vault

- **Device** shows photos and videos that still need a backup or verification. A connection badge appears without interrupting the open view. Open a folder to see its media by date as the scan finds it, with the full phone path underneath the folder name.
- Discovery uses file metadata and backup records. Thumbnails load only for visible items. Some phones or formats provide no embedded preview, in which case the tile shows a photo or video icon.
- **Vault** contains the timeline, backed-up folders, favorites, and the media viewer. Set **Appearance** in Settings to follow Windows, or choose Light or Dark.

## Browse the vault

- **Timeline** groups the backed-up images and videos by their date on the device. Items missing a source date appear under **Unknown date**.
- **Folders** groups files by their original folder and device. New copies are placed in `vault / device / original folder / file`. Existing copies keep their current disk location and appear in albums using the source folders recorded at backup time.
- Identical files share one disk copy. A photo from multiple phone folders can appear in each folder album and once on the main timeline.
- Open a photo or video for a preview, then use the star to add it to **Favorites**. The viewer can open the original in Windows for formats that need a different codec or app.
- New backups include only USB-visible images and videos. A run with inaccessible folders or unverified transfers reports **Backup incomplete** and can reuse completed copies on retry.

## Build on Windows

Install Node.js, Rust stable, and the Visual Studio C++ Build Tools with a Windows SDK.

```powershell
npm ci
npm run tauri dev
npm run tauri build
```

Run the tests from a Visual Studio Developer PowerShell after building the frontend.

```powershell
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

[Releases](https://github.com/DR-WRITES-ALOT/SnapHarbor/releases) · [MIT License](LICENSE)
