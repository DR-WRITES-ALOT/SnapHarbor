import { ArrowLeft, ArrowRight, Camera, Folder, Images, LoaderCircle, Star, Video } from "lucide-react";
import { useMemo, useState } from "react";
import { useSync } from "../../context/SyncContext";
import type { SourceFolder, SyncedMediaItem } from "../../types";
import { MediaPreviewModal } from "../ui/MediaPreviewModal";
import { fileName, MediaThumbnail } from "../ui/MediaThumbnail";

export type VaultView = "photos" | "folders" | "favorites";
type Filter = "all" | "images" | "videos";
const PAGE_SIZE = 84;

function dateOf(item: SyncedMediaItem) {
  if (!item.media_created_at) return null;
  const date = new Date(item.media_created_at);
  return Number.isNaN(date.valueOf()) ? null : date;
}

const dateLabel = new Intl.DateTimeFormat(undefined, { weekday: "long", month: "long", day: "numeric", year: "numeric" });
const albumId = (folder: SourceFolder) => JSON.stringify([folder.device_id, folder.path]);
const albumName = (folder: SourceFolder) => folder.path.split("/").pop() || "Device root";

type Album = { id: string; source: SourceFolder; items: SyncedMediaItem[] };

function Welcome({ onBackup }: { onBackup: () => void }) {
  return (
    <section className="gallery-welcome">
      <div className="welcome-copy">
        <span className="welcome-icon"><Camera size={25} strokeWidth={1.7} /></span>
        <h2>Back up your<br className="wide-only" /> photos and videos</h2>
        <p>Plug in your phone to copy its photos and videos. Browse them here by date or in their original folders.</p>
        <button className="primary-button" onClick={onBackup}>Set up backup <ArrowRight size={17} /></button>
      </div>
      <img src="/library-welcome.webp" alt="" className="welcome-art" />
    </section>
  );
}

export function GalleryView({ view, onViewChange, search, onBackup }: {
  view: VaultView; onViewChange: (view: VaultView) => void; search: string; onBackup: () => void;
}) {
  const { galleryMedia, galleryLoading, galleryError, refreshGallery, recentMedia } = useSync();
  const [filter, setFilter] = useState<Filter>("all");
  const [album, setAlbum] = useState<string>();
  const [previewId, setPreviewId] = useState<number>();
  const [visible, setVisible] = useState(PAGE_SIZE);
  const sorted = useMemo(() => [...galleryMedia].sort((a, b) =>
    (dateOf(b)?.valueOf() ?? -Infinity) - (dateOf(a)?.valueOf() ?? -Infinity) || b.id - a.id,
  ), [galleryMedia]);

  const albums = useMemo(() => {
    const found = new Map<string, Album>();
    for (const item of sorted) {
      for (const source of item.folders) {
        const id = albumId(source);
        const entry = found.get(id);
        if (entry) entry.items.push(item);
        else found.set(id, { id, source, items: [item] });
      }
    }
    return [...found.values()].sort((a, b) => albumName(a.source).localeCompare(albumName(b.source))
      || a.source.path.localeCompare(b.source.path) || a.source.device_name.localeCompare(b.source.device_name));
  }, [sorted]);

  const activeAlbum = albums.find((entry) => entry.id === album);
  const query = search.trim().toLocaleLowerCase();
  const matchesSearch = (value: string) => value.toLocaleLowerCase().includes(query);
  const visibleAlbums = albums.filter(({ source, items }) => !query
    || matchesSearch(source.path) || matchesSearch(source.device_name) || items.some((item) => matchesSearch(fileName(item.local_path))));
  const files = (activeAlbum?.items ?? sorted).filter((item) =>
    (view !== "favorites" || item.is_favorite)
    && (filter === "all" || (filter === "videos" ? item.is_video : !item.is_video))
    && (!query || matchesSearch(fileName(item.local_path)) || item.folders.some((folder) => matchesSearch(folder.path))
      || matchesSearch(dateOf(item)?.toLocaleDateString(undefined, { dateStyle: "long" }) ?? "")),
  );
  const groups = new Map<string, SyncedMediaItem[]>();
  for (const item of files.slice(0, visible)) {
    const date = dateOf(item);
    const label = date ? dateLabel.format(date) : "Unknown date";
    const existing = groups.get(label);
    if (existing) existing.push(item);
    else groups.set(label, [item]);
  }

  const albumList = view === "folders" && !activeAlbum;
  const currentIndex = files.findIndex((item) => item.id === previewId);
  const heading = activeAlbum ? albumName(activeAlbum.source)
    : view === "photos" ? "Vault" : view === "folders" ? "Vault folders" : "Favorites";
  const noItems = albumList ? !visibleAlbums.length : !files.length;
  const showWelcome = !galleryLoading && !galleryError && sorted.length === 0 && !query && view !== "favorites";

  return (
    <div className="library content-width">
      <nav className="vault-nav" aria-label="Vault views">
        <button aria-current={view === "photos" ? "page" : undefined} onClick={() => onViewChange("photos")}><Images size={17} /> Timeline</button>
        <button aria-current={view === "folders" ? "page" : undefined} onClick={() => onViewChange("folders")}><Folder size={17} /> Folders</button>
        <button aria-current={view === "favorites" ? "page" : undefined} onClick={() => onViewChange("favorites")}><Star size={17} /> Favorites</button>
      </nav>
      {activeAlbum && <button className="quiet-button back-link" onClick={() => { setAlbum(undefined); setFilter("all"); setVisible(PAGE_SIZE); }}><ArrowLeft size={17} /> Vault folders</button>}
      <div className="page-heading">
        <div>
          <h1>{heading}</h1>
          {activeAlbum && <p>{activeAlbum.source.device_name} / {activeAlbum.source.path || "Device root"}</p>}
          {albumList && sorted.length > 0 && <p>{visibleAlbums.length.toLocaleString()} {visibleAlbums.length === 1 ? "folder" : "folders"}</p>}
          {!albumList && files.length > 0 && <p>{files.length.toLocaleString()} {files.length === 1 ? "item" : "items"}</p>}
        </div>
        {!albumList && sorted.length > 0 && (
          <div className="filter-row" aria-label="Filter media">
            <button aria-pressed={filter === "all"} onClick={() => { setFilter("all"); setVisible(PAGE_SIZE); }}>All</button>
            <button aria-pressed={filter === "images"} onClick={() => { setFilter("images"); setVisible(PAGE_SIZE); }}><Images size={16} /> Images</button>
            <button aria-pressed={filter === "videos"} onClick={() => { setFilter("videos"); setVisible(PAGE_SIZE); }}><Video size={17} /> Videos</button>
          </div>
        )}
      </div>
      {galleryLoading ? (
        <p className="state-note"><LoaderCircle className="spin" size={20} /> Loading your library</p>
      ) : galleryError ? (
        <div className="empty-state" role="alert"><h2>Couldn’t load the library</h2><p>{galleryError}</p>
          <button className="secondary-button" onClick={refreshGallery}>Try again</button></div>
      ) : showWelcome ? (
        <Welcome onBackup={onBackup} />
      ) : noItems ? (
        <div className="empty-state">
          {view === "favorites" && !query ? <Star size={34} strokeWidth={1.5} /> : <Images size={34} strokeWidth={1.5} />}
          <h2>{query ? "No matching items" : view === "favorites" ? "No favorites yet" : "No items to show"}</h2>
          {view === "favorites" && !query && <p>Open a photo or video and select the star to save it here.</p>}
        </div>
      ) : albumList ? (
        <div className="album-grid">
          {visibleAlbums.map(({ id, source, items }) => (
            <button key={id} className="album-tile" onClick={() => { setAlbum(id); setFilter("all"); setVisible(PAGE_SIZE); }}>
              <MediaThumbnail key={items[0].id} item={items[0]} />
              <span className="album-title"><Folder size={17} /> {albumName(source)}</span>
              <small>{source.device_name} · {items.length.toLocaleString()} {items.length === 1 ? "item" : "items"}</small>
              <small className="album-path">{source.path}</small>
            </button>
          ))}
        </div>
      ) : (
        <>
          {[...groups].map(([day, items]) => (
            <section className="date-section" key={day} aria-label={day}>
              <h2>{day}</h2>
              <div className="photo-grid">
                {items.map((item) => (
                  <button key={item.id} className="photo-tile" title={fileName(item.local_path)}
                    aria-label={`Open ${item.is_video ? "video" : "photo"} ${fileName(item.local_path)}`} onClick={() => setPreviewId(item.id)}>
                    <MediaThumbnail item={item} />
                    {item.is_favorite && <span className="favorite-badge"><Star size={14} fill="currentColor" /></span>}
                  </button>
                ))}
              </div>
            </section>
          ))}
          {visible < files.length && <button className="secondary-button show-more" onClick={() => setVisible((count) => count + PAGE_SIZE)}>Show more</button>}
        </>
      )}
      {view === "photos" && !query && recentMedia.length > 0 && <details className="panel recent-history">
        <summary><Folder size={17} /> Recent backups</summary>
        <ul className="file-list">
          {recentMedia.map((item) => <li key={item.id}><span>{fileName(item.local_path)}</span>
            <small>{new Date(item.synced_at.replace(" ", "T") + "Z").toLocaleDateString()}</small></li>)}
        </ul>
      </details>}
      {currentIndex >= 0 && <MediaPreviewModal key={previewId} item={files[currentIndex]} onClose={() => setPreviewId(undefined)}
        onPrevious={currentIndex > 0 ? () => setPreviewId(files[currentIndex - 1].id) : undefined}
        onNext={currentIndex + 1 < files.length ? () => setPreviewId(files[currentIndex + 1].id) : undefined} />}
    </div>
  );
}
