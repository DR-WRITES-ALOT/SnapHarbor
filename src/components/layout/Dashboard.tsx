import React, { useState, useMemo, useEffect } from "react";
import { AnimatePresence } from "framer-motion";
import {
  CloudUpload,
  Search,
  Check,
  CheckCircle2,
  Loader2,
  Smartphone,
  BatteryMedium,
  HardDrive,
  FolderDown,
  Settings2,
  Video,
  Image as ImageIcon,
  ChevronDown,
  RefreshCw,
  CheckSquare,
  Square,
  Eye,
  Camera,
  Filter,
  File,
  RotateCcw,
} from "lucide-react";
import { GlassCard } from "../ui/GlassCard";
import { MediaPreviewModal } from "../ui/MediaPreviewModal";
import { FolderPickerModal } from "../ui/FolderPickerModal";
import { tauriApi } from "../../services/tauriApi";
import { useSync } from "../../context/SyncContext";

interface DashboardProps {
  onNavigateToSettings?: () => void;
}

export const Dashboard: React.FC<DashboardProps> = () => {
  const {
    devices,
    selectedDevice,
    setSelectedDevice,
    settings,
    scanSummary,
    isScanning,
    isSyncing,
    syncProgress,
    scanError,
    startSync,
    refreshDevices,
    unsyncMedia,
  } = useSync();

  const [searchQuery, setSearchQuery] = useState("");
  const [mediaFilter, setMediaFilter] = useState<"all" | "unsynced" | "photos" | "videos">("all");
  const [showDeviceDropdown, setShowDeviceDropdown] = useState(false);
  const [selectedPaths, setSelectedPaths] = useState<Set<string>>(new Set());
  const [page, setPage] = useState(0);
  const [previewIndex, setPreviewIndex] = useState<number | null>(null);
  const [showFolderPicker, setShowFolderPicker] = useState(false);

  const formatBytes = (bytes: number) => {
    if (!bytes || bytes === 0) return "0 MB";
    const gb = bytes / (1024 * 1024 * 1024);
    if (gb >= 1) return `${gb.toFixed(2)} GB`;
    const mb = bytes / (1024 * 1024);
    return `${mb.toFixed(1)} MB`;
  };

  const filteredMedia = useMemo(() => {
    if (!scanSummary?.files) return [];
    return scanSummary.files.filter((item) => {
      const isSynced = item.is_synced;
      const matchesSearch = item.name.toLowerCase().includes(searchQuery.toLowerCase());

      let matchesFilter = true;
      if (mediaFilter === "unsynced") matchesFilter = !isSynced;
      if (mediaFilter === "photos") matchesFilter = item.is_media && !item.is_video;
      if (mediaFilter === "videos") matchesFilter = item.is_video;

      return matchesSearch && matchesFilter;
    });
  }, [scanSummary, searchQuery, mediaFilter]);

  const unsyncedFiles = useMemo(() => filteredMedia.filter((item) => !item.is_synced), [filteredMedia]);
  const allUnsyncedSelected = unsyncedFiles.length > 0
    && unsyncedFiles.every((item) => selectedPaths.has(item.source_path));

  useEffect(() => {
    setSelectedPaths(new Set());
    setPreviewIndex(null);
  }, [selectedDevice?.id, scanSummary]);

  useEffect(() => { setPage(0); }, [mediaFilter, searchQuery, scanSummary]);

  const toggleSelectIndex = (index: number) => {
    const item = filteredMedia[index];
    if (!item || item.is_synced) return;
    setSelectedPaths((previous) => {
      const next = new Set(previous);
      if (next.has(item.source_path)) next.delete(item.source_path);
      else next.add(item.source_path);
      return next;
    });
  };

  const toggleSelectAll = () => {
    setSelectedPaths((previous) => {
      const next = new Set(previous);
      for (const item of unsyncedFiles) {
        if (allUnsyncedSelected) next.delete(item.source_path);
        else next.add(item.source_path);
      }
      return next;
    });
  };

  const handleSyncClick = () => {
    if (selectedPaths.size > 0) {
      const selected = scanSummary?.files.filter((file) => selectedPaths.has(file.source_path));
      if (selected?.length) void startSync(selected);
    } else {
      void startSync();
    }
  };

  // Keyboard shortcut Ctrl+Enter to start sync
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key === "Enter" && !isSyncing && selectedDevice) {
        e.preventDefault();
        handleSyncClick();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isSyncing, selectedDevice, selectedPaths, scanSummary, startSync]);

  const [stopping, setStopping] = useState(false);
  useEffect(() => { if (!isSyncing) setStopping(false); }, [isSyncing]);

  const currentPercent = syncProgress?.percent ?? 0;
  const unsyncedCount = scanSummary?.unsynced_count ?? 0;
  const pageSize = 120;
  const pageCount = Math.ceil(filteredMedia.length / pageSize);
  const currentPage = Math.min(page, Math.max(0, pageCount - 1));

  return (
    <div className="w-full h-full overflow-y-auto min-h-0 flex-1 p-6 sm:p-10 relative z-10 flex flex-col gap-8 select-none overscroll-contain pb-20">
      {/* Header section */}
      <div className="flex items-center justify-between flex-wrap gap-4">
        <div>
          <h1 className="text-3xl font-semibold tracking-tight text-content-primary">
            Device Media
          </h1>
          <p className="text-sm text-content-secondary mt-1">
            {isScanning
              ? "Scanning connected storage for media..."
              : (scanSummary?.total_discovered ? unsyncedCount === 0 : false)
              ? "All photos and videos from this device are backed up in your vault."
              : `${unsyncedCount} new unsynced item${unsyncedCount === 1 ? "" : "s"} ready for backup`}
          </p>
        </div>

        <div className="flex items-center gap-3 flex-wrap">
          {/* Select All / Deselect Toggle for Unsynced Items */}
          <button
            onClick={toggleSelectAll}
            disabled={unsyncedFiles.length === 0}
            className={`px-3 py-2 rounded-xl border text-xs font-medium flex items-center gap-2 transition-all cursor-pointer ${
              allUnsyncedSelected
                ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                : unsyncedFiles.length === 0
                ? "opacity-50 cursor-not-allowed bg-white/[0.02] border-white/5 text-content-secondary"
                : "bg-white/[0.04] border-white/10 text-content-secondary hover:text-content-primary hover:bg-white/[0.08]"
            }`}
          >
            {allUnsyncedSelected ? <CheckSquare size={14} /> : <Square size={14} />}
            <span>
              {unsyncedFiles.length === 0
                ? "All Backed Up"
                : allUnsyncedSelected
                ? "Deselect Unsynced"
                : `Select All Unsynced (${unsyncedFiles.length})`}
            </span>
          </button>

          {/* Media Type Filter buttons */}
          <div className="flex p-1 rounded-xl bg-white/[0.04] border border-white/10 text-xs">
            <button
              onClick={() => setMediaFilter("all")}
              className={`px-3 py-1.5 rounded-lg transition-colors cursor-pointer ${
                mediaFilter === "all"
                  ? "bg-content-accent text-white font-medium shadow-sm"
                  : "text-content-secondary hover:text-content-primary"
              }`}
            >
              All
            </button>
            <button
              onClick={() => setMediaFilter("unsynced")}
              className={`px-3 py-1.5 rounded-lg transition-colors flex items-center gap-1 cursor-pointer ${
                mediaFilter === "unsynced"
                  ? "bg-content-accent text-white font-medium shadow-sm"
                  : "text-content-secondary hover:text-content-primary"
              }`}
            >
              <Filter size={12} /> Unsynced ({unsyncedCount})
            </button>
            <button
              onClick={() => setMediaFilter("photos")}
              className={`px-3 py-1.5 rounded-lg transition-colors flex items-center gap-1 cursor-pointer ${
                mediaFilter === "photos"
                  ? "bg-content-accent text-white font-medium shadow-sm"
                  : "text-content-secondary hover:text-content-primary"
              }`}
            >
              <ImageIcon size={12} /> Photos
            </button>
            <button
              onClick={() => setMediaFilter("videos")}
              className={`px-3 py-1.5 rounded-lg transition-colors flex items-center gap-1 cursor-pointer ${
                mediaFilter === "videos"
                  ? "bg-content-accent text-white font-medium shadow-sm"
                  : "text-content-secondary hover:text-content-primary"
              }`}
            >
              <Video size={12} /> Videos
            </button>
          </div>

          {/* Search box */}
          <div className="px-4 py-2 flex items-center gap-2 text-sm text-content-secondary rounded-xl w-56 bg-glass border border-white/10 focus-within:border-white/20 transition-all shadow-glass">
            <Search size={16} />
            <input
              type="text"
              placeholder="Search file name..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="bg-transparent border-none outline-none text-content-primary w-full placeholder:text-content-secondary text-xs"
            />
          </div>
        </div>
      </div>

      {/* Device Info & Destination Grid */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* Device Card with Switcher */}
        <GlassCard className="p-6 relative">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-4 min-w-0">
              <div className="w-12 h-12 rounded-2xl bg-content-accent/20 flex items-center justify-center text-content-accent shadow-[0_0_15px_rgba(59,130,246,0.2)] shrink-0">
                {selectedDevice?.mount_path ? <Camera size={24} /> : <Smartphone size={24} />}
              </div>
              <div className="flex flex-col min-w-0">
                <div
                  className="flex items-center gap-2 cursor-pointer group"
                  onClick={() => setShowDeviceDropdown(!showDeviceDropdown)}
                >
                  <span className="text-lg font-medium text-content-primary group-hover:text-content-accent transition-colors truncate">
                    {selectedDevice?.name || "No Device Connected"}
                  </span>
                  <ChevronDown size={16} className="text-content-secondary group-hover:text-content-primary shrink-0" />
                </div>
                <span className="text-xs text-content-secondary flex items-center gap-3 mt-0.5">
                  {selectedDevice?.battery_level && (
                    <span className="flex items-center gap-1">
                      <BatteryMedium size={14} /> {selectedDevice.battery_level}%
                    </span>
                  )}
                  <span className="flex items-center gap-1 truncate">
                    <HardDrive size={14} />{" "}
                    {selectedDevice?.free_space_bytes
                      ? `${formatBytes(selectedDevice.free_space_bytes)} free`
                      : selectedDevice ? "USB file access" : "Connect a phone or SD card"}
                  </span>
                </span>
              </div>
            </div>

            <div className="flex items-center gap-2 shrink-0">
              <button
                onClick={refreshDevices}
                title="Refresh connected devices"
                className="w-8 h-8 rounded-lg flex items-center justify-center text-content-secondary hover:text-content-primary hover:bg-white/5 transition-colors cursor-pointer"
              >
                <RefreshCw size={14} className={isScanning ? "animate-spin" : ""} />
              </button>
              <div className="px-3 py-1 rounded-full bg-emerald-500/20 text-emerald-400 text-xs font-medium border border-emerald-500/30">
                {selectedDevice?.is_connected ? "Connected" : "Standby"}
              </div>
            </div>
          </div>

          {/* Device Dropdown Menu & Simulator Preset Picker */}
          {showDeviceDropdown && (
            <div className="absolute top-full left-0 right-0 mt-2 p-3 rounded-2xl bg-[#121226]/95 border border-white/15 backdrop-blur-xl shadow-2xl z-50 flex flex-col gap-2">
              <span className="text-[10px] font-semibold uppercase tracking-wider text-content-secondary px-2">
                Connected devices
              </span>
              <div className="flex flex-col gap-1 max-h-60 overflow-y-auto">
                {devices.map((preset) => {
                  const isSelected = selectedDevice?.id === preset.id;
                  return (
                    <button
                      key={preset.id}
                      onClick={() => {
                        setSelectedDevice(preset);
                        setShowDeviceDropdown(false);
                      }}
                      className={`p-2.5 rounded-xl text-left text-xs transition-colors flex items-center justify-between cursor-pointer ${
                        isSelected
                          ? "bg-content-accent/20 text-content-primary font-medium"
                          : "text-content-secondary hover:bg-white/5 hover:text-content-primary"
                      }`}
                    >
                      <div className="flex items-center gap-2.5">
                        {preset.mount_path ? <Camera size={16} /> : <Smartphone size={16} />}
                        <div className="flex flex-col">
                          <span className="font-medium">{preset.name}</span>
                          <span className="text-[10px] opacity-70">
                            {preset.mount_path ? `Drive ${preset.mount_path}` : "USB file transfer"}{preset.free_space_bytes != null && ` · ${formatBytes(preset.free_space_bytes)} free`}
                          </span>
                        </div>
                      </div>
                      {isSelected && <Check size={14} className="text-content-accent" />}
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </GlassCard>

        {/* Destination Card with interactive Folder Picker Modal */}
        <GlassCard
          className="p-6 flex items-center justify-between cursor-pointer hover:bg-white/[0.06] transition-all group"
          onClick={() => setShowFolderPicker(true)}
        >
          <div className="flex items-center gap-4 min-w-0">
            <div className="w-12 h-12 rounded-2xl bg-purple-500/20 group-hover:bg-purple-500/30 flex items-center justify-center text-purple-400 shadow-[0_0_15px_rgba(168,85,247,0.2)] shrink-0 transition-colors">
              <FolderDown size={24} />
            </div>
            <div className="flex flex-col min-w-0">
              <span className="text-xs text-content-secondary font-medium uppercase tracking-wider">
                Save Destination (Click to change)
              </span>
              <span className="text-sm font-medium text-content-primary font-mono truncate max-w-xs xl:max-w-md mt-0.5 group-hover:text-purple-300 transition-colors">
                {settings.destination_folder}
              </span>
            </div>
          </div>
          <button
            onClick={(e) => {
              e.stopPropagation();
              setShowFolderPicker(true);
            }}
            title="Choose folder"
            className="w-10 h-10 flex items-center justify-center rounded-xl bg-white/5 hover:bg-purple-500/20 text-content-secondary hover:text-purple-300 transition-colors cursor-pointer shrink-0"
          >
            <Settings2 size={18} />
          </button>
        </GlassCard>
      </div>

      {/* Action Bar & Live Sync Status */}
      <div className="flex items-center justify-between flex-wrap gap-4">
        <div className="flex items-center gap-4 flex-wrap">
          <button
            onClick={handleSyncClick}
            disabled={Boolean(isSyncing || !selectedDevice)}
            title="Shortcut: Ctrl+Enter"
            className={`px-8 py-3.5 rounded-full flex items-center gap-3 font-medium transition-all shadow-[0_0_25px_rgba(59,130,246,0.25)] cursor-pointer ${
              "bg-content-accent/20 hover:bg-content-accent/30 border border-content-accent/30 text-content-primary"
            } ${isSyncing || !selectedDevice ? "opacity-70 cursor-not-allowed" : ""}`}
          >
            {isSyncing ? (
              <Loader2 size={20} className="text-blue-400 animate-spin" />
            ) : (
              <CloudUpload size={20} className="text-blue-400" />
            )}
            <span>
              {isSyncing
                ? "Backing up…"
                : selectedPaths.size > 0
                ? `Back Up Selected (${selectedPaths.size} Items)`
                : "Back Up Device"}
            </span>
          </button>

          {selectedPaths.size > 0 && (
            <button
              onClick={() => setSelectedPaths(new Set())}
              className="px-4 py-2 rounded-xl text-xs text-content-secondary hover:text-content-primary bg-white/5 hover:bg-white/10 transition-colors cursor-pointer"
            >
              Clear Selection ({selectedPaths.size})
            </button>
          )}

          {isSyncing && (
            <button onClick={() => {
              setStopping(true);
              tauriApi.cancelSync().catch(() => setStopping(false));
            }} disabled={stopping} className="px-4 py-2 rounded-xl text-xs bg-white/10 text-content-primary">
              {stopping ? "Stopping…" : "Stop backup"}
            </button>
          )}

          {isSyncing && syncProgress && (
            <span className="text-xs text-content-secondary animate-pulse truncate max-w-xs">
              {syncProgress.status} ({syncProgress.current_file})
            </span>
          )}
        </div>

        <div className="flex items-center gap-4 w-72">
          <span className="text-xs font-medium text-content-primary uppercase tracking-wider">
            Progress
          </span>
          <div className="flex-1 h-2 bg-white/10 rounded-full overflow-hidden shadow-glass-inset">
            <div
              className="h-full bg-content-accent rounded-full shadow-[0_0_10px_rgba(59,130,246,0.8)] transition-all duration-300 ease-out"
              style={{ width: `${currentPercent}%` }}
            />
          </div>
          <span className="text-xs font-semibold text-content-secondary min-w-[4ch]">
            {currentPercent}%
          </span>
        </div>
      </div>

      {(scanError || scanSummary?.warning || syncProgress?.error) && (
        <p role="alert" className="text-sm text-rose-300 break-words">
          {syncProgress?.error || scanError || scanSummary?.warning}
        </p>
      )}
      {syncProgress?.completed && !syncProgress.error && syncProgress.total_files > 0 && (
        <p role="status" className="text-sm text-emerald-400">
          {syncProgress.copied} saved · {syncProgress.already_backed_up} already in the vault
        </p>
      )}

      {/* Device files */}
      <div className="flex flex-col gap-4 mt-2 pb-16">
        <div className="flex items-center justify-between">
          <h2 className="text-xl font-medium text-content-primary flex items-center gap-2">
            Discovered files{" "}
            <span className="text-content-secondary font-normal text-sm">
              ({filteredMedia.length} {filteredMedia.length === 1 ? "Item" : "Items"})
            </span>
          </h2>
          <span className="text-xs text-content-secondary">
            {unsyncedCount} unsynced · Total: {formatBytes(scanSummary?.total_bytes || 0)}
          </span>
        </div>

        {filteredMedia.length === 0 ? (
          <GlassCard className="p-12 text-center text-content-secondary">
            {isScanning ? (
              <div className="flex flex-col items-center gap-2">
                <Loader2 size={28} className="animate-spin text-content-accent" />
                <span>Scanning connected device…</span>
              </div>
            ) : !selectedDevice ? (
              <span>Connect your phone, unlock it, and select File transfer or Trust This Computer.</span>
            ) : scanError ? (
              <span>Refresh the device after allowing USB file access.</span>
            ) : mediaFilter === "unsynced" && scanSummary?.total_discovered ? (
              <div className="flex flex-col items-center gap-2">
                <CheckCircle2 size={32} className="text-emerald-400" />
                <span className="text-content-primary font-medium">All Media Synchronized</span>
                <span className="text-xs">No unsynced files remain on this device.</span>
              </div>
            ) : (
              <span>No files match the current filter or search criteria.</span>
            )}
          </GlassCard>
        ) : (
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
            {filteredMedia.slice(currentPage * pageSize, (currentPage + 1) * pageSize).map((item, offset) => {
              const idx = currentPage * pageSize + offset;
              const isSelected = selectedPaths.has(item.source_path);
              const isItemSynced = item.is_synced;
              const isCurrent = isSyncing && syncProgress?.current_file === item.name;

              return (
                <GlassCard
                  key={item.source_path}
                  onClick={() => {
                    if (isItemSynced) {
                      setPreviewIndex(idx);
                    } else {
                      toggleSelectIndex(idx);
                    }
                  }}
                  className={`p-3 flex flex-col gap-2.5 group relative cursor-pointer hover:-translate-y-1 transition-all duration-300 ${
                    isSelected
                      ? "ring-2 ring-emerald-500 bg-emerald-500/[0.06] shadow-[0_0_20px_rgba(16,185,129,0.25)]"
                      : isCurrent
                      ? "ring-2 ring-content-accent shadow-[0_0_20px_rgba(59,130,246,0.4)]"
                      : isItemSynced
                      ? "opacity-85 border-white/5"
                      : ""
                  }`}
                >
                  <div className="relative aspect-square rounded-xl overflow-hidden bg-black/40 flex items-center justify-center">
                    {item.is_video ? <Video size={34} className="text-content-secondary" />
                      : item.is_media ? <ImageIcon size={34} className="text-content-secondary" />
                      : <File size={34} className="text-content-secondary" />}

                    {/* Hover Overlay with Preview */}
                    <div className="absolute inset-0 bg-black/40 opacity-0 group-hover:opacity-100 flex items-center justify-center transition-opacity backdrop-blur-[1px] cursor-pointer z-10">
                      <div
                        onClick={(e) => {
                          e.stopPropagation();
                          setPreviewIndex(idx);
                        }}
                        className="px-3.5 py-1.5 rounded-full bg-white/20 hover:bg-white/30 backdrop-blur-md text-xs font-medium text-white flex items-center gap-1.5 shadow-lg cursor-pointer"
                      >
                        <Eye size={13} /> Details
                      </div>
                    </div>

                    {/* Video badge */}
                    {item.is_video && (
                      <div className="absolute bottom-2 left-2 px-2 py-0.5 rounded-md bg-black/70 backdrop-blur-md text-[10px] text-white flex items-center gap-1 font-medium pointer-events-none shadow-md z-20">
                        <Video size={10} /> Video
                      </div>
                    )}

                    {/* Synced status badge & Hover Unsync Trigger */}
                    {isItemSynced && (
                      <div className="absolute top-2 right-2 z-20">
                        {/* Hover Unsync Button */}
                        <button
                          onClick={(e) => {
                            e.stopPropagation();
                            if (selectedDevice) {
                              unsyncMedia(selectedDevice.id, item.source_path, item.name);
                            }
                          }}
                          title="Unsync (Remove from backup records so it can be re-synced)"
                          className="opacity-0 group-hover:opacity-100 transition-all px-2.5 py-1 rounded-full bg-rose-600 hover:bg-rose-500 text-white text-[10px] font-semibold flex items-center gap-1 shadow-xl cursor-pointer"
                        >
                          <RotateCcw size={11} /> Unsync
                        </button>

                        {/* Unhovered Synced Pill */}
                        <div className="group-hover:opacity-0 transition-opacity px-2 py-0.5 rounded-full bg-emerald-500/90 text-white text-[10px] font-medium flex items-center gap-1 shadow-md pointer-events-none absolute top-0 right-0 whitespace-nowrap">
                          <Check size={11} /> Synced
                        </div>
                      </div>
                    )}
                  </div>

                  <div className="flex items-end justify-between px-1">
                    <div className="flex flex-col text-[11px] text-content-secondary gap-0.5 truncate pr-2">
                      <span className="font-medium text-content-primary truncate">{item.name}</span>
                      <span>{formatBytes(item.file_size_bytes)}</span>
                    </div>

                    {/* Selection Checkbox or Secured Badge with Quick Click-to-Unsync */}
                    {isItemSynced ? (
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          if (selectedDevice) {
                            unsyncMedia(selectedDevice.id, item.source_path, item.name);
                          }
                        }}
                        title="Already Backed Up (Click to Unsync)"
                        className="w-5 h-5 rounded-md bg-emerald-500/20 hover:bg-rose-500/20 text-emerald-400 hover:text-rose-400 border border-emerald-500/30 hover:border-rose-500/40 flex items-center justify-center transition-all cursor-pointer shrink-0 group/unsync"
                      >
                        <Check size={12} className="group-hover/unsync:hidden" />
                        <RotateCcw size={11} className="hidden group-hover/unsync:block text-rose-400" />
                      </button>
                    ) : (
                      <div
                        onClick={(e) => {
                          e.stopPropagation();
                          toggleSelectIndex(idx);
                        }}
                        className={`w-5 h-5 rounded-md border flex items-center justify-center transition-all shrink-0 cursor-pointer ${
                          isSelected
                            ? "border-emerald-500 bg-emerald-500 text-white shadow-sm"
                            : "border-white/30 text-transparent group-hover:border-white/60"
                        }`}
                      >
                        <Check size={12} />
                      </div>
                    )}
                  </div>
                </GlassCard>
              );
            })}
          </div>
        )}
      </div>

      {pageCount > 1 && (
        <div className="flex items-center justify-center gap-4 text-sm text-content-secondary">
          <button onClick={() => setPage(currentPage - 1)} disabled={currentPage === 0} className="disabled:opacity-40">Previous</button>
          <span>Page {currentPage + 1} of {pageCount}</span>
          <button onClick={() => setPage(currentPage + 1)} disabled={currentPage + 1 >= pageCount} className="disabled:opacity-40">Next</button>
        </div>
      )}

      {/* File details */}
      <AnimatePresence>
        {previewIndex !== null && filteredMedia[previewIndex] && (
          <MediaPreviewModal
            key="media-preview"
            mediaList={filteredMedia}
            currentIndex={previewIndex}
            onClose={() => setPreviewIndex(null)}
            onSelectIndex={setPreviewIndex}
            isSelected={selectedPaths.has(filteredMedia[previewIndex].source_path)}
            onToggleSelect={toggleSelectIndex}
            onUnsync={(item) => {
              if (selectedDevice) {
                unsyncMedia(selectedDevice.id, item.source_path, item.name);
              }
            }}
          />
        )}
      </AnimatePresence>

      {/* Folder Picker Modal */}
      <FolderPickerModal
        isOpen={showFolderPicker}
        onClose={() => setShowFolderPicker(false)}
      />
    </div>
  );
};
