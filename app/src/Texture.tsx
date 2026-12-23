import { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  api,
  type BakeIndex,
  type Finish,
  type Layers,
  type MaterialTexture,
  type Rgb,
  type SceneMaterial,
  type TextureCandidate,
  type TextureSet,
} from "./api";

const toSrgb = (c: number) => (c <= 0.0031308 ? c * 12.92 : 1.055 * Math.pow(c, 1 / 2.4) - 0.055);
const toHex = (c: Rgb) => "#" + c.map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, "0")).join("");
const fromHex = (h: string): Rgb => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255) as Rgb;

const LAYERS: { key: keyof Layers; label: string }[] = [
  { key: "chips", label: "Paint chips" },
  { key: "rust", label: "Rust" },
  { key: "dust", label: "Dust" },
  { key: "mud", label: "Mud" },
  { key: "fade", label: "Sun fade" },
  { key: "streaks", label: "Streaks, scratches" },
];
const FINISHES: Finish[] = [
  "paint", "bare_steel", "cast_iron", "chrome", "rubber", "glass", "leather", "fabric", "plastic", "floor_mat", "tread_plate", "screen",
];
const SEARCH_HINT: Partial<Record<Finish, string>> = {
  paint: "painted metal",
  bare_steel: "metal",
  chrome: "metal polished",
  rubber: "rubber",
  leather: "leather",
  fabric: "fabric",
  plastic: "plastic",
  floor_mat: "rubber",
  tread_plate: "diamond plate",
};

/** Search the online CC0 libraries and pick a scanned texture. */
function TexturePicker({ finish, onPick, onClose }: { finish: Finish; onPick: (spec: string) => void; onClose: () => void }) {
  const [q, setQ] = useState(SEARCH_HINT[finish] ?? "");
  const [hits, setHits] = useState<TextureCandidate[]>([]);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const search = async (query: string) => {
    if (!query.trim()) return;
    setBusy(true);
    setErr(null);
    try {
      setHits(await api.searchTextures(query));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => {
    search(q);
  }, []);
  return (
    <div className="lightbox" onClick={onClose}>
      <div className="picker" onClick={(e) => e.stopPropagation()}>
        <div className="row">
          <input
            autoFocus
            value={q}
            placeholder="leather, worn yellow paint, rubber mat…"
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && search(q)}
          />
          <button className="primary" onClick={() => search(q)} disabled={busy}>
            {busy ? "Searching…" : "Search"}
          </button>
          <button onClick={() => onPick("")} title="Use only the built-in procedural material">Procedural</button>
          <button onClick={onClose}>Close</button>
        </div>
        <p className="muted small">Free CC0 scanned textures from ambientCG and Poly Haven. Downloaded automatically when you bake.</p>
        {err && <p className="error-text small">{err}</p>}
        <div className="picker-grid">
          {hits.map((h) => (
            <button key={h.spec} className="pick-tex" onClick={() => onPick(h.spec)} title={h.tags.join(", ")}>
              <img src={h.preview_url} alt={h.name} loading="lazy" />
              <span className="small">{h.name}</span>
              <span className="muted small">{h.spec.split(":")[0] === "ambientcg" ? "ambientCG" : "Poly Haven"}</span>
            </button>
          ))}
          {!busy && hits.length === 0 && !err && <p className="muted small">No results.</p>}
        </div>
      </div>
    </div>
  );
}
const DEFAULT_LAYERS: Layers = { chips: 1, rust: 1, dust: 1, mud: 1, fade: 1, streaks: 1 };

/** The texture step: comes after the model. Claude can do it from the
 * photos (chat or MCP), or set it by hand here. */
export function Texture({
  path,
  sceneJson,
  version,
  onChanged,
  onAsk,
  bake,
  bakeStale,
  onBaked,
  blocked,
}: {
  path: string;
  sceneJson: string | null;
  version: number;
  onChanged: () => void;
  onAsk: (text: string) => void;
  bake: BakeIndex | null;
  bakeStale: boolean;
  onBaked: () => void;
  /** Build rules broken: baking and export are locked. */
  blocked: boolean;
}) {
  const [tex, setTex] = useState<TextureSet | null>(null);
  const [sel, setSel] = useState<string>("");
  const dirty = useRef(false);
  const [baking, setBaking] = useState<{ fraction: number; message: string } | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [picking, setPicking] = useState(false);
  const [defaults, setDefaults] = useState<Record<string, string | null>>({});
  useEffect(() => {
    api.textureDefaults().then((d) => setDefaults(Object.fromEntries(d)));
    const un = listen<{ fraction: number; message: string }>("bake-progress", (e) => setBaking(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);
  const runBake = async () => {
    setBaking({ fraction: 0, message: "Starting" });
    setMsg(null);
    try {
      const i = await api.bakeTextures(path);
      const sets = new Set(i.entries.map((e) => e.key)).size;
      setMsg(`Baked ${sets} texture sets in ${Math.round(i.seconds)} s.`);
      onBaked();
    } catch (e) {
      setMsg(`Bake failed: ${e}`);
    } finally {
      setBaking(null);
    }
  };
  const runPack = async (textured: boolean) => {
    setMsg(textured ? "Exporting the game pack with pictures (bakes three times; takes minutes)…" : "Exporting the game pack…");
    try {
      const r = JSON.parse(await api.gamePack(path, true, textured));
      setMsg(`Game pack written: ${r.pack}${r.report?.warning ? ` (${r.report.warning})` : ""}`);
    } catch (e) {
      setMsg(`Game pack not exported: ${e}`);
    }
  };
  const runExport = async () => {
    setMsg("Exporting…");
    try {
      setMsg(`Exported for Unreal: ${await api.exportGlb(path)}`);
    } catch (e) {
      setMsg(`Export failed: ${e}`);
    }
  };

  // Material slots as built (before texture overrides would be ideal, but the
  // applied values are what the user sees, so start from those).
  const slots: SceneMaterial[] = useMemo(() => {
    if (!sceneJson) return [];
    try {
      const i = sceneJson.indexOf('"materials":');
      if (i < 0) return [];
      // Parse just the materials array, not the (large) meshes.
      let depth = 0;
      let j = sceneJson.indexOf("[", i);
      const start = j;
      for (; j < sceneJson.length; j++) {
        const ch = sceneJson[j];
        if (ch === "[") depth++;
        else if (ch === "]" && --depth === 0) break;
      }
      return JSON.parse(sceneJson.slice(start, j + 1));
    } catch {
      return [];
    }
  }, [sceneJson]);

  useEffect(() => {
    api.loadTexture(path).then(setTex);
  }, [path, version]);
  useEffect(() => {
    if (!sel && slots.length) setSel(slots[0].name);
  }, [slots, sel]);

  // Save shortly after the last change.
  useEffect(() => {
    if (!dirty.current || !tex) return;
    const t = setTimeout(async () => {
      dirty.current = false;
      await api.saveTexture(path, tex);
      onChanged();
    }, 350);
    return () => clearTimeout(t);
  }, [tex]);

  if (!sceneJson || slots.length === 0) {
    return <p className="muted small">Texturing comes after the model. Build the model first.</p>;
  }

  const start = () => {
    dirty.current = true;
    setTex({ condition: 0.35, materials: [], notes: "set by hand" });
  };

  const slot = slots.find((s) => s.name === sel);
  const entry: MaterialTexture | undefined = tex?.materials.find((m) => m.name === sel);
  const update = (change: Partial<MaterialTexture>) => {
    if (!tex) return;
    dirty.current = true;
    const others = tex.materials.filter((m) => m.name !== sel);
    setTex({ ...tex, materials: [...others, { ...(entry ?? { name: sel }), ...change }] });
  };
  const color: Rgb = entry?.color ?? (slot ? (slot.base_color.map(toSrgb) as Rgb) : [0.5, 0.5, 0.5]);
  const layers: Layers = entry?.layers ?? slot?.layers ?? DEFAULT_LAYERS;
  const cond = tex?.condition ?? 0.35;

  return (
    <div className="texture">
      <div className="step-card">
        <p className="small">
          {bake
            ? `Baked: ${new Set(bake.entries.map((e) => e.key)).size} texture sets, weathered to the settings below.`
            : bakeStale
              ? "Settings or model changed since the last bake: bake again to update the textures."
              : tex
                ? "Settings ready. Bake to make the real texture maps."
                : "Not textured yet: the model shows clean factory finish."}
        </p>
        {baking && (
          <div className="progress">
            <div style={{ width: `${Math.round(baking.fraction * 100)}%` }} />
            <span className="small muted">{baking.message}</span>
          </div>
        )}
        <div className="row">
          <button className="primary" onClick={() => onAsk("Run the texture step: study the photos (including the cab interior), set each material's colour, finish and weathering to match them, then bake_textures and render to check.")}>
            Texture from photos with Claude
          </button>
          <button className={bake ? "" : "primary"} onClick={runBake} disabled={!!baking || blocked} title={blocked ? "Fix the build rule violations first" : ""}>
            {baking ? "Baking…" : bake ? "Bake again" : "Bake textures"}
          </button>
          <button onClick={runExport} disabled={!!baking || blocked} title={blocked ? "Fix the build rule violations first" : "glTF binary with hierarchy, joints and baked maps"}>
            Export for Unreal
          </button>
          <button onClick={() => runPack(false)} disabled={!!baking || blocked} title="Dirt Digger machine pack: checked first, flat clean colours (the game ages them)">
            Export game pack
          </button>
          {!tex && <button onClick={start}>Set by hand</button>}
          {tex && (
            <button
              onClick={async () => {
                await api.clearTexture(path);
                setTex(null);
                onChanged();
              }}
            >
              Back to clean
            </button>
          )}
        </div>
        {tex?.notes && <p className="muted small">{tex.notes}</p>}
        {msg && <p className="small">{msg}</p>}
      </div>
      {tex && (
        <>
          <label className="prop two">
            <span>Textures</span>
            <select
              value={tex.textures ?? "own"}
              onChange={(e) => {
                dirty.current = true;
                setTex({ ...tex, textures: e.target.value as "own" | "library" });
              }}
              title="Own: the app's own patterns only, nothing downloaded (needed for game packs)"
            >
              <option value="own">Own patterns only</option>
              <option value="library">Allow library scans</option>
            </select>
          </label>
          <label className="prop">
            <span>Condition</span>
            <input
              type="range"
              min={0}
              max={1}
              step={0.01}
              value={cond}
              onChange={(e) => {
                dirty.current = true;
                setTex({ ...tex, condition: Number(e.target.value) });
              }}
            />
            <span className="muted small" style={{ gridColumn: "span 2" }}>
              {cond < 0.15 ? "New" : cond < 0.5 ? "Working" : cond < 0.8 ? "Worn" : "Derelict"}
            </span>
          </label>
          <div className="mat-pills">
            {slots.map((s) => (
              <button key={s.name} className={s.name === sel ? "active" : ""} onClick={() => setSel(s.name)}>
                <span className="swatch" style={{ background: toHex(s.base_color.map(toSrgb) as Rgb) }} />
                {s.name.replace(/^M_/, "").replace(/_/g, " ")}
              </button>
            ))}
          </div>
          {slot && (
            <fieldset>
              <legend>{slot.name}</legend>
              <label className="prop colour">
                <span>Colour</span>
                <input type="color" value={toHex(color)} onChange={(e) => update({ color: fromHex(e.target.value) })} />
              </label>
              <label className="prop two">
                <span>Texture</span>
                {(tex.textures ?? "own") === "own" ? (
                  <span className="muted small">The app's own pattern for this finish</span>
                ) : (
                  <button className="tex-choice" onClick={() => setPicking(true)} title="Search the texture libraries">
                    {(entry?.library ?? defaults[entry?.finish ?? slot.finish] ?? "") || "procedural"} · Change…
                  </button>
                )}
              </label>
              {picking && (
                <TexturePicker
                  finish={entry?.finish ?? slot.finish}
                  onClose={() => setPicking(false)}
                  onPick={(spec) => {
                    update({ library: spec });
                    setPicking(false);
                  }}
                />
              )}
              <label className="prop two">
                <span>Finish</span>
                <select value={entry?.finish ?? slot.finish} onChange={(e) => update({ finish: e.target.value as Finish })}>
                  {FINISHES.map((f) => (
                    <option key={f} value={f}>
                      {f.replace("_", " ")}
                    </option>
                  ))}
                </select>
              </label>
              {(
                [
                  ["roughness", "Roughness", 1],
                  ["metallic", "Metallic", 1],
                  ["wear", "Collects grime", 1],
                ] as const
              ).map(([k, label, max]) => (
                <label key={k} className="prop slider">
                  <span>{label}</span>
                  <input
                    type="range"
                    min={0}
                    max={max}
                    step={0.01}
                    value={(entry?.[k] as number | undefined) ?? slot[k]}
                    onChange={(e) => update({ [k]: Number(e.target.value) })}
                  />
                  <span className="muted small">{((entry?.[k] as number | undefined) ?? slot[k]).toFixed(2)}</span>
                </label>
              ))}
              {LAYERS.map(({ key, label }) => (
                <label key={key} className="prop slider">
                  <span>{label}</span>
                  <input
                    type="range"
                    min={0}
                    max={3}
                    step={0.05}
                    value={layers[key]}
                    onChange={(e) => update({ layers: { ...layers, [key]: Number(e.target.value) } })}
                  />
                  <span className="muted small">{layers[key].toFixed(2)}</span>
                </label>
              ))}
            </fieldset>
          )}
        </>
      )}
    </div>
  );
}
