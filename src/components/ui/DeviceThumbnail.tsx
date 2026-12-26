import { useEffect, useRef, useState } from "react";
import { Image, Video } from "lucide-react";
import { tauriApi } from "../../services/tauriApi";
import type { DiscoveredMediaFile } from "../../types";

export class DeviceThumbnailQueue {
  private pending = new Map<string, (value: string | undefined) => void>();
  private cache = new Map<string, string | undefined>();
  private active = false;

  constructor(private deviceId: string, private generation: number) {}

  request(path: string, callback: (value: string | undefined) => void) {
    if (this.cache.has(path)) {
      callback(this.cache.get(path));
      return () => {};
    }
    this.pending.set(path, callback);
    if (!this.active) {
      this.active = true;
      window.setTimeout(() => void this.flush(), 50);
    }
    return () => { if (this.pending.get(path) === callback) this.pending.delete(path); };
  }

  private async flush() {
    try {
      while (this.pending.size) {
        const paths = [...this.pending.keys()].slice(0, 6);
        const previews = await tauriApi.loadDeviceThumbnails(this.deviceId, this.generation, paths).catch(() => ({} as Record<string, string>));
        for (const path of paths) {
          const value = previews[path];
          if (this.cache.size >= 144) this.cache.delete(this.cache.keys().next().value!);
          this.cache.set(path, value);
          const callback = this.pending.get(path);
          this.pending.delete(path);
          callback?.(value);
        }
      }
    } finally {
      this.active = false;
    }
  }
}

export function DeviceThumbnail({ file, queue }: { file: DiscoveredMediaFile; queue: DeviceThumbnailQueue }) {
  const container = useRef<HTMLSpanElement>(null);
  const [preview, setPreview] = useState<string>();
  useEffect(() => {
    setPreview(undefined);
    let cancel: (() => void) | undefined;
    const element = container.current;
    if (!element) return;
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return;
      observer.disconnect();
      cancel = queue.request(file.source_path, setPreview);
    }, { rootMargin: "48px" });
    observer.observe(element);
    return () => {
      observer.disconnect();
      cancel?.();
    };
  }, [file.source_path, queue]);
  return (
    <span className="media-thumbnail" ref={container}>
      {preview ? <img src={`data:image/jpeg;base64,${preview}`} alt="" decoding="async" />
        : file.is_video ? <Video size={23} strokeWidth={1.5} /> : <Image size={23} strokeWidth={1.5} />}
      {preview && file.is_video && <span className="play-badge"><Video size={15} /></span>}
    </span>
  );
}
