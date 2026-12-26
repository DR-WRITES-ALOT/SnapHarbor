import { Check, ChevronDown, CircleAlert, FolderOpen, HardDrive, Images, LoaderCircle, RefreshCw, Smartphone, Usb, Video } from "lucide-react";
import { useEffect, useState } from "react";
import { useSync } from "../../context/SyncContext";
import { tauriApi } from "../../services/tauriApi";
import { fileName } from "../ui/MediaThumbnail";

export function Dashboard({ onNavigateToSettings, onOpenLibrary }: {
  onNavigateToSettings: () => void;
  onOpenLibrary: () => void;
}) {
  const {
    devices, selectedDevice, setSelectedDevice, settings, scanSummary, scanError, isScanning,
    isSyncing, syncProgress, startSync, refreshDevices, requestScan, recentMedia, galleryMedia, addToast, unsyncMedia,
  } = useSync();
  const [choosing, setChoosing] = useState(false);
  const [selectedPaths, setSelectedPaths] = useState<Set<string>>(new Set());
  const [filter, setFilter] = useState("");
  const [limit, setLimit] = useState(80);
  const [stopping, setStopping] = useState(false);

  useEffect(() => {
    setSelectedPaths(new Set());
    setLimit(80);
  }, [selectedDevice?.id, scanSummary]);

  useEffect(() => { if (!isSyncing) setStopping(false); }, [isSyncing]);
  useEffect(() => { if (choosing) requestScan(); }, [choosing, requestScan]);

  const bytes = galleryMedia.reduce((total, item) => total + item.file_size_bytes, 0);
  const librarySize = bytes >= 1024 ** 3 ? `${(bytes / 1024 ** 3).toFixed(1)} GB` : `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  const files = scanSummary?.files ?? [];
  const query = filter.trim().toLocaleLowerCase();
  const matches = files.filter((file) => !query || `${file.source_folder}/${file.name}`.toLocaleLowerCase().includes(query));
  const warning = syncProgress?.error || scanError || scanSummary?.warning;

  function backUpSelection() {
    const selected = files.filter((file) => selectedPaths.has(file.source_path));
    if (selected.length > 0) void startSync(selected);
  }

  function stopBackup() {
    setStopping(true);
    tauriApi.cancelSync().catch((error) => {
      setStopping(false);
      addToast("Could not stop backup", String(error), "error");
    });
  }

  return (
    <div className="content-width settings-width">
      <div className="page-heading">
        <div><h1>Device backup</h1><p>Copy your phone’s photos and videos to this PC.</p></div>
        <button className="secondary-button" onClick={refreshDevices} disabled={isSyncing}><RefreshCw size={16} /> Refresh devices</button>
      </div>
      <section className="panel device-panel">
        <div className="panel-heading">
          <span className="tile-icon"><Smartphone size={24} strokeWidth={1.7} /></span>
          <div>
            <h2>{selectedDevice ? selectedDevice.name : "Connect your phone"}</h2>
            <p>{selectedDevice
              ? isScanning ? "Looking for photos and videos…" : scanSummary ? `${scanSummary.total_discovered.toLocaleString()} photos and videos found` : "USB connected"
              : "Unlock your phone and plug it in with a USB data cable."}</p>
          </div>
          {devices.length > 1 && <label className="device-select">
            <select aria-label="Choose connected device" value={selectedDevice?.id} disabled={isSyncing}
              onChange={(event) => {
                const device = devices.find((entry) => entry.id === event.target.value);
                if (device) setSelectedDevice(device);
              }}>
              {devices.map((device) => <option key={device.id} value={device.id}>{device.name}</option>)}
            </select>
            <ChevronDown size={15} />
          </label>}
        </div>
        {!selectedDevice && <div className="connection-help">
          <p><strong>Android</strong> Select File transfer in the USB notification.</p>
          <p><strong>iPhone</strong> Tap Trust if the phone asks to trust this PC.</p>
        </div>}
        <div className="destination-row">
          <HardDrive size={19} />
          <div><span>Backup folder</span><strong>{settings.destination_folder || "Choose a folder in Settings"}</strong></div>
          {bytes > 0 && <small>{librarySize} in library</small>}
          <button className="quiet-button" onClick={onNavigateToSettings}>Change</button>
        </div>
        {warning && <p className="inline-warning" role="alert"><CircleAlert size={19} /> {warning}</p>}
        {isSyncing ? (
          <div className="backup-progress" role="status">
            <div><LoaderCircle className="spin" size={19} /><strong>{syncProgress?.status || "Preparing backup…"}</strong>
              <span>{syncProgress?.percent ?? 0}%</span></div>
            <progress value={syncProgress?.percent ?? 0} max={100} />
            {syncProgress?.current_file && <p>{syncProgress.current_file}</p>}
            <button className="secondary-button" onClick={stopBackup} disabled={stopping}>{stopping ? "Stopping…" : "Stop backup"}</button>
          </div>
        ) : (
          <div className="panel-actions">
            <button className="primary-button" disabled={!selectedDevice} onClick={() => startSync()}><Usb size={17} /> Back up device</button>
            {selectedDevice && <button className="secondary-button" onClick={() => setChoosing((value) => !value)} aria-expanded={choosing}>
              <Images size={17} /> {choosing ? "Hide file selection" : "Choose files"}
            </button>}
            {syncProgress?.completed && !syncProgress.error && syncProgress.total_files > 0 && <button className="quiet-button" onClick={onOpenLibrary}>View photos</button>}
          </div>
        )}
        {syncProgress?.completed && !syncProgress.error && syncProgress.total_files > 0 && <p className="backup-result" role="status">
          <Check size={17} /> {syncProgress.copied.toLocaleString()} saved · {syncProgress.already_backed_up.toLocaleString()} already in the vault
        </p>}
      </section>
      {choosing && selectedDevice && (
        <section className="panel">
          <div className="selection-heading">
            <h2>Choose photos and videos</h2>
            <input className="text-input" type="search" aria-label="Filter phone files" placeholder="Search files or folders"
              value={filter} onChange={(event) => { setFilter(event.target.value); setLimit(80); }} />
          </div>
          <ul className="file-list">
            {matches.slice(0, limit).map((file) => (
              <li key={file.source_path}>
                <label>
                  <input type="checkbox" checked={selectedPaths.has(file.source_path)} disabled={isSyncing} onChange={() => setSelectedPaths((old) => {
                    const next = new Set(old);
                    if (next.has(file.source_path)) next.delete(file.source_path); else next.add(file.source_path);
                    return next;
                  })} />
                  {file.is_video ? <Video size={18} /> : <Images size={18} />}
                  <span><strong>{file.name}</strong><small>{file.source_folder || "Device root"}</small></span>
                </label>
                {file.is_synced && <button className="quiet-button" title="Reset backup record" disabled={isSyncing}
                  onClick={() => unsyncMedia(selectedDevice.id, file.source_path, file.name)}>Reset record</button>}
              </li>
            ))}
          </ul>
          {isScanning ? <p className="state-note"><LoaderCircle size={18} className="spin" /> Looking for photos and videos…</p>
            : matches.length === 0 && <p className="state-note">{scanError ? "Check USB access and refresh the device." : "No matching photos or videos."}</p>}
          <div className="panel-actions">
            <button className="primary-button" disabled={!selectedPaths.size || isSyncing}
              onClick={backUpSelection}>Back up selected ({selectedPaths.size})</button>
            {limit < matches.length && <button className="secondary-button" onClick={() => setLimit((value) => value + 80)}>Show more files</button>}
          </div>
        </section>
      )}
      {recentMedia.length > 0 && <details className="panel recent-history">
        <summary><FolderOpen size={19} /> Recent backups</summary>
        <ul className="file-list">{recentMedia.map((item) => <li key={item.id}><span>{fileName(item.local_path)}</span><small>{new Date(item.synced_at.replace(" ", "T") + "Z").toLocaleDateString()}</small></li>)}</ul>
      </details>}
    </div>
  );
}
