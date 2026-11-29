import { useEffect, useRef, useState } from "react";
import { api, type Field, type MachineDoc, type Project } from "./api";
import { Properties } from "./Properties";
import { Viewport } from "./viewport/Viewport";

const NEXT = [
  { title: "Photo board", phase: 4 },
  { title: "AI chat", phase: 3 },
  { title: "Checks", phase: 2 },
  { title: "Export to Unreal", phase: 5 },
];

/** One open machine: viewport, properties and (soon) the other panels. */
export function Workspace({ project, fields }: { project: Project; fields: Record<string, Field[]> }) {
  const [machine, setMachine] = useState<MachineDoc | null | undefined>(undefined);
  const [sceneJson, setSceneJson] = useState<string | null>(null);
  const [kernel, setKernel] = useState<{ name: string; problem: string | null }>({ name: "", problem: null });
  const [problem, setProblem] = useState<string | null>(null);
  const [saveState, setSaveState] = useState<"saved" | "saving" | "unsaved" | "error">("saved");
  const buildSeq = useRef(0);
  const loaded = useRef(false);

  useEffect(() => {
    api
      .loadMachine(project.path)
      .then((m) => setMachine(m))
      .catch((e) => setProblem(String(e)));
  }, [project.path]);

  // Rebuild on every change; ignore results that arrive out of order.
  useEffect(() => {
    if (!machine) return;
    const seq = ++buildSeq.current;
    api
      .buildScene(machine)
      .then((r) => {
        if (seq !== buildSeq.current) return;
        setSceneJson(r.scene);
        setKernel({ name: r.kernel, problem: r.worker_problem });
        setProblem(null);
      })
      .catch((e) => seq === buildSeq.current && setProblem(String(e)));
  }, [machine]);

  // Autosave shortly after the last edit (not on the initial load).
  useEffect(() => {
    if (!machine) return;
    if (!loaded.current) {
      loaded.current = true;
      return;
    }
    setSaveState("unsaved");
    const timer = setTimeout(() => {
      setSaveState("saving");
      api
        .saveMachine(project.path, machine)
        .then(() => setSaveState("saved"))
        .catch((e) => {
          setSaveState("error");
          setProblem(`Couldn't save: ${e}`);
        });
    }, 500);
    return () => clearTimeout(timer);
  }, [machine, project.path]);

  return (
    <div className="workspace">
      <header className="ws-header">
        <div>
          <h2>{project.meta.name}</h2>
          <p className="muted small">{project.path}</p>
        </div>
        <span className="kernel muted small" title={kernel.problem ?? ""}>
          {kernel.name && (kernel.name === "preview" ? "Preview geometry (no fillets)" : `CAD kernel: ${kernel.name}`)}
          {kernel.problem && " ⚠"}
        </span>
        <span className={`save ${saveState}`}>
          {{ saved: "Saved", saving: "Saving…", unsaved: "Editing…", error: "Not saved" }[saveState]}
        </span>
      </header>
      <div className="ws-body">
        <div className="ws-center">
          {machine === null ? (
            <div className="empty">
              <h3>No generator for this machine class yet</h3>
              <p className="muted">Excavators are in the part library now; dozers, loaders, trucks, trailers, wash plants and cranes follow in phase 6.</p>
            </div>
          ) : (
            <Viewport sceneJson={sceneJson} />
          )}
          {problem && <div className="error" onClick={() => setProblem(null)}>{problem}</div>}
          <div className="next">
            {NEXT.map((n) => (
              <span key={n.title} className="tag">
                {n.title} · phase {n.phase}
              </span>
            ))}
          </div>
        </div>
        {machine && (
          <aside className="ws-side">
            <h3>Parameters</h3>
            <Properties
              fields={fields[machine.family] ?? []}
              params={machine.params}
              onChange={(params) => setMachine({ ...machine, params })}
            />
          </aside>
        )}
      </div>
    </div>
  );
}
