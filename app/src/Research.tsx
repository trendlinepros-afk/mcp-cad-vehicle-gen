import { useEffect, useState } from "react";
import { api, type MachineDoc, type MachineSpec, type Project } from "./api";

/** Real-machine identity and researched specs. Research runs through the
 * Claude API when a key is set; over MCP, Claude fills the spec itself. */
export function Research({
  project,
  machine,
  onMachine,
  onChanged,
  specVersion,
}: {
  project: Project;
  machine: MachineDoc | null;
  onMachine: (m: MachineDoc) => void;
  /** Research changed project files (photos, maybe the model). */
  onChanged: () => void;
  specVersion: number;
}) {
  const [identity, setIdentity] = useState({
    make: project.meta.make ?? "",
    model: project.meta.model ?? "",
    variant: project.meta.variant ?? "",
  });
  const [spec, setSpec] = useState<MachineSpec | null>(null);
  const [hasKey, setHasKey] = useState(false);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);

  useEffect(() => {
    api.loadSpec(project.path).then(setSpec);
    api.apiKeyStatus().then(setHasKey);
  }, [project.path, specVersion]);

  const saveIdentity = () => api.setIdentity(project.path, identity.make, identity.model, identity.variant);
  const research = async () => {
    setBusy(true);
    setMsg("Claude is finding the spec sheet and 5 to 10 reference photos (outside and cab interior). This takes a few minutes…");
    try {
      await saveIdentity();
      const r = await api.researchSpec(project.path);
      setSpec(r.spec);
      const n = r.photos_saved.length;
      setMsg(
        `Found ${r.spec.values.length} values and ${n} reference photo${n === 1 ? "" : "s"}` +
          (n < 5 ? ` (fewer than 5 usable: paste or browse more in Photos)` : "") +
          (r.built ? ". Built the model from the spec." : "."),
      );
      onChanged();
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  };
  const apply = async () => {
    if (!machine) return;
    try {
      const r = await api.applySpec(project.path, machine);
      onMachine(r.machine);
      setMsg(`Applied ${r.applied.length} parameters (${r.applied.filter((a) => a.from === "spec").length} straight from the spec).`);
    } catch (e) {
      setMsg(String(e));
    }
  };
  const named = identity.make.trim() && identity.model.trim();

  return (
    <fieldset className="research">
      <legend>Real machine (optional)</legend>
      {(["make", "model", "variant"] as const).map((k) => (
        <label key={k} className="prop ident">
          <span>{k[0].toUpperCase() + k.slice(1)}</span>
          <input value={identity[k]} onChange={(e) => setIdentity({ ...identity, [k]: e.target.value })} onBlur={saveIdentity} />
        </label>
      ))}
      <p className="muted small">
        Photos alone are enough. With a make and model, the exact specifications are looked up and used. Names stay in the
        project only: they never appear on the model.
      </p>
      {named &&
        (hasKey ? (
          <button onClick={research} disabled={busy}>
            {busy ? "Researching…" : spec ? "Research again" : "Research specs"}
          </button>
        ) : (
          <p className="small">
            No API key: ask Claude over MCP to "research the specs for this machine", or add a key in Settings.
          </p>
        ))}
      {spec && spec.values.length > 0 && (
        <>
          <table className="spec">
            <tbody>
              {spec.values.map((v, i) => (
                <tr key={i} title={`${v.quote}\n${v.source_url}`}>
                  <td>{v.key.replace(/_/g, " ")}</td>
                  <td>
                    {Number(v.value.toFixed(3))} {v.unit}
                  </td>
                  <td className={v.confidence >= 0.9 ? "ok" : "warn"}>{v.confidence >= 0.9 ? "sheet" : "approx"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {spec.notes && <p className="muted small">{spec.notes}</p>}
          {machine?.family === "excavator" && <button onClick={apply}>Apply to model</button>}
        </>
      )}
      {msg && <p className="small muted">{msg}</p>}
    </fieldset>
  );
}
