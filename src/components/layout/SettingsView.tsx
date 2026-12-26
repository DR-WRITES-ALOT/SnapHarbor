import { Bell, Clock, FolderOpen, HardDrive, LoaderCircle, Monitor, Power, Usb, Volume2 } from "lucide-react";
import { useState, type ReactNode } from "react";
import { useSync } from "../../context/SyncContext";
import type { ThemePreference } from "../../types";
import { tauriApi } from "../../services/tauriApi";

function SettingRow({ title, description, icon, children }: {
  title: string; description?: string; icon?: ReactNode; children: ReactNode;
}) {
  return <div className="setting-row">
    {icon && <span className="setting-icon">{icon}</span>}
    <div className="setting-label"><strong>{title}</strong>{description && <small>{description}</small>}</div>
    {children}
  </div>;
}

function Toggle({ label, enabled, onChange }: { label: string; enabled: boolean; onChange: (value: boolean) => void }) {
  return <button type="button" className="setting-switch" role="switch" aria-label={label} aria-checked={enabled}
    onClick={() => onChange(!enabled)}><span /></button>;
}

export function SettingsView() {
  const { settings, updateSetting, openDestinationFolder, addToast, isSyncing, clearHistory } = useSync();
  const [choosing, setChoosing] = useState(false);
  const [clearConfirm, setClearConfirm] = useState(false);

  async function chooseFolder() {
    setChoosing(true);
    try {
      const path = await tauriApi.chooseBackupFolder();
      if (path) await updateSetting("destination_folder", path);
    } catch (error) {
      addToast("Could not choose a folder", String(error), "error");
    } finally {
      setChoosing(false);
    }
  }

  return (
    <div className="content-width settings-width">
      <div className="page-heading"><div><h1>Settings</h1></div></div>
      <section className="panel">
        <div className="panel-heading">
          <span className="tile-icon"><HardDrive size={23} strokeWidth={1.7} /></span>
          <div><h2>Backup folder</h2><p>New copies are saved in the same folder structure as on your phone.</p></div>
        </div>
        <div className="folder-setting">
          <span title={settings.destination_folder}>{settings.destination_folder || "Choose a backup folder"}</span>
          <button className="quiet-button" onClick={openDestinationFolder} aria-label="Open backup folder"><FolderOpen size={19} /></button>
          <button className="secondary-button" onClick={chooseFolder} disabled={choosing || isSyncing}>
            {choosing && <LoaderCircle size={16} className="spin" />} Change folder
          </button>
        </div>
      </section>
      <section className="panel settings-panel">
        <h2>Appearance</h2>
        <SettingRow title="Theme" description="System follows your Windows app color setting." icon={<Monitor size={20} />}>
          <select aria-label="Theme" value={settings.theme ?? "system"}
            onChange={(event) => updateSetting("theme", event.target.value as ThemePreference)}>
            <option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option>
          </select>
        </SettingRow>
      </section>
      <section className="panel settings-panel">
        <h2>Automatic backup</h2>
        <SettingRow title="Back up when plugged in" description="Start when Windows can read your connected phone." icon={<Usb size={20} />}>
          <Toggle label="Back up when plugged in" enabled={settings.auto_sync_on_connect === "true"}
            onChange={(value) => updateSetting("auto_sync_on_connect", String(value))} />
        </SettingRow>
        <SettingRow title="Start at Windows sign-in" description="Run SnapHarbor in the system tray." icon={<Power size={20} />}>
          <Toggle label="Start at Windows sign-in" enabled={settings.start_at_login === "true"}
            onChange={(value) => updateSetting("start_at_login", String(value))} />
        </SettingRow>
        <SettingRow title="Check again while connected" description="Pick up new photos and videos while the phone stays plugged in." icon={<Clock size={20} />}>
          <select aria-label="Backup interval" value={settings.auto_sync_interval_mins} onChange={(e) => updateSetting("auto_sync_interval_mins", e.target.value)}>
            <option value="0">Off</option><option value="15">Every 15 minutes</option><option value="30">Every 30 minutes</option>
            <option value="60">Every hour</option><option value="120">Every 2 hours</option>
          </select>
        </SettingRow>
      </section>
      <details className="panel settings-panel">
        <summary>More settings</summary>
        <SettingRow title="Pause automatic backup below">
          <select aria-label="Minimum battery level" value={settings.min_battery_threshold} onChange={(e) => updateSetting("min_battery_threshold", e.target.value)}>
            <option value="0">No limit</option><option value="15">15%</option><option value="20">20%</option>
            <option value="30">30%</option><option value="50">50%</option>
          </select>
        </SettingRow>
        <SettingRow title="Keep running when the window closes">
          <Toggle label="Keep running when the window closes" enabled={settings.minimize_to_tray === "true"}
            onChange={(value) => updateSetting("minimize_to_tray", String(value))} />
        </SettingRow>
        <SettingRow title="Windows notifications" icon={<Bell size={19} />}>
          <Toggle label="Windows notifications" enabled={settings.enable_notifications === "true"}
            onChange={(value) => updateSetting("enable_notifications", String(value))} />
        </SettingRow>
        <SettingRow title="Play a sound when new files are saved" icon={<Volume2 size={19} />}>
          <Toggle label="Play completion sound" enabled={settings.sound_alerts_enabled === "true"}
            onChange={(value) => updateSetting("sound_alerts_enabled", String(value))} />
        </SettingRow>
        <SettingRow title="Clear backup history" description="Removes records and favorites from the app. Copies in the vault stay available.">
          <button className="secondary-button" onClick={() => setClearConfirm(true)} disabled={isSyncing}>Clear history</button>
        </SettingRow>
        {clearConfirm && <div className="panel-actions">
          <button className="quiet-button" onClick={() => setClearConfirm(false)}>Cancel</button>
          <button className="primary-button" disabled={isSyncing} onClick={async () => { await clearHistory(); setClearConfirm(false); }}>Clear backup history</button>
        </div>}
      </details>
    </div>
  );
}
