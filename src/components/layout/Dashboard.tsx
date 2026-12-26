import { ArrowLeft, Check, ChevronDown, CircleAlert, Folder, HardDrive, LoaderCircle, RefreshCw, Smartphone, Usb } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useSync } from "../../context/SyncContext";
import { tauriApi } from "../../services/tauriApi";
import type { PendingMedia, PendingReason } from "../../types";
import { DeviceThumbnail, DeviceThumbnailQueue } from "../ui/DeviceThumbnail";
import { useDeviceLibrary } from "./useDeviceLibrary";

const PAGE_SIZE = 60;
const DATE_LABEL = new Intl.DateTimeFormat(undefined, { dateStyle: "full" });
const REASON: Record<PendingReason, string> = {
  new: "New", changed: "Changed", missing_copy: "Vault copy missing", needs_check: "Needs verification",
};

function itemTime(item: PendingMedia) {
  return item.file.created_at ? Date.parse(item.file.created_at) || 0 : 0;
}

function folderName(path: string) {
  return path.split("/").pop() || "Device root";
}

type Props = { search: string; onNavigateToSettings: () => void };

export function Dashboard(props: Props) {
  const { selectedDevice } = useSync();
  return <DeviceView key={selectedDevice?.id ?? "disconnected"} {...props} />;
}

function DeviceView({ search, onNavigateToSettings }: Props) {
  const {
    devices, selectedDevice, setSelectedDevice, settings, deviceError,
    isSyncing, syncProgress, startSync, refreshDevices, addToast,
  } = useSync();
  const { scan, error, requestRefresh } = useDeviceLibrary(selectedDevice?.id);
  const [folder, setFolder] = useState<string>();
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [visible, setVisible] = useState(PAGE_SIZE);
  const [stopping, setStopping] = useState(false);
  const [filter, setFilter] = useState<"all" | "images" | "videos">("all");
  const generation = scan?.generation ?? 0;
  const thumbnails = useMemo(() =>
    new DeviceThumbnailQueue(selectedDevice?.id ?? "", generation), [selectedDevice?.id, generation]);
  const activeProgress = syncProgress?.device_id === selectedDevice?.id ? syncProgress : null;
  const isScanning = Boolean(selectedDevice && (!scan || scan.status === "scanning" || scan.status === "idle"));
  const pending = useMemo(() => {
    const files = [...(scan?.files.values() ?? [])];
    const checking = files.filter((item) => item.reason === "needs_check").length;
    return { files, checking, confirmed: files.length - checking };
  }, [scan?.files]);
  const folders = useMemo(() => {
    const grouped = new Map<string, PendingMedia[]>();
    const query = search.trim().toLocaleLowerCase();
    for (const item of pending.files) {
      const { source_folder: path, name, is_video: video } = item.file;
      if (query && !`${path}/${name}`.toLocaleLowerCase().includes(query)) continue;
      if ((filter === "images" && video) || (filter === "videos" && !video)) continue;
      const items = grouped.get(path);
      if (items) items.push(item);
      else grouped.set(path, [item]);
    }
    return grouped;
  }, [pending.files, search, filter]);
  const folderList = useMemo(() => [...folders.entries()].sort(([a], [b]) => folderName(a).localeCompare(folderName(b)) || a.localeCompare(b)), [folders]);
  const inFolder = useMemo(() => folder === undefined ? [] : [...(folders.get(folder) ?? [])].sort(
    (a, b) => itemTime(b) - itemTime(a) || a.file.name.localeCompare(b.file.name),
  ), [folder, folders]);
  const dates = new Map<string, PendingMedia[]>();
  for (const item of inFolder.slice(0, visible)) {
    const time = itemTime(item);
    const day = time ? DATE_LABEL.format(time) : "Unknown date";
    const group = dates.get(day);
    if (group) group.push(item);
    else dates.set(day, [item]);
  }
  const selection = pending.files.filter(({ file }) => selected.has(file.source_path));
  const warning = activeProgress?.error || deviceError || error || scan?.warning;

  useEffect(() => { if (!isSyncing) setStopping(false); }, [isSyncing]);
  useEffect(() => { setVisible(PAGE_SIZE); }, [folder, search, filter]);

  function toggle(path: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }

  function stopBackup() {
    setStopping(true);
    tauriApi.cancelSync().catch((failure) => {
      setStopping(false);
      addToast("Could not stop backup", String(failure), "error");
    });
  }

  return (
    <div className="content-width device-content">
      <div className="page-heading">
        <div><h1>Device</h1><p>{selectedDevice?.name ?? "Connect a phone to see what needs backing up."}</p></div>
        <button className="secondary-button" onClick={async () => { await refreshDevices(); if (selectedDevice) requestRefresh(); }}
          disabled={isSyncing}><RefreshCw size={16} /> Refresh</button>
      </div>
      <section className="panel device-panel">
        <div className="panel-heading">
          <span className="tile-icon"><Smartphone size={24} strokeWidth={1.7} /></span>
          <div>
            <h2>{selectedDevice?.name ?? "Connect your phone"}</h2>
            <p>{selectedDevice ? scan?.status === "error" ? "USB connected · scan unavailable"
              : isScanning ? "Scanning phone folders…" : "USB connected"
              : "Unlock your phone and plug it in with a USB data cable."}</p>
          </div>
          {devices.length > 1 && <label className="device-select">
            <select aria-label="Choose connected device" value={selectedDevice?.id} disabled={isSyncing} onChange={(event) => {
              const device = devices.find((entry) => entry.id === event.target.value);
              if (device) setSelectedDevice(device);
            }}>
              {devices.map((device) => <option key={device.id} value={device.id}>{device.name}</option>)}
            </select><ChevronDown size={15} />
          </label>}
        </div>
        {!selectedDevice && <div className="connection-help">
          <p><strong>Android</strong> Select File transfer in the USB notification.</p>
          <p><strong>iPhone</strong> Tap Trust if the phone asks to trust this PC.</p>
        </div>}
        <div className="destination-row">
          <HardDrive size={19} />
          <div><span>Backup folder</span><strong>{settings.destination_folder || "Choose a folder in Settings"}</strong></div>
          <button className="quiet-button" onClick={onNavigateToSettings}>Change</button>
        </div>
        {warning && <p className="inline-warning" role="alert"><CircleAlert size={19} /> {warning}</p>}
        {isSyncing ? (
          <div className="backup-progress" role="status">
            <div><LoaderCircle className="spin" size={19} />
              <strong>{activeProgress?.status ?? "Backup in progress"}</strong><span>{activeProgress?.percent ?? 0}%</span></div>
            <progress value={activeProgress?.percent ?? 0} max={100} />
            {activeProgress?.current_file && <p>{activeProgress.current_file}</p>}
            <button className="secondary-button" onClick={stopBackup} disabled={stopping}>{stopping ? "Stopping…" : "Stop backup"}</button>
          </div>
        ) : selectedDevice && (
          <div className="panel-actions">
            <button className="primary-button" onClick={() => startSync()}><Usb size={17} /> Back up device</button>
            {selection.length > 0 && <>
              <button className="secondary-button" onClick={() => startSync(selection.map(({ file }) => file))}>
                Back up selected ({selection.length})
              </button>
              <button className="quiet-button" onClick={() => setSelected(new Set())}>Clear selection</button>
            </>}
          </div>
        )}
        {selectedDevice && Boolean(scan?.saved) && <p className="backup-result" role="status"><Check size={17} /> {scan?.saved.toLocaleString()} saved this session</p>}
      </section>
      {selectedDevice && (
        <section aria-labelledby="pending-heading" className="device-library">
          {folder !== undefined && <button className="quiet-button back-link" onClick={() => setFolder(undefined)}><ArrowLeft size={17} /> All phone folders</button>}
          <div className="page-heading">
            <div>
              <h2 id="pending-heading">{folder === undefined ? "Out of sync" : folderName(folder)}</h2>
              {folder !== undefined && <p>{folder || "Device root"}</p>}
              <p className="discovery-count" role="status">
                {isScanning && <LoaderCircle size={14} className="spin" />}
                {folder === undefined
                  ? `${pending.confirmed.toLocaleString()} pending${isScanning ? " found so far" : ""}${pending.checking ? ` · ${pending.checking.toLocaleString()} need verification` : ""}`
                  : `${inFolder.length.toLocaleString()} ${inFolder.length === 1 ? "item" : "items"}${isScanning ? " found so far" : ""}`}
              </p>
            </div>
            {pending.files.length > 0 && <div className="filter-row" aria-label="Filter device media">
              <button aria-pressed={filter === "all"} onClick={() => setFilter("all")}>All</button>
              <button aria-pressed={filter === "images"} onClick={() => setFilter("images")}>Images</button>
              <button aria-pressed={filter === "videos"} onClick={() => setFilter("videos")}>Videos</button>
            </div>}
          </div>
          {folder === undefined ? (
            folderList.length > 0 ? <div className="device-folder-grid">
              {folderList.map(([path, files]) => <button className="device-folder-card" key={path} onClick={() => setFolder(path)}>
                <span className="tile-icon"><Folder size={22} strokeWidth={1.7} /></span>
                <span className="device-folder-label"><strong>{folderName(path)}</strong><small>{path || "Device root"}</small></span>
                <span className="folder-count" aria-label={`${files.length} items`}>{files.length.toLocaleString()}</span>
              </button>)}
            </div> : <div className="empty-state"><h2>{isScanning ? "Waiting for the first results" : warning ? "No visible media to show" : search.trim() ? "No matching media" : "You’re up to date"}</h2></div>
          ) : (
            <>
              {[...dates].map(([day, items]) => <section key={day} className="date-section" aria-label={day}>
                <h3>{day}</h3>
                <div className="device-photo-grid">
                  {items.map(({ file, reason }) => {
                    const picking = selected.has(file.source_path);
                    const saving = isSyncing && activeProgress?.source_path === file.source_path;
                    return <button type="button" key={file.source_path} className="device-file" aria-pressed={picking}
                      aria-label={`Select ${file.name}`} onClick={() => toggle(file.source_path)} disabled={isSyncing}>
                      <span className="device-file-image">
                        <DeviceThumbnail file={file} queue={thumbnails} />
                        <span className="selection-mark">{picking && <Check size={15} />}</span>
                      </span>
                      <strong title={file.name}>{file.name}</strong>
                      <small>{saving ? "Backing up…" : REASON[reason]}</small>
                    </button>;
                  })}
                </div>
              </section>)}
              {inFolder.length === 0 && <p className="state-note">{isScanning ? "Waiting for more items…" : "No pending media in this folder matches your view."}</p>}
              {inFolder.length > visible && <button className="secondary-button show-more" onClick={() => setVisible((count) => count + PAGE_SIZE)}>Show more</button>}
            </>
          )}
        </section>
      )}
    </div>
  );
}
