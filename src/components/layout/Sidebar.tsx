import { Aperture, FolderOpen, Images, Settings2, Smartphone, Star } from "lucide-react";
import { useSync } from "../../context/SyncContext";

export type NavTab = "photos" | "folders" | "favorites" | "backup" | "settings";

const libraryLinks = [
  { id: "photos", label: "Photos", icon: Images },
  { id: "folders", label: "Phone folders", icon: FolderOpen },
  { id: "favorites", label: "Favorites", icon: Star },
] as const;

export function Sidebar({ tab, onNavigate }: { tab: NavTab; onNavigate: (tab: NavTab) => void }) {
  const { devices, isSyncing } = useSync();

  return (
    <aside className="rail">
      <button className="brand" onClick={() => onNavigate("photos")} aria-label="SnapHarbor home">
        <span className="brand-mark"><Aperture size={23} strokeWidth={1.9} /></span>
        <span>SnapHarbor</span>
      </button>
      <nav aria-label="Library" className="rail-links">
        {libraryLinks.map(({ id, icon: Icon, label }) => (
          <button key={id} onClick={() => onNavigate(id)} aria-current={tab === id ? "page" : undefined} title={label}>
            <Icon size={19} strokeWidth={1.8} /><span>{label}</span>
          </button>
        ))}
      </nav>
      <nav aria-label="Backup and settings" className="rail-links rail-bottom">
        <button onClick={() => onNavigate("backup")} aria-current={tab === "backup" ? "page" : undefined} title="Device backup">
          <Smartphone size={19} strokeWidth={1.8} /><span>Device backup</span>
        </button>
        <button onClick={() => onNavigate("settings")} aria-current={tab === "settings" ? "page" : undefined} title="Settings">
          <Settings2 size={19} strokeWidth={1.8} /><span>Settings</span>
        </button>
        <div className="rail-status" title={isSyncing ? "Backup in progress" : devices.length ? "USB device connected" : "No USB device connected"}>
          <span className={devices.length ? "status-dot connected" : "status-dot"} />
          <span>{isSyncing ? "Backing up…" : devices.length ? "USB connected" : "Waiting for USB"}</span>
        </div>
      </nav>
    </aside>
  );
}
