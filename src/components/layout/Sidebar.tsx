import { Aperture, Images, Settings2, Smartphone } from "lucide-react";
import { useSync } from "../../context/SyncContext";

export type NavTab = "vault" | "device" | "settings";

export function Sidebar({ tab, onNavigate }: { tab: NavTab; onNavigate: (tab: NavTab) => void }) {
  const { devices, isSyncing } = useSync();
  const connected = devices.length > 0;

  return (
    <aside className="rail">
      <button className="brand" onClick={() => onNavigate("vault")} aria-label="SnapHarbor home">
        <span className="brand-mark"><Aperture size={23} strokeWidth={1.9} /></span>
        <span>SnapHarbor</span>
      </button>
      <nav aria-label="Main views" className="rail-links main-nav">
        <button aria-label="Device" onClick={() => onNavigate("device")} aria-current={tab === "device" ? "page" : undefined} title={connected ? `Device · ${devices.length} connected` : "Device"}>
          <Smartphone size={19} strokeWidth={1.8} /><span className="nav-label">Device</span>
          {connected && <span role="status" className="connection-badge" aria-label={`${devices.length} connected`}>{devices.length}</span>}
        </button>
        <button aria-label="Vault" onClick={() => onNavigate("vault")} aria-current={tab === "vault" ? "page" : undefined} title="Vault">
          <Images size={19} strokeWidth={1.8} /><span className="nav-label">Vault</span>
        </button>
      </nav>
      <div className="rail-links rail-bottom">
        <button aria-label="Settings" onClick={() => onNavigate("settings")} aria-current={tab === "settings" ? "page" : undefined} title="Settings">
          <Settings2 size={19} strokeWidth={1.8} /><span className="nav-label">Settings</span>
        </button>
        <div className="rail-status" title={isSyncing ? "Backup in progress" : connected ? "USB device connected" : "No USB device connected"}>
          <span className={connected ? "status-dot connected" : "status-dot"} />
          <span>{isSyncing ? "Backing up…" : connected ? "USB connected" : "Waiting for USB"}</span>
        </div>
      </div>
    </aside>
  );
}
