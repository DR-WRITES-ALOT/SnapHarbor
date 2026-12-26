# SnapHarbor

Local USB backup for Windows. SnapHarbor stores one verified copy of each unique file in a vault folder on your PC or another drive.

## Set up automatic backup

1. Install SnapHarbor and choose a dedicated vault folder in **Settings**. Use a drive with enough room for the phone's files.
2. In **Settings**, enable **Auto-Sync on Device Plug-In** and **Start at Windows Sign-In**. Set **Periodic Sync Interval** to 15 minutes if the device stays connected and you want it checked for new files. Closing the window sends SnapHarbor to the tray by default.
3. Connect the unlocked phone with a USB data cable. On Android, choose **File transfer**. If an iPhone prompts you to trust the PC, accept and keep the phone unlocked as needed.
4. Check the dashboard for the number of files saved or already in the vault. If Windows cannot access the phone, SnapHarbor reports the error and retries while the connected device is available. You can also select individual files or run **Back Up Device** to verify them manually.
5. To reclaim space, open your saved files in the vault before removing originals on the phone. SnapHarbor reads the phone over USB and leaves deletion to you.

## Backup coverage

- The default settings include photos, videos, and other files Windows can access over USB. The **Files to Back Up** settings can restrict this to media or exclude videos. Android MTP can expose shared internal storage and an SD card. iPhones commonly expose camera photos and videos over USB. App-private data, messages, system data, and cloud-only items require the phone platform's own backup or export.
- SnapHarbor checks file contents to identify exact duplicates, including files already in the selected vault. Files with the same name and different contents get separate names. It adopts matching existing files and leaves existing vault files in place.
- New files are staged on the destination drive, checked for length when the device reports it, and verified against the bytes read from the source before they are published to the vault. A stopped or interrupted run preserves completed files, and the next run can pick them up from disk.
- Automatic runs reuse source records when a device provides stable file identity and modification metadata, and verify the matching copy in the vault. A manual **Back Up Device** run checks the source bytes again.
- A removable drive can be backed up to a different drive. The vault gallery shows photos and videos. Other backed-up files are available in the vault folder and appear in recent backup history.

## Build on Windows

Install Node.js, Rust stable, and the Visual Studio C++ Build Tools with a Windows SDK, then run:

```powershell
npm ci
npm run tauri dev
npm run tauri build
```

Run the backend tests from a Visual Studio Developer PowerShell after building the frontend:

```powershell
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

[Releases](https://github.com/DR-WRITES-ALOT/SnapHarbor/releases) · [MIT License](LICENSE)
