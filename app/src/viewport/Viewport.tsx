import type React from "react";
import { useEffect, useRef, useState } from "react";
import init, { Viewport as WasmViewport } from "./pkg/vs_viewport_web.js";
import type { BakeIndex, PickHit, Pin, PinStatus, PinView } from "../api";

interface Joint {
  node: number;
  name: string;
  kind: "angle" | "distance";
  min: number;
  max: number;
  default: number;
}

let wasmReady: Promise<unknown> | null = null;

const VIEWS = [
  { id: "three_quarter", label: "3/4" },
  { id: "front", label: "Front" },
  { id: "side", label: "Side" },
  { id: "top", label: "Top" },
];

const deg = (r: number) => Math.round((r * 180) / Math.PI);
const LABELS: Record<string, string> = { track_l: "track L", track_r: "track R" };
// Track travel is unbounded in the game; the slider shows a few metres.
const range = (j: Joint) => (j.kind === "distance" ? [-5, 5] : [j.min, j.max]);
const show = (j: Joint, v: number) => (j.kind === "distance" ? `${v.toFixed(1)} m` : `${deg(v)}°`);

// Pin colours (linear RGB for the 3D balls, CSS for the labels).
const PIN_COLOURS: Record<PinStatus, { rgb: [number, number, number]; css: string }> = {
  open: { rgb: [0.9, 0.08, 0.05], css: "#e5534b" },
  planned: { rgb: [0.95, 0.55, 0.02], css: "#f2a20c" },
  fixed: { rgb: [0.1, 0.6, 0.15], css: "#4cae4f" },
  wont_fix: { rgb: [0.35, 0.35, 0.38], css: "#8e98a8" },
};

export interface ViewportProps {
  sceneJson: string | null;
  pins?: Pin[];
  /** Fly to this pin when `key` changes. */
  focus?: { pin: Pin; key: number } | null;
  onDropPin?: (hit: PickHit, note: string, view: PinView) => void;
  onSelectPin?: (pin: Pin) => void;
  /** Overlays drawn over the 3D view (chat, empty state). */
  children?: React.ReactNode;
  /** Baked maps for this scene, and how to fetch one PNG. */
  textures?: { index: BakeIndex; load: (key: string, kind: "albedo" | "normal" | "orm") => Promise<ArrayBuffer> } | null;
}

/** Decode a PNG to raw RGBA without colour management (normal and ORM
 * maps are data, not colours). */
async function decodePng(buf: ArrayBuffer): Promise<{ size: number; data: Uint8Array }> {
  const bmp = await createImageBitmap(new Blob([buf], { type: "image/png" }), {
    colorSpaceConversion: "none",
    premultiplyAlpha: "none",
  });
  const size = bmp.width;
  const c = new OffscreenCanvas(bmp.width, bmp.height);
  const ctx = c.getContext("2d", { willReadFrequently: true }) as OffscreenCanvasRenderingContext2D;
  ctx.drawImage(bmp, 0, 0);
  const d = ctx.getImageData(0, 0, bmp.width, bmp.height).data;
  bmp.close();
  return { size, data: new Uint8Array(d.buffer, d.byteOffset, d.byteLength) };
}

/** The 3D workspace: orbit, pan, zoom, pose joints, click a spot, drop pins. */
export function Viewport({ sceneJson, pins = [], focus, onDropPin, onSelectPin, children, textures }: ViewportProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const vpRef = useRef<WasmViewport | null>(null);
  const dirty = useRef(true);
  const [hit, setHit] = useState<PickHit | null>(null);
  const [note, setNote] = useState("");
  const [composing, setComposing] = useState(false);
  const [showPose, setShowPose] = useState(true);
  const labels = useRef<Map<string, HTMLElement>>(new Map());
  const selRef = useRef<HTMLDivElement>(null);
  const pinsRef = useRef<Pin[]>(pins);
  const hitRef = useRef<PickHit | null>(null);
  pinsRef.current = pins;
  hitRef.current = hit;
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState({ backend: "", triangles: 0 });
  const [joints, setJoints] = useState<Joint[]>([]);
  const [pose, setPose] = useState<Record<number, number>>({});

  // Create the GPU viewport once and keep a redraw-on-demand loop.
  useEffect(() => {
    const canvas = canvasRef.current!;
    let raf = 0;
    let disposed = false;
    const fit = () => {
      const dpr = window.devicePixelRatio || 1;
      canvas.width = Math.max(1, Math.round(canvas.clientWidth * dpr));
      canvas.height = Math.max(1, Math.round(canvas.clientHeight * dpr));
      vpRef.current?.resize(canvas.width, canvas.height);
      dirty.current = true;
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(canvas);
    wasmReady ??= init();
    wasmReady
      .then(() => WasmViewport.create(canvas))
      .then((vp) => {
        if (disposed) return vp.free();
        vpRef.current = vp;
        setInfo((i) => ({ ...i, backend: vp.backend() }));
        fit();
        let last = performance.now();
        const loop = (now: number) => {
          const vp = vpRef.current;
          if (vp && vp.tick((now - last) / 1000)) dirty.current = true;
          last = now;
          if (dirty.current && vp) {
            dirty.current = false;
            try {
              vp.render();
            } catch (e) {
              setError(String(e));
            }
            placeOverlays();
          }
          raf = requestAnimationFrame(loop);
        };
        raf = requestAnimationFrame(loop);
      })
      .catch((e) => setError(`The 3D viewport couldn't start: ${e}`));
    return () => {
      disposed = true;
      cancelAnimationFrame(raf);
      observer.disconnect();
      vpRef.current?.free();
      vpRef.current = null;
    };
  }, []);

  // Load a new scene (the pose is kept when only parameters changed).
  useEffect(() => {
    const load = () => {
      const vp = vpRef.current;
      if (!vp) return false;
      {
        try {
          // No model: an empty scene clears the view.
          vp.set_scene_json(sceneJson ?? '{"nodes":[],"materials":[]}');
        } catch (e) {
          setError(String(e));
          return true;
        }
        const js: Joint[] = JSON.parse(vp.joints_json());
        setTexSeq((n) => n + 1);
        setJoints(js);
        setPose(Object.fromEntries(js.map((j) => [j.node, vp.joint_value(j.node)])));
        setInfo((i) => ({ ...i, triangles: vp.triangle_count() }));
        dirty.current = true;
      }
      return true;
    };
    if (load()) return;
    const timer = setInterval(() => load() && clearInterval(timer), 50);
    return () => clearInterval(timer);
  }, [sceneJson]);

  // Baked maps: upload each texture set once, assign after every scene load.
  const [texSeq, setTexSeq] = useState(0);
  const [texState, setTexState] = useState<string | null>(null);
  const loading = useRef<Map<string, Promise<void>>>(new Map());
  useEffect(() => {
    const vp = vpRef.current;
    if (!vp || !textures) return;
    let live = true;
    const keys = [...new Set(textures.index.entries.map((e) => e.key))];
    let done = 0;
    const one = (key: string) => {
      if (vp.has_texture(key)) return Promise.resolve();
      let p = loading.current.get(key);
      if (!p) {
        p = (async () => {
          const [a, n, o] = await Promise.all(
            (["albedo", "normal", "orm"] as const).map(async (k) => decodePng(await textures.load(key, k))),
          );
          vp.upload_texture(key, a.size, a.data, n.data, o.data);
        })().finally(() => loading.current.delete(key));
        loading.current.set(key, p);
      }
      return p;
    };
    (async () => {
      for (const key of keys) {
        if (!live) return;
        try {
          await one(key);
        } catch (e) {
          console.warn("texture", key, e);
        }
        done++;
        if (live) setTexState(done < keys.length ? `Loading textures ${done}/${keys.length}` : null);
        for (const e of textures.index.entries) if (e.key === key) vp.assign_texture(e.node, e.surface, key);
        dirty.current = true;
      }
    })();
    return () => {
      live = false;
    };
  }, [texSeq, textures]);

  // Keep pin labels and the selection marker glued to their spots.
  const placeOverlays = () => {
    const vp = vpRef.current;
    if (!vp) return;
    const dpr = window.devicePixelRatio || 1;
    const place = (el: HTMLElement | null | undefined, node: number, l: number[]) => {
      if (!el) return;
      const [x, y, z] = vp.screen_of(node, l[0], l[1], l[2]);
      const visible = node >= 0 && z >= 0 && z <= 1;
      el.style.display = visible ? "" : "none";
      el.style.transform = `translate(${x / dpr}px, ${y / dpr}px)`;
    };
    for (const p of pinsRef.current) place(labels.current.get(p.id), vp.node_index(p.part), p.local);
    const h = hitRef.current;
    if (h) place(selRef.current, h.node, h.local);
  };

  // Show pins as balls in 3D too.
  useEffect(() => {
    const vp = vpRef.current;
    if (!vp) return;
    const list = pins
      .map((p) => ({ node: vp.node_index(p.part), local: p.local, color: PIN_COLOURS[p.status].rgb }))
      .filter((p) => p.node >= 0);
    try {
      vp.set_pins_json(JSON.stringify(list));
    } catch (e) {
      setError(String(e));
    }
    dirty.current = true;
  }, [pins, sceneJson]);

  // Fly to a pin when asked.
  useEffect(() => {
    const vp = vpRef.current;
    if (!vp || !focus) return;
    const node = vp.node_index(focus.pin.part);
    if (node < 0) return;
    const d = focus.pin.view ? Math.min(focus.pin.view.distance, 4) : 3;
    vp.fly_to(node, focus.pin.local[0], focus.pin.local[1], focus.pin.local[2], d);
    dirty.current = true;
  }, [focus]);

  const act = (f: (vp: WasmViewport) => void) => {
    if (vpRef.current) {
      f(vpRef.current);
      dirty.current = true;
    }
  };

  // Left drag: orbit. Right/middle drag or Shift+drag: pan. Wheel: zoom.
  // A left click that didn't drag selects the spot under the cursor.
  const drag = useRef<{ x: number; y: number; pan: boolean; moved: number; button: number } | null>(null);
  const onPointerDown = (e: React.PointerEvent) => {
    (e.target as Element).setPointerCapture(e.pointerId);
    drag.current = { x: e.clientX, y: e.clientY, pan: e.button !== 0 || e.shiftKey, moved: 0, button: e.button };
  };
  const onPointerUp = (e: React.PointerEvent) => {
    const d = drag.current;
    drag.current = null;
    if (!d || d.button !== 0 || d.moved > 4 || !vpRef.current) return;
    const rect = (e.target as HTMLElement).getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const found: PickHit | null = JSON.parse(vpRef.current.pick((e.clientX - rect.left) * dpr, (e.clientY - rect.top) * dpr));
    setHit(found);
    setComposing(false);
    setNote("");
    dirty.current = true;
  };
  const drop = () => {
    const vp = vpRef.current;
    if (!vp || !hit || !note.trim()) return;
    onDropPin?.(hit, note.trim(), JSON.parse(vp.camera_json()));
    setHit(null);
    setComposing(false);
    setNote("");
  };
  const onPointerMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const dpr = window.devicePixelRatio || 1;
    const dx = (e.clientX - d.x) * dpr;
    const dy = (e.clientY - d.y) * dpr;
    d.x = e.clientX;
    d.y = e.clientY;
    d.moved += Math.abs(dx) + Math.abs(dy);
    if (d.moved > 4) act((vp) => (d.pan ? vp.pan(dx, dy) : vp.orbit(dx, dy)));
  };

  const setJoint = (node: number, value: number) => {
    setPose((p) => ({ ...p, [node]: value }));
    act((vp) => vp.set_joint(node, value));
  };

  return (
    <div className="viewport">
      <canvas
        ref={canvasRef}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onContextMenu={(e) => e.preventDefault()}
        onWheel={(e) => act((vp) => vp.zoom(e.deltaY))}
        onDoubleClick={() => act((vp) => vp.frame_all())}
      />
      {pins.map((p) => (
        <button
          key={p.id}
          ref={(el) => {
            if (el) labels.current.set(p.id, el);
            else labels.current.delete(p.id);
          }}
          className="pin-label"
          style={{ background: PIN_COLOURS[p.status].css }}
          title={`${p.part}: ${p.note}`}
          onClick={() => onSelectPin?.(p)}
        >
          {p.number}
        </button>
      ))}
      {hit && (
        <div ref={selRef} className="pick">
          <div className="pick-dot" />
          <div className="pick-card">
            <div className="small">
              <strong>{hit.part.replace(/_/g, " ")}</strong>
              <span className="muted"> · {hit.point.map((v) => v.toFixed(2)).join(", ")} m</span>
            </div>
            {composing ? (
              <>
                <textarea
                  autoFocus
                  placeholder="What's wrong here?"
                  value={note}
                  onChange={(e) => setNote(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && !e.shiftKey && (e.preventDefault(), drop())}
                />
                <div className="row">
                  <button onClick={drop} disabled={!note.trim()}>
                    Save pin
                  </button>
                  <button onClick={() => setHit(null)}>Cancel</button>
                </div>
              </>
            ) : (
              <div className="row">
                <button className="primary" onClick={() => setComposing(true)} disabled={!onDropPin}>
                  Drop pin here
                </button>
                <button onClick={() => setHit(null)}>×</button>
              </div>
            )}
          </div>
        </div>
      )}
      <div className="vp-toolbar">
        {VIEWS.map((v) => (
          <button key={v.id} onClick={() => act((vp) => vp.set_view(v.id))}>
            {v.label}
          </button>
        ))}
        <button onClick={() => act((vp) => vp.frame_all())} title="Fit (double-click)">
          Fit
        </button>
      </div>
      {joints.length > 0 && !showPose && (
        <button className="vp-pose-toggle" onClick={() => setShowPose(true)}>
          Pose ▸
        </button>
      )}
      {joints.length > 0 && showPose && (
        <div className="vp-joints">
          <button className="vp-pose-toggle inline" onClick={() => setShowPose(false)}>
            Pose ▾
          </button>
          {joints.map((j) => (
            <label key={j.node}>
              <span>{LABELS[j.name] ?? j.name}</span>
              <input
                type="range"
                min={range(j)[0]}
                max={range(j)[1]}
                step={j.kind === "distance" ? 0.01 : 0.005}
                value={pose[j.node] ?? j.default}
                onChange={(e) => setJoint(j.node, Number(e.target.value))}
              />
              <span className="muted">{show(j, pose[j.node] ?? j.default)}</span>
            </label>
          ))}
          <button
            onClick={() => {
              act((vp) => vp.reset_pose());
              setPose(Object.fromEntries(joints.map((j) => [j.node, j.default])));
            }}
          >
            Reset pose
          </button>
        </div>
      )}
      <div className="vp-status muted small">
        {info.backend && `${info.backend === "Gl" ? "WebGL2" : "WebGPU"} · `}
        {info.triangles.toLocaleString()} triangles{texState ? ` · ${texState}` : ""} · drag: orbit · right-drag or Shift-drag: pan · wheel: zoom · click: select a
        spot · double-click: fit
      </div>
      {error && <div className="vp-error">{error}</div>}
      {children}
    </div>
  );
}
