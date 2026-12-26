import { convertFileSrc } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { Image, Play } from "lucide-react";
import type { SyncedMediaItem } from "../../types";

export function mediaUrl(id: number) {
  return convertFileSrc(String(id), "harbor-media");
}

export function fileName(path: string) {
  return path.split(/[/\\]/).pop() || path;
}

export function MediaThumbnail({ item }: { item: SyncedMediaItem }) {
  const host = useRef<HTMLSpanElement>(null);
  const [visible, setVisible] = useState(false);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!item.is_video || !host.current) return;
    const observer = new IntersectionObserver(([entry]) => {
      if (entry.isIntersecting) {
        setVisible(true);
        observer.disconnect();
      }
    }, { rootMargin: "100px" });
    observer.observe(host.current);
    return () => observer.disconnect();
  }, [item.is_video]);

  return (
    <span className="media-thumbnail" ref={host}>
      {item.is_video ? (
        <>
          {visible && !failed && <video src={mediaUrl(item.id) + "#t=0.1"} preload="metadata" muted playsInline
            tabIndex={-1} aria-hidden="true" onError={() => setFailed(true)} />}
          <span className="play-badge"><Play size={15} fill="currentColor" /></span>
        </>
      ) : failed ? <Image size={28} strokeWidth={1.4} /> : (
        <img src={mediaUrl(item.id)} alt="" loading="lazy" decoding="async" onError={() => setFailed(true)} />
      )}
    </span>
  );
}
