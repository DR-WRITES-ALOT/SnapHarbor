import { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ArrowUpRight, Search, X } from "lucide-react";
import { Sidebar, type NavTab } from "./components/layout/Sidebar";
import { Dashboard } from "./components/layout/Dashboard";
import { GalleryView, type VaultView } from "./components/layout/GalleryView";
import { SettingsView } from "./components/layout/SettingsView";
import { ToastNotification } from "./components/ui/ToastNotification";
import { SyncProvider, useSync } from "./context/SyncContext";
import "./App.css";

function AppContent() {
  const [tab, setTab] = useState<NavTab>("vault");
  const [vaultView, setVaultView] = useState<VaultView>("photos");
  const [search, setSearch] = useState("");
  const searchInput = useRef<HTMLInputElement>(null);
  const { openDestinationFolder, settings } = useSync();

  useEffect(() => {
    const preference = settings.theme || "system";
    const windowsTheme = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      document.documentElement.dataset.theme = preference === "system"
        ? windowsTheme.matches ? "dark" : "light"
        : preference;
    };
    apply();
    windowsTheme.addEventListener("change", apply);
    getCurrentWindow().setTheme(preference === "system" ? null : preference).catch(console.error);
    return () => windowsTheme.removeEventListener("change", apply);
  }, [settings.theme]);

  function navigate(next: NavTab) {
    if (next === tab) return;
    setTab(next);
    setSearch("");
  }

  const searchLabel = tab === "vault" ? "Search the vault" : "Search phone media";

  return (
    <div className="app-shell">
      <Sidebar tab={tab} onNavigate={navigate} />
      <div className="app-main">
        <header className="topbar">
          {tab !== "settings" ? (
            <label className="library-search">
              <Search size={18} aria-hidden="true" />
              <input ref={searchInput} value={search} onChange={(event) => setSearch(event.target.value)}
                type="search" placeholder={searchLabel} aria-label={searchLabel} />
              {search && <button className="icon-button" aria-label="Clear search" onClick={() => {
                setSearch("");
                searchInput.current?.focus();
              }}><X size={17} /></button>}
            </label>
          ) : <div />}
          {tab === "vault" && <div className="topbar-actions">
            <button className="quiet-button" aria-label="Open vault folder" onClick={openDestinationFolder}>
              <ArrowUpRight size={17} /> <span>Open vault</span>
            </button>
          </div>}
        </header>
        <main className="main-scroll" key={tab}>
          {tab === "vault" && <GalleryView key={vaultView} view={vaultView} onViewChange={setVaultView}
            search={search} onBackup={() => navigate("device")} />}
          {tab === "device" && <Dashboard search={search} onNavigateToSettings={() => navigate("settings")} />}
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
