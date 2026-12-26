import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  DeviceInfo, AppSettings, StorageStats, SyncedMediaItem, DeviceScanUpdate, SyncProgressEvent,
} from "../types";

export const tauriApi = {
  getDevices: () => invoke<DeviceInfo[]>("get_devices"),
  getAppSettings: () => invoke<AppSettings>("get_app_settings"),
  updateAppSetting: (key: string, value: string) =>
    invoke<boolean>("update_app_setting", { key, value }),
  getStorageStats: () => invoke<StorageStats>("get_storage_stats"),
  getRecentMedia: (limit: number) => invoke<SyncedMediaItem[]>("get_recent_media", { limit }),
  getVaultGallery: (deviceId?: string, favoritesOnly?: boolean) =>
    invoke<SyncedMediaItem[]>("get_vault_gallery", { deviceId, favoritesOnly }),
  toggleMediaFavorite: (mediaId: number) => invoke<boolean>("toggle_media_favorite", { mediaId }),
  clearSyncHistory: () => invoke<boolean>("clear_sync_history"),
  browseDeviceMedia: (deviceId: string, refresh = false) =>
    invoke<boolean>("browse_device_media", { deviceId, refresh }),
  pollDeviceMedia: (deviceId: string, generation: number, offset: number) =>
    invoke<DeviceScanUpdate>("poll_device_media", { deviceId, generation, offset }),
  loadDeviceThumbnails: (deviceId: string, generation: number, paths: string[]) =>
    invoke<Record<string, string>>("load_device_thumbnails", { deviceId, generation, paths }),
  unsyncMediaItem: (deviceId: string, remotePath: string) =>
    invoke<boolean>("unsync_media_item", { deviceId, remotePath }),
  startSync: (deviceId: string, selectedPaths?: string[]) =>
    invoke<SyncProgressEvent>("start_sync", { deviceId, selectedPaths }),
  cancelSync: () => invoke<void>("cancel_sync"),
  chooseBackupFolder: () => invoke<string | null>("choose_backup_folder"),
  openVaultMedia: (id: number, reveal = false) => invoke<void>("open_vault_media", { id, reveal }),
  openPath: (path: string) => invoke<void>("open_backup_path", { path }),
  listenTraySyncTrigger: (callback: () => void) => listen("tray://trigger-sync", callback),
  listenSyncProgress: (callback: (event: SyncProgressEvent) => void) =>
    listen<SyncProgressEvent>("sync://progress", (event) => callback(event.payload)),
};
