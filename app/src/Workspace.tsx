import { useEffect, useRef, useState } from "react";
import { api, type Field, type MachineDoc, type Pin, type PickHit, type PinView, type Project } from "./api";
import { Pins } from "./Pins";
import { Properties } from "./Properties";
import { Research } from "./Research";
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
  const lastStamp = useRef(0);
  const [specVersion, setSpecVersion] = useState(0);
  const [pins, setPins] = useState<Pin[]>([]);
  const [focus, setFocus] = useState<{ pin: Pin; key: number } | null>(null);
  const [sideTab, setSideTab] = useState<"pins" | "machine">("machine");

  const refreshPins = () => api.listPins(project.path).then(setPins);
  useEffect(() => {
    refreshPins();
  }, [project.path, specVersion]);
  const dropPin = async (hit: PickHit, note: string, view: PinView) => {
    try {
      await api.addPin(project.path, { part: hit.part, local: hit.local, world: hit.point, normal: hit.normal, note, author: "user", view });
      lastStamp.current = await api.projectStamp(project.path);
      await refreshPins();
      setSideTab("pins");
    } catch (e) {
      setProblem(String(e));
    }
  };
  const focusPin = (pin: Pin) => setFocus({ pin, key: Date.now() });

  useEffect(() => {
    api
      .loadMachine(project.path)
      .then((m) => setMachine(m))
      .catch((e) => setProblem(String(e)));
  }, [project.path]);

  // Pick up edits made outside the app (Claude over MCP) while it's open.
  useEffect(() => {
    api.projectStamp(project.path).then((t) => (lastStamp.current = t));
    const timer = setInterval(async () => {
      const t = await api.projectStamp(project.path);
      if (t > lastStamp.current + 50 && saveState === "saved") {
        lastStamp.current = t;
        loaded.current = false; // don't echo the reload back as a save
        setMachine(await api.loadMachine(project.path));
        setSpecVersion((v) => v + 1);
      }
    }, 2000);
    return () => clearInterval(timer);
  }, [project.path, saveState]);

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
        .then(async () => {
          lastStamp.current = await api.projectStamp(project.path);
          setSaveState("saved");
        })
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
          <Viewport sceneJson={sceneJson} pins={pins} focus={focus} onDropPin={dropPin} onSelectPin={focusPin} />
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
            <div className="tabs">
              <button className={sideTab === "machine" ? "active" : ""} onClick={() => setSideTab("machine")}>
                Machine
              </button>
              <button className={sideTab === "pins" ? "active" : ""} onClick={() => setSideTab("pins")}>
                Pins {pins.filter((p) => p.status === "open" || p.status === "planned").length || ""}
              </button>
            </div>
            {sideTab === "pins" ? (
              <Pins
                pins={pins}
                onFocus={focusPin}
                onUpdate={async (p, change) => {
                  await api.updatePin(project.path, p.id, change);
                  lastStamp.current = await api.projectStamp(project.path);
                  refreshPins();
                }}
                onDelete={async (p) => {
                  await api.deletePin(project.path, p.id);
                  lastStamp.current = await api.projectStamp(project.path);
                  refreshPins();
                }}
              />
            ) : (
            <>
            <Research project={project} machine={machine} onMachine={setMachine} specVersion={specVersion} />
            {machine.family === "excavator" ? (
              <>
                <h3>Parameters</h3>
                <Properties
                  fields={fields[machine.family] ?? []}
                  params={machine.params}
                  onChange={(params) => setMachine({ ...machine, params })}
                />
              </>
            ) : (
              <>
                <h3>Parts</h3>
                {machine.params.parts.length === 0 ? (
                  <p className="muted small">
                    Custom equipment is assembled from CAD parts by Claude, from your photos and the spec. Connect Claude
                    over MCP (Settings) and ask it to build this machine; it appears here as it works.
                  </p>
                ) : (
                  <ul className="parts">
                    {machine.params.parts.map((p) => (
                      <li key={p.name}>
                        <span>{p.name}</span> <span className="muted small">{p.shape.type} · {p.material}</span>
                      </li>
                    ))}
                  </ul>
                )}
              </>
            )}
            </>
            )}
          </aside>
        )}
      </div>
    </div>
  );
}
