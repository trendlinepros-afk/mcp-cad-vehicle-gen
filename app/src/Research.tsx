import { useEffect, useState } from "react";
import { api, type MachineSpec, type Project, type ResearchJob, type RunMarker } from "./api";
import { agreeToPay } from "./paid";

/** Real-machine identity and researched specs. Research runs through the
 * Claude API when a key is set; over MCP, Claude fills the spec itself. */
export function Research({
  project,
  specVersion,
  job,
  onStarted,
}: {
  project: Project;
  specVersion: number;
  /** The background research run (kept by the workspace across pages). */
  job: ResearchJob | null;
  onStarted: (job: ResearchJob) => void;
}) {
  const [identity, setIdentity] = useState({
    make: project.meta.make ?? "",
    model: project.meta.model ?? "",
    variant: project.meta.variant ?? "",
  });
  const [spec, setSpec] = useState<MachineSpec | null>(null);
  const [hasKey, setHasKey] = useState(false);
  const [error, setError] = useState<string | null>(null);
  /** Spending limit per research run (USD), kept in the project. */
  const [limit, setLimit] = useState<number | null>(null);
  useEffect(() => {
    api.researchBudget(project.path).then(setLimit).catch(() => {});
  }, [project.path]);
  const saveLimit = (v: string) => {
    const usd = Number(v);
    if (!(usd > 0)) return;
    api
      .setResearchBudget(project.path, usd)
      .then(setLimit)
      .catch((e) => setError(String(e)));
  };
  /** Research the app closed in the middle of. */
  const [interrupted, setInterrupted] = useState<RunMarker | null>(null);
  useEffect(() => {
    api.interruptedRuns(project.path).then((r) => setInterrupted(r.research)).catch(() => {});
  }, [project.path, job?.running]);
  const busy = !!job?.running;
  const msg = busy
    ? "Claude is finding the spec sheet and 5 to 10 reference photos (outside and cab interior). This takes a few minutes; it keeps going if you switch pages."
    : (error ?? job?.message ?? null);

  // The saved make and model (the project passed in can predate them).
  useEffect(() => {
    api
      .listProjects()
      .then((l) => {
        const m = l.projects.find((p) => p.path === project.path)?.meta;
        if (m) setIdentity({ make: m.make ?? "", model: m.model ?? "", variant: m.variant ?? "" });
      })
      .catch(() => {});
  }, [project.path]);
  useEffect(() => {
    api.loadSpec(project.path).then(setSpec);
    api.apiKeyStatus().then(setHasKey);
  }, [project.path, specVersion]);

  const saveIdentity = () => api.setIdentity(project.path, identity.make, identity.model, identity.variant);
  const research = async () => {
    if (!agreeToPay("research", limit ?? 3)) return;
    setError(null);
    try {
      await saveIdentity();
      onStarted(await api.startResearch(project.path));
    } catch (e) {
      setError(String(e));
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
      {named && hasKey && (
        <p className="small muted">
          Optional. Research spends your own money: it uses your Claude API key and stops at about ${(limit ?? 3).toFixed(2)}{" "}
          per run.
        </p>
      )}
      {named &&
        (hasKey ? (
          <div className="row">
            <button onClick={research} disabled={busy}>
              {busy ? "Researching…" : spec ? "Research again" : "Research specs"}
            </button>
            {limit !== null && (
              <label className="small muted" title="Most a research run may spend (USD, list prices)">
                Limit ${" "}
                <input
                  key={limit}
                  type="number"
                  min="0.1"
                  step="0.5"
                  defaultValue={limit}
                  style={{ width: "4.5em" }}
                  onBlur={(e) => saveLimit(e.target.value)}
                />
              </label>
            )}
          </div>
        ) : (
          <p className="small">
            Free: ask your connected Claude or ChatGPT to "research the specs for {project.meta.name} in Vehicle Studio". Or
            skip this: the app has typical sizes for every kind of machine.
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
        </>
      )}
      {interrupted && !busy && (
        <div className="chat-resume small">
          <strong>Research stopped when the app closed.</strong>
          <div className="row">
            {hasKey && named && (
              <button className="primary" onClick={research}>
                Resume research
              </button>
            )}
            <button
              onClick={() => {
                api.dismissRun(project.path, "research");
                setInterrupted(null);
              }}
            >
              Dismiss
            </button>
          </div>
        </div>
      )}
      {msg && <p className="small muted">{msg}</p>}
      {job && (job.running || job.stop_reason) && (
        <p className="small muted">
          Research: ${job.spent_usd.toFixed(2)} of ${job.limit_usd.toFixed(2)}
          {!job.running && job.stop_reason ? ` (${job.stop_reason})` : ""}
        </p>
      )}
    </fieldset>
  );
}
