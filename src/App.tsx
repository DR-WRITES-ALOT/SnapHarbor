import { useRef, useState } from "react";
import { ArrowUpRight, Search, Usb, X } from "lucide-react";
import { Sidebar, type NavTab } from "./components/layout/Sidebar";
import { Dashboard } from "./components/layout/Dashboard";
import { GalleryView } from "./components/layout/GalleryView";
import { SettingsView } from "./components/layout/SettingsView";
import { ToastNotification } from "./components/ui/ToastNotification";
import { SyncProvider, useSync } from "./context/SyncContext";
import "./App.css";

function AppContent() {
  const [tab, setTab] = useState<NavTab>("photos");
  const [search, setSearch] = useState("");
  const searchInput = useRef<HTMLInputElement>(null);
  const { openDestinationFolder } = useSync();
  const inLibrary = tab === "photos" || tab === "folders" || tab === "favorites";

  function navigate(next: NavTab) {
    setTab(next);
    setSearch("");
  }

  return (
    <div className="app-shell">
      <Sidebar tab={tab} onNavigate={navigate} />
      <div className="app-main">
        <header className="topbar">
          {inLibrary ? (
            <label className="library-search">
              <Search size={18} aria-hidden="true" />
              <input ref={searchInput} value={search} onChange={(event) => setSearch(event.target.value)}
                type="search" placeholder="Search photos, videos, and folders" aria-label="Search library" />
              {search && <button className="icon-button" aria-label="Clear search" onClick={() => {
                setSearch("");
                searchInput.current?.focus();
              }}><X size={17} /></button>}
            </label>
          ) : <div />}
          <div className="topbar-actions">
            <button className="quiet-button" onClick={openDestinationFolder}><ArrowUpRight size={17} /> <span>Open vault</span></button>
            {tab !== "backup" && (
              <button className="primary-button" onClick={() => navigate("backup")}><Usb size={17} /> Backup</button>
            )}
          </div>
        </header>
        <main className="main-scroll" key={tab}>
          {inLibrary && <GalleryView view={tab} search={search} onBackup={() => navigate("backup")} />}
          {tab === "backup" && <Dashboard onNavigateToSettings={() => navigate("settings")} onOpenLibrary={() => navigate("photos")} />}
          {tab === "settings" && <SettingsView />}
        </main>
      </div>
      <ToastNotification />
    </div>
  );
}

export default function App() {
  return <SyncProvider><AppContent /></SyncProvider>;
}
