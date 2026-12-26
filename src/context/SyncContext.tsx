import React, { createContext, useContext, useState, useEffect, useCallback, useRef } from "react";
import type {
  DeviceInfo, AppSettings, SyncedMediaItem, ScanSummary,
  SyncProgressEvent, ToastMessage, DiscoveredMediaFile,
} from "../types";
import { tauriApi } from "../services/tauriApi";
import { soundEffects } from "../services/soundEffects";

interface SyncContextType {
  devices: DeviceInfo[];
  selectedDevice: DeviceInfo | null;
  setSelectedDevice: (device: DeviceInfo) => void;
  settings: AppSettings;
  updateSetting: (key: keyof AppSettings, value: string) => Promise<boolean>;
  recentMedia: SyncedMediaItem[];
  galleryMedia: SyncedMediaItem[];
  galleryLoading: boolean;
  galleryError: string | null;
  scanSummary: ScanSummary | null;
  scanError: string | null;
  isScanning: boolean;
  isSyncing: boolean;
  syncProgress: SyncProgressEvent | null;
  startSync: (selectedFiles?: DiscoveredMediaFile[]) => Promise<void>;
  refreshDevices: () => Promise<void>;
  requestScan: () => void;
  refreshGallery: () => Promise<void>;
  toggleFavorite: (mediaId: number) => Promise<void>;
  unsyncMedia: (deviceId: string, remotePath: string, fileName: string) => Promise<void>;
  clearHistory: () => Promise<void>;
  openDestinationFolder: () => Promise<void>;
  toasts: ToastMessage[];
  addToast: (title: string, description: string, type?: ToastMessage["type"]) => void;
  dismissToast: (id: string) => void;
}

const defaultSettings: AppSettings = {
  destination_folder: "",
  auto_sync_on_connect: "false",
  auto_sync_interval_mins: "0",
  min_battery_threshold: "20",
  sound_alerts_enabled: "true",
  enable_notifications: "true",
  minimize_to_tray: "true",
  start_at_login: "false",
};

const SyncContext = createContext<SyncContextType | undefined>(undefined);

export const SyncProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [selectedId, setSelectedId] = useState<string>();
  const selectedDevice = devices.find((device) => device.id === selectedId) ?? devices[0] ?? null;
  const deviceId = selectedDevice?.id;
  const [settings, setSettings] = useState<AppSettings>(defaultSettings);
  const [recentMedia, setRecentMedia] = useState<SyncedMediaItem[]>([]);
  const [galleryMedia, setGalleryMedia] = useState<SyncedMediaItem[]>([]);
  const [galleryLoading, setGalleryLoading] = useState(true);
  const [galleryError, setGalleryError] = useState<string | null>(null);
  const [scan, setScan] = useState<{ deviceId: string; summary: ScanSummary } | null>(null);
  const [scanError, setScanError] = useState<string | null>(null);
  const [isScanning, setIsScanning] = useState(false);
  const [scanRevision, setScanRevision] = useState(0);
  const [scanDeviceId, setScanDeviceId] = useState<string>();
  const [manualSync, setManualSync] = useState(false);
  const [syncProgress, setSyncProgress] = useState<SyncProgressEvent | null>(null);
  const isSyncing = manualSync || Boolean(syncProgress && !syncProgress.completed);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [deviceError, setDeviceError] = useState<string | null>(null);
  const activeRequest = useRef(false);
  const lastBackupError = useRef(new Map<string, string>());

  const addToast = useCallback(
    (title: string, description: string, type: ToastMessage["type"] = "info") => {
      const id = crypto.randomUUID();
      setToasts((prev) => [...prev, { id, title, description, type }]);
      if (settings.sound_alerts_enabled === "true" && type === "warning") soundEffects.playWarning();
      window.setTimeout(() => setToasts((prev) => prev.filter((toast) => toast.id !== id)), 5000);
    },
    [settings.sound_alerts_enabled],
  );

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((toast) => toast.id !== id));
  }, []);

  const loadDevices = useCallback(async () => {
    try {
      setDevices(await tauriApi.getDevices());
      setDeviceError(null);
    } catch (error) {
      setDeviceError(String(error));
    }
  }, []);

  const refreshDevices = useCallback(async () => {
    await loadDevices();
    setScanRevision((revision) => revision + 1);
  }, [loadDevices]);

  const refreshRecentMedia = useCallback(async () => {
    try {
      setRecentMedia(await tauriApi.getRecentMedia(24));
    } catch (error) {
      console.error("Failed to load backup history", error);
    }
  }, []);

  const refreshGallery = useCallback(async () => {
    try {
      setGalleryMedia(await tauriApi.getVaultGallery());
      setGalleryError(null);
    } catch (error) {
      setGalleryError(String(error));
    } finally {
      setGalleryLoading(false);
    }
  }, []);

  useEffect(() => {
    tauriApi.getAppSettings().then(setSettings).catch(console.error);
    refreshRecentMedia();
    refreshGallery();
  }, [refreshRecentMedia, refreshGallery]);

  useEffect(() => {
    let cancelled = false;
    let timer: number;
    const poll = async () => {
      await loadDevices();
      if (!cancelled) timer = window.setTimeout(poll, 4000);
    };
    void poll();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [loadDevices]);

  const requestScan = useCallback(() => {
    if (deviceId) {
      setScanDeviceId(deviceId);
      setScanRevision((revision) => revision + 1);
    }
  }, [deviceId]);

  useEffect(() => {
    let cancelled = false;
    setScanError(null);
    setScan(null);
    if (!deviceId || scanDeviceId !== deviceId) {
      setIsScanning(false);
      return;
    }
    setIsScanning(true);
    tauriApi.scanDeviceMedia(deviceId).then((summary) => {
      if (!cancelled) setScan({ deviceId, summary });
    }).catch((error) => {
      if (!cancelled) setScanError(String(error));
    }).finally(() => {
      if (!cancelled) setIsScanning(false);
    });
    return () => { cancelled = true; };
  }, [deviceId, scanDeviceId, scanRevision, settings.destination_folder]);

  const updateSetting = async (key: keyof AppSettings, value: string) => {
    try {
      await tauriApi.updateAppSetting(key, value);
      setSettings((prev) => ({ ...prev, [key]: value }));
      return true;
    } catch (error) {
      addToast("Could not save setting", String(error), "error");
      return false;
    }
  };

  const startSync = useCallback(async (selectedFiles?: DiscoveredMediaFile[]) => {
    if (!deviceId || activeRequest.current || isSyncing) return;
    activeRequest.current = true;
    setManualSync(true);
    try {
      await tauriApi.startSync(deviceId, selectedFiles?.map((file) => file.source_path));
    } catch (error) {
      addToast("Could not start backup", String(error), "error");
    } finally {
      activeRequest.current = false;
      setManualSync(false);
    }
  }, [deviceId, isSyncing, addToast]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    tauriApi.listenSyncProgress((progress) => {
      if (disposed) return;
      setSyncProgress(progress);
      if (!progress.completed) return;
      refreshRecentMedia();
      refreshGallery();
      if (progress.device_id === deviceId && (!progress.error || progress.copied > 0)) {
        setScanRevision((revision) => revision + 1);
      }
      if (progress.error) {
        if (lastBackupError.current.get(progress.device_id) !== progress.error || activeRequest.current) {
          addToast("Backup incomplete", progress.error, "error");
        }
        lastBackupError.current.set(progress.device_id, progress.error);
      } else {
        lastBackupError.current.delete(progress.device_id);
        if (progress.copied > 0 || activeRequest.current) {
          const message = progress.total_files
            ? progress.copied + " saved · " + progress.already_backed_up + " already in the vault."
            : "No files matched the current backup settings.";
          addToast(progress.status, message, progress.total_files ? "success" : "info");
          if (progress.copied > 0 && settings.sound_alerts_enabled === "true") soundEffects.playSyncComplete();
        }
      }
    }).then((cleanup) => {
      if (disposed) cleanup();
      else unlisten = cleanup;
    }).catch(console.error);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [addToast, deviceId, refreshRecentMedia, refreshGallery, settings.sound_alerts_enabled]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    tauriApi.listenTraySyncTrigger(() => { void startSync(); }).then((cleanup) => {
      if (disposed) cleanup();
      else unlisten = cleanup;
    }).catch(console.error);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [startSync]);

  const unsyncMedia = async (id: string, remotePath: string, fileName: string) => {
    try {
      await tauriApi.unsyncMediaItem(id, remotePath);
      setScanRevision((revision) => revision + 1);
      await Promise.all([refreshRecentMedia(), refreshGallery()]);
      addToast("Backup record reset", fileName, "info");
    } catch (error) {
      addToast("Could not reset backup record", String(error), "error");
    }
  };

  const toggleFavorite = async (mediaId: number) => {
    try {
      const isFavorite = await tauriApi.toggleMediaFavorite(mediaId);
      const update = (items: SyncedMediaItem[]) => items.map((item) =>
        item.id === mediaId ? { ...item, is_favorite: isFavorite } : item,
      );
      setGalleryMedia(update);
      setRecentMedia(update);
    } catch (error) {
      addToast("Could not update favorite", String(error), "error");
    }
  };

  const clearHistory = async () => {
    try {
      await tauriApi.clearSyncHistory();
      await Promise.all([refreshRecentMedia(), refreshGallery()]);
      setScanRevision((revision) => revision + 1);
      addToast("Backup history cleared", "Vault files are still available.", "info");
    } catch (error) {
      addToast("Could not clear history", String(error), "error");
    }
  };

  const openDestinationFolder = async () => {
    try {
      await tauriApi.openPath(settings.destination_folder);
    } catch (error) {
      addToast("Could not open the vault", String(error), "error");
    }
  };

  return (
    <SyncContext.Provider value={{
      devices, selectedDevice, setSelectedDevice: (device) => setSelectedId(device.id),
      settings, updateSetting, recentMedia, galleryMedia, galleryLoading, galleryError,
      scanSummary: scan?.deviceId === deviceId ? scan?.summary ?? null : null,
      scanError: deviceError ?? scanError, isScanning, isSyncing, syncProgress, startSync,
      refreshDevices, requestScan, refreshGallery, toggleFavorite, unsyncMedia, clearHistory,
      openDestinationFolder, toasts, addToast, dismissToast,
    }}>
      {children}
    </SyncContext.Provider>
  );
};

export const useSync = () => {
  const context = useContext(SyncContext);
  if (!context) throw new Error("useSync must be used within a SyncProvider");
  return context;
};
