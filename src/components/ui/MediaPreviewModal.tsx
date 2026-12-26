import { useEffect, useRef, useState } from "react";
import { ArrowUpRight, ChevronLeft, ChevronRight, FolderOpen, ImageOff, LoaderCircle, RotateCcw, Star, X, ZoomIn, ZoomOut } from "lucide-react";
import { useSync } from "../../context/SyncContext";
import { tauriApi } from "../../services/tauriApi";
import type { SyncedMediaItem } from "../../types";
import { fileName, mediaUrl } from "./MediaThumbnail";

interface ViewerProps {
  item: SyncedMediaItem;
  onClose: () => void;
  onPrevious?: () => void;
  onNext?: () => void;
}

export function MediaPreviewModal({ item, onClose, onPrevious, onNext }: ViewerProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [ready, setReady] = useState(false);
  const [failed, setFailed] = useState(false);
  const [zoomed, setZoomed] = useState(false);
  const { toggleFavorite, addToast, unsyncMedia, isSyncing } = useSync();
  const date = item.media_created_at ? new Date(item.media_created_at) : null;
  const name = fileName(item.local_path);

  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);

  async function openOriginal(reveal: boolean) {
    try {
      await tauriApi.openVaultMedia(item.id, reveal);
    } catch (error) {
      addToast("Could not open media", String(error), "error");
    }
  }

  return (
    <dialog ref={dialog} className="media-viewer" aria-label={name}
      onCancel={(event) => { event.preventDefault(); onClose(); }}
      onKeyDown={(event) => {
        if (event.target instanceof HTMLMediaElement) return;
        if (event.key === "ArrowLeft" && onPrevious) { event.preventDefault(); onPrevious(); }
        if (event.key === "ArrowRight" && onNext) { event.preventDefault(); onNext(); }
      }}>
      <header className="viewer-bar">
        <button className="icon-button" aria-label="Close preview" onClick={onClose}><X size={22} /></button>
        <div className="viewer-title">
          <strong>{name}</strong>
          {date && !Number.isNaN(date.valueOf()) && <span>{date.toLocaleDateString(undefined, { dateStyle: "long" })}</span>}
        </div>
        {!item.is_video && ready && <button className="icon-button" aria-label={zoomed ? "Zoom out" : "Zoom in"}
          onClick={() => setZoomed((old) => !old)}>{zoomed ? <ZoomOut size={21} /> : <ZoomIn size={21} />}</button>}
        <button className="icon-button" aria-label="Favorite" aria-pressed={item.is_favorite} onClick={() => toggleFavorite(item.id)}>
          <Star size={21} fill={item.is_favorite ? "currentColor" : "none"} />
        </button>
        {item.remote_path && <button className="icon-button" title="Reset backup record" aria-label="Reset backup record"
          disabled={isSyncing} onClick={() => unsyncMedia(item.device_id, item.remote_path!, name)}><RotateCcw size={19} /></button>}
        <button className="icon-button" title="Show in Explorer" aria-label="Show in Explorer" onClick={() => openOriginal(true)}><FolderOpen size={21} /></button>
        <button className="icon-button" title="Open original in Windows" aria-label="Open original in Windows" onClick={() => openOriginal(false)}><ArrowUpRight size={21} /></button>
      </header>
      <div className="viewer-stage">
        {onPrevious && <button className="icon-button viewer-previous" onClick={onPrevious} aria-label="Previous item"><ChevronLeft size={26} /></button>}
        {onNext && <button className="icon-button viewer-next" onClick={onNext} aria-label="Next item"><ChevronRight size={26} /></button>}
        {failed ? (
          <div className="viewer-fallback">
            <ImageOff size={42} strokeWidth={1.4} />
            <h2>Preview unavailable</h2>
            <p>Open the original file in your Windows photo or video app.</p>
            <button className="secondary-button" onClick={() => openOriginal(false)}><ArrowUpRight size={17} /> Open original</button>
          </div>
        ) : (
          <>
            {!ready && <LoaderCircle className="viewer-loading spin" size={28} role="status" aria-label="Loading preview" />}
            {item.is_video ? (
              <video src={mediaUrl(item.id)} controls preload="metadata" autoPlay playsInline
                aria-label={name} onLoadedData={() => setReady(true)} onError={() => setFailed(true)} />
            ) : (
              <div className={zoomed ? "viewer-image zoomed" : "viewer-image"}>
                <img src={mediaUrl(item.id)} alt={name} onLoad={() => setReady(true)} onError={() => setFailed(true)} />
              </div>
            )}
          </>
        )}
      </div>
      <footer className="viewer-footer">
        {item.folders.map((folder) => folder.path || "Device root").join(" · ")}
      </footer>
    </dialog>
  );
}
