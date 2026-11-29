import { useEffect, useState } from "react";
import { api, type ExcavatorParams, type Field, type MachineDoc, type Rgb } from "./api";

const toHex = (c: Rgb) => "#" + c.map((v) => Math.round(v * 255).toString(16).padStart(2, "0")).join("");
const fromHex = (h: string): Rgb => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255) as Rgb;

const COLOURS: { key: keyof ExcavatorParams & string; label: string }[] = [
  { key: "paint", label: "Paint" },
  { key: "cylinder_paint", label: "Cylinders" },
  { key: "bucket_paint", label: "Bucket" },
  { key: "undercarriage", label: "Undercarriage" },
];

/** Every parameter of the machine, editable by hand. */
export function Properties({
  fields,
  params,
  onChange,
}: {
  fields: Field[];
  params: ExcavatorParams;
  onChange: (p: ExcavatorParams) => void;
}) {
  const [presets, setPresets] = useState<{ name: string; machine: MachineDoc }[]>([]);
  useEffect(() => {
    api.machinePresets().then(setPresets).catch(() => setPresets([]));
  }, []);
  const groups = [...new Set(fields.map((f) => f.group))];
  const set = (key: string, value: number | boolean | Rgb) => onChange({ ...params, [key]: value });
  return (
    <div className="properties">
      {presets.length > 0 && (
        <label className="prop preset">
          <span>Start from</span>
          <select
            value=""
            onChange={(e) => {
              const p = presets.find((x) => x.name === e.target.value);
              if (p && p.machine.family === "excavator") onChange(p.machine.params);
            }}
          >
            <option value="" disabled>
              Machine class…
            </option>
            {presets.map((p) => (
              <option key={p.name} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
      )}
      {groups.map((g) => (
        <fieldset key={g}>
          <legend>{g}</legend>
          {fields
            .filter((f) => f.group === g)
            .map((f) => {
              const v = params[f.key] as number;
              return (
                <label key={f.key} className="prop">
                  <span>{f.label}</span>
                  <input
                    type="range"
                    min={f.min}
                    max={f.max}
                    step={0.01}
                    value={v}
                    onChange={(e) => set(f.key, Number(e.target.value))}
                  />
                  <input
                    type="number"
                    min={f.min}
                    max={f.max}
                    step={0.01}
                    value={Number(v.toFixed(3))}
                    onChange={(e) => {
                      const n = Number(e.target.value);
                      if (Number.isFinite(n) && n >= f.min && n <= f.max) set(f.key, n);
                    }}
                  />
                  <span className="muted small">m</span>
                </label>
              );
            })}
          {g === "Cab" && (
            <label className="prop check">
              <span>Front guard bars</span>
              <input
                type="checkbox"
                checked={params.front_guard}
                onChange={(e) => set("front_guard", e.target.checked)}
              />
            </label>
          )}
        </fieldset>
      ))}
      <fieldset>
        <legend>Appearance</legend>
        <label className="prop">
          <span>Condition</span>
          <input
            type="range"
            min={0}
            max={1}
            step={0.01}
            value={params.condition as number}
            onChange={(e) => set("condition", Number(e.target.value))}
          />
          <span className="muted small" style={{ gridColumn: "span 2" }}>
            {(params.condition as number) < 0.15
              ? "New"
              : (params.condition as number) < 0.5
                ? "Working"
                : (params.condition as number) < 0.8
                  ? "Worn"
                  : "Derelict"}
          </span>
        </label>
        {COLOURS.map(({ key, label }) => (
          <label key={key} className="prop colour">
            <span>{label}</span>
            <input type="color" value={toHex(params[key] as Rgb)} onChange={(e) => set(key, fromHex(e.target.value))} />
          </label>
        ))}
      </fieldset>
    </div>
  );
}
