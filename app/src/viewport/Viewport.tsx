import { useEffect, useRef, useState } from "react";
import init, { Viewport as WasmViewport } from "./pkg/vs_viewport_web.js";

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

/** The 3D viewport: renders `sceneJson` with orbit/pan/zoom and joint sliders. */
export function Viewport({ sceneJson }: { sceneJson: string | null }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const vpRef = useRef<WasmViewport | null>(null);
  const dirty = useRef(true);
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
        const loop = () => {
          if (dirty.current && vpRef.current) {
            dirty.current = false;
            try {
              vpRef.current.render();
            } catch (e) {
              setError(String(e));
            }
          }
          raf = requestAnimationFrame(loop);
        };
        loop();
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
      if (sceneJson) {
        try {
          vp.set_scene_json(sceneJson);
        } catch (e) {
          setError(String(e));
          return true;
        }
        const js: Joint[] = JSON.parse(vp.joints_json());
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

  const act = (f: (vp: WasmViewport) => void) => {
    if (vpRef.current) {
      f(vpRef.current);
      dirty.current = true;
    }
  };

  // Left drag: orbit. Right/middle drag or Shift+drag: pan. Wheel: zoom.
  const drag = useRef<{ x: number; y: number; pan: boolean } | null>(null);
  const onPointerDown = (e: React.PointerEvent) => {
    (e.target as Element).setPointerCapture(e.pointerId);
    drag.current = { x: e.clientX, y: e.clientY, pan: e.button !== 0 || e.shiftKey };
  };
  const onPointerMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const dpr = window.devicePixelRatio || 1;
    const dx = (e.clientX - d.x) * dpr;
    const dy = (e.clientY - d.y) * dpr;
    d.x = e.clientX;
    d.y = e.clientY;
    act((vp) => (d.pan ? vp.pan(dx, dy) : vp.orbit(dx, dy)));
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
        onPointerUp={() => (drag.current = null)}
        onContextMenu={(e) => e.preventDefault()}
        onWheel={(e) => act((vp) => vp.zoom(e.deltaY))}
        onDoubleClick={() => act((vp) => vp.frame_all())}
      />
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
      {joints.length > 0 && (
        <div className="vp-joints">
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
        {info.triangles.toLocaleString()} triangles · drag to orbit, right-drag to pan, wheel to zoom
      </div>
      {error && <div className="vp-error">{error}</div>}
    </div>
  );
}
