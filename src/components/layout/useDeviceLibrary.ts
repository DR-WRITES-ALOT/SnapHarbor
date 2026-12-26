import { useEffect, useRef, useState } from "react";
import { tauriApi } from "../../services/tauriApi";
import type { DeviceScanUpdate, PendingMedia } from "../../types";

type Scan = Omit<DeviceScanUpdate, "changes" | "offset"> & { files: Map<string, PendingMedia> };

export function useDeviceLibrary(deviceId: string | undefined) {
  const [scan, setScan] = useState<Scan>();
  const [error, setError] = useState<string | null>(null);
  const refresh = useRef(false);

  useEffect(() => {
    setScan(undefined);
    setError(null);
    refresh.current = false;
    if (!deviceId) return;

    let disposed = false;
    let timer: number;
    let browsing = false;
    let generation = 0;
    let offset = 0;

    function browse(force: boolean) {
      browsing = true;
      void tauriApi.browseDeviceMedia(deviceId!, force).then((started) => {
        if (!disposed && force && !started) refresh.current = true;
      }).catch((failure) => {
        if (!disposed) setError(String(failure));
      }).finally(() => { browsing = false; });
    }

    async function poll() {
      try {
        const update = await tauriApi.pollDeviceMedia(deviceId!, generation, offset);
        if (disposed) return;
        const reset = update.generation !== generation;
        generation = update.generation;
        offset = update.offset;
        setScan((previous) => {
          const files = reset || !previous ? new Map() : update.changes.length ? new Map(previous.files) : previous.files;
          for (const change of update.changes) {
            if (change.kind === "resolved") files.delete(change.path);
            else files.set(change.file.source_path, { file: change.file, reason: change.reason });
          }
          const { status, warning, inspected, saved } = update;
          return { files, status, warning, inspected, saved, generation: update.generation };
        });
        if (!browsing && (refresh.current || update.status === "idle")) {
          const force = refresh.current;
          refresh.current = false;
          setError(null);
          browse(force);
        }
      } catch (failure) {
        if (!disposed) setError(String(failure));
      } finally {
        if (!disposed) timer = window.setTimeout(poll, 330);
      }
    }

    void poll();
    return () => {
      disposed = true;
      window.clearTimeout(timer);
    };
  }, [deviceId]);

  return { scan, error, requestRefresh: () => { refresh.current = true; } };
}
