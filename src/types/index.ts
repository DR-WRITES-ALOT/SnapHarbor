export interface DeviceInfo {
  id: string;
  name: string;
  manufacturer?: string;
  mount_path?: string;
  is_wpd: boolean;
  is_connected: boolean;
  total_space_bytes?: number;
  free_space_bytes?: number;
  battery_level?: number;
}

export interface DiscoveredMediaFile {
  name: string;
  source_path: string;
  source_folder: string;
  file_size_bytes: number;
  created_at?: string;
  is_video: boolean;
  is_media: boolean;
  local_path?: string;
  is_synced?: boolean;
}

export type PendingReason = "new" | "changed" | "missing_copy" | "needs_check";

export interface PendingMedia {
  file: DiscoveredMediaFile;
  reason: PendingReason;
}

export interface DeviceScanUpdate {
  generation: number;
  offset: number;
  changes: ({ kind: "found" } & PendingMedia | { kind: "resolved"; path: string })[];
  status: "idle" | "scanning" | "ready" | "error";
  warning: string | null;
  inspected: number;
  saved: number;
}

export interface SyncProgressEvent {
  device_id: string;
  current_file: string;
  source_path?: string;
  current_index: number;
  total_files: number;
  percent: number;
  bytes_copied: number;
  total_bytes: number;
  status: string;
  completed: boolean;
  error?: string;
  copied: number;
  already_backed_up: number;
  failed: number;
}

export interface SourceFolder {
  device_id: string;
  device_name: string;
  path: string;
}

export interface SyncedMediaItem {
  id: number;
  device_id: string;
  remote_path?: string;
  local_path: string;
  file_size_bytes: number;
  file_hash_sha256: string;
  media_created_at?: string;
  synced_at: string;
  deleted_from_phone: boolean;
  is_favorite: boolean;
  is_video: boolean;
  folders: SourceFolder[];
}

export interface StorageStats {
  total_files_synced: number;
  total_bytes_synced: number;
  total_devices_connected: number;
  last_sync_timestamp?: string;
}

export type ThemePreference = "system" | "light" | "dark";

export interface AppSettings {
  theme: ThemePreference;
  destination_folder: string;
  auto_sync_on_connect: string;
  auto_sync_interval_mins: string;
  min_battery_threshold: string;
  sound_alerts_enabled: string;
  start_at_login: string;
  enable_notifications: string;
  minimize_to_tray: string;
}

export interface ToastMessage {
  id: string;
  type: "success" | "info" | "warning" | "error";
  title: string;
  description: string;
}
