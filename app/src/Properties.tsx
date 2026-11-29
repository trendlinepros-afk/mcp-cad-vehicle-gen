import type { ExcavatorParams, Field } from "./api";

const toHex = (c: [number, number, number]) =>
  "#" + c.map((v) => Math.round(v * 255).toString(16).padStart(2, "0")).join("");
const fromHex = (h: string): [number, number, number] => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255) as [number, number, number];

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
  const groups = [...new Set(fields.map((f) => f.group))];
  const set = (key: string, value: number | [number, number, number]) => onChange({ ...params, [key]: value });
  return (
    <div className="properties">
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
        </fieldset>
      ))}
      <fieldset>
        <legend>Colours</legend>
        {(["paint", "undercarriage"] as const).map((k) => (
          <label key={k} className="prop colour">
            <span>{k === "paint" ? "Paint" : "Undercarriage"}</span>
            <input type="color" value={toHex(params[k])} onChange={(e) => set(k, fromHex(e.target.value))} />
          </label>
        ))}
      </fieldset>
    </div>
  );
}
