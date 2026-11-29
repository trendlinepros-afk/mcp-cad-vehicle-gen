import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Photo } from "./api";

const readAsDataUrl = (blob: Blob) =>
  new Promise<string>((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result));
    r.onerror = () => reject(r.error);
    r.readAsDataURL(blob);
  });

/** Add image files/blobs to the project. Returns how many were added and any errors. */
export async function addImages(path: string, items: { name: string; blob: Blob }[]) {
  let added = 0;
  const errors: string[] = [];
  for (const it of items) {
    if (!it.blob.type.startsWith("image/")) continue;
    try {
      await api.addPhoto(path, it.name, await readAsDataUrl(it.blob));
      added++;
    } catch (e) {
      errors.push(`${it.name}: ${e}`);
    }
  }
  return { added, errors };
}

/** Images on the clipboard (Paste button). */
export async function clipboardImages(): Promise<{ name: string; blob: Blob }[]> {
  const out: { name: string; blob: Blob }[] = [];
  const items = await navigator.clipboard.read();
  for (const item of items) {
    const type = item.types.find((t) => t.startsWith("image/"));
    if (type) out.push({ name: `pasted.${type.split("/")[1]}`, blob: await item.getType(type) });
  }
  return out;
}

const host = (u: string) => {
  try {
    return new URL(u).hostname;
  } catch {
    return u;
  }
};

/** Thumbnail that loads its data URL lazily. */
function Thumb({ path, photo, onOpen }: { path: string; photo: Photo; onOpen: () => void }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    api.readPhoto(path, photo.name, 360).then((s) => live && setSrc(s)).catch(() => {});
    return () => {
      live = false;
    };
  }, [path, photo.name]);
  return (
    <button className="thumb" onClick={onOpen} title={photo.source?.caption ?? photo.name}>
      {src ? <img src={src} alt={photo.name} /> : <span className="muted small">…</span>}
    </button>
  );
}

/** Reference photos: paste (Ctrl+V or button), browse, or drag and drop. */
export function Photos({ path, version, onChanged }: { path: string; version: number; onChanged: () => void }) {
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [msg, setMsg] = useState<string | null>(null);
  const [open, setOpen] = useState<{ photo: Photo; src: string | null } | null>(null);
  const [drag, setDrag] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);

  const refresh = useCallback(() => api.listPhotos(path).then(setPhotos), [path]);
  useEffect(() => {
    refresh();
  }, [refresh, version]);

  const add = async (items: { name: string; blob: Blob }[]) => {
    if (items.length === 0) {
      setMsg("No image found. Copy an image first (right-click › Copy image), then paste.");
      return;
    }
    setMsg("Adding…");
    const r = await addImages(path, items);
    setMsg(r.errors.length ? `Added ${r.added}. ${r.errors.join("; ")}` : `Added ${r.added} photo${r.added === 1 ? "" : "s"}.`);
    await refresh();
    onChanged();
  };

  const paste = async () => {
    try {
      await add(await clipboardImages());
    } catch {
      setMsg("Clipboard access was blocked: press Ctrl+V instead.");
    }
  };

  const show = async (photo: Photo) => {
    setOpen({ photo, src: null });
    const src = await api.readPhoto(path, photo.name);
    setOpen({ photo, src });
  };

  const user = photos.filter((p) => p.source?.origin !== "research");
  const found = photos.filter((p) => p.source?.origin === "research");

  return (
    <div
      className={`photos ${drag ? "drag" : ""}`}
      onDragOver={(e) => {
        e.preventDefault();
        setDrag(true);
      }}
      onDragLeave={() => setDrag(false)}
      onDrop={(e) => {
        e.preventDefault();
        setDrag(false);
        add([...e.dataTransfer.files].map((f) => ({ name: f.name, blob: f })));
      }}
    >
      <div className="photo-actions">
        <button className="primary" onClick={paste}>Paste</button>
        <button onClick={() => fileRef.current?.click()}>Browse…</button>
        <input
          ref={fileRef}
          type="file"
          accept="image/*"
          multiple
          hidden
          onChange={(e) => {
            const files = [...(e.target.files ?? [])];
            e.target.value = "";
            add(files.map((f) => ({ name: f.name, blob: f })));
          }}
        />
      </div>
      <p className="muted small">
        Paste (Ctrl+V), browse, or drop photos here. Several angles work best: both sides, front, rear, 3/4 views, close-ups
        and the cab interior.
      </p>
      {msg && <p className="small">{msg}</p>}
      {photos.length === 0 && <div className="drop-hint">Drop photos here</div>}
      {user.length > 0 && (
        <>
          <h4>Your photos · {user.length}</h4>
          <div className="thumbs">
            {user.map((p) => (
              <Thumb key={p.name} path={path} photo={p} onOpen={() => show(p)} />
            ))}
          </div>
        </>
      )}
      {found.length > 0 && (
        <>
          <h4>Found by research · {found.length}</h4>
          <div className="thumbs">
            {found.map((p) => (
              <Thumb key={p.name} path={path} photo={p} onOpen={() => show(p)} />
            ))}
          </div>
        </>
      )}
      {open && (
        <div className="lightbox" onClick={() => setOpen(null)}>
          <div className="lightbox-inner" onClick={(e) => e.stopPropagation()}>
            {open.src ? <img src={open.src} alt={open.photo.name} /> : <p className="muted">Loading…</p>}
            <div className="row">
              <span className="small">
                {open.photo.name}
                {open.photo.source?.view && ` · ${open.photo.source.view}`}
                {open.photo.source?.page_url && (
                  <span className="muted"> · {host(open.photo.source.page_url)}</span>
                )}
              </span>
              <button
                onClick={async () => {
                  await api.deletePhoto(path, open.photo.name);
                  setOpen(null);
                  await refresh();
                  onChanged();
                }}
              >
                Delete
              </button>
              <button onClick={() => setOpen(null)}>Close</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
