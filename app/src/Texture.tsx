import { useEffect, useMemo, useRef, useState } from "react";
import { api, type Finish, type Layers, type MaterialTexture, type Rgb, type SceneMaterial, type TextureSet } from "./api";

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
const FINISHES: Finish[] = ["paint", "bare_steel", "glass", "rubber", "chrome"];
const DEFAULT_LAYERS: Layers = { chips: 1, rust: 1, dust: 1, mud: 1, fade: 1, streaks: 1 };

/** The texture step: comes after the model. Claude can do it from the
 * photos (chat or MCP), or set it by hand here. */
export function Texture({
  path,
  sceneJson,
  version,
  onChanged,
  onAsk,
}: {
  path: string;
  sceneJson: string | null;
  version: number;
  onChanged: () => void;
  onAsk: (text: string) => void;
}) {
  const [tex, setTex] = useState<TextureSet | null>(null);
  const [sel, setSel] = useState<string>("");
  const dirty = useRef(false);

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
          {tex
            ? "Textured. The model shows paint, wear and dirt as set below."
            : "Not textured yet: the model shows clean factory finish."}
        </p>
        <div className="row">
          <button className="primary" onClick={() => onAsk("Run the texture step: study the photos (including the cab interior) and paint and weather every material to match them. Then render to check.")}>
            Texture from photos with Claude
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
      </div>
      {tex && (
        <>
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
