import { useCallback, useEffect, useState } from "react";
import { api, MACHINE_CLASSES, type AppInfo, type MachineClass, type Project, type ProjectList } from "./api";
import { UpdateBanner } from "./Updater";

const PANELS = [
  { title: "Photo board", detail: "Drop photos, mark view angles and key points.", phase: 4 },
  { title: "3D viewport", detail: "PBR render, motion sliders, clearance heat-map.", phase: 1 },
  { title: "Parts tree", detail: "Every part and parameter, editable by hand.", phase: 2 },
  { title: "AI chat", detail: "Ask Claude for changes; every edit is an undoable step.", phase: 3 },
  { title: "Checks", detail: "Clearance, budget, branding, mirrors, pivots.", phase: 2 },
  { title: "Export", detail: "glTF + collision + LODs + spec JSON to Unreal.", phase: 5 },
];

function classLabel(c: MachineClass) {
  return MACHINE_CLASSES.find((m) => m.value === c)?.label ?? c;
}

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [list, setList] = useState<ProjectList>({ projects: [], broken: [] });
  const [selected, setSelected] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [machineClass, setMachineClass] = useState<MachineClass>("excavator");

  const refresh = useCallback(async () => {
    try {
      setList(await api.listProjects());
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    api.appInfo().then(setInfo).catch((e) => setError(String(e)));
    refresh();
  }, [refresh]);

  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const p = await api.createProject(name, machineClass);
      setName("");
      await refresh();
      setSelected(p.path);
    } catch (err) {
      setError(String(err));
    }
  };

  const current: Project | undefined = list.projects.find((p) => p.path === selected);

  return (
    <div className="app">
      <UpdateBanner />
      <aside className="sidebar">
        <header>
          <h1>Vehicle Studio</h1>
          {info && <span className="muted">v{info.version}</span>}
        </header>

        <form className="new-project" onSubmit={create}>
          <input
            placeholder="New machine, e.g. 20 t excavator"
            value={name}
            onChange={(e) => setName(e.target.value)}
            maxLength={120}
          />
          <div className="row">
            <select value={machineClass} onChange={(e) => setMachineClass(e.target.value as MachineClass)}>
              {MACHINE_CLASSES.map((m) => (
                <option key={m.value} value={m.value}>{m.label}</option>
              ))}
            </select>
            <button type="submit" disabled={!name.trim()}>Create</button>
          </div>
        </form>

        <nav className="projects">
          {list.projects.length === 0 && <p className="muted">No machines yet.</p>}
          {list.projects.map((p) => (
            <button
              key={p.path}
              className={p.path === selected ? "project active" : "project"}
              onClick={() => setSelected(p.path)}
            >
              <span>{p.meta.name}</span>
              <span className="muted">{classLabel(p.meta.machine_class)}</span>
            </button>
          ))}
          {list.broken.map((b) => (
            <div key={b.path} className="project broken" title={b.error}>
              <span>{b.path.split(/[\\/]/).pop()}</span>
              <span className="muted">can't be read</span>
            </div>
          ))}
        </nav>

        {info && <footer className="muted small">Projects folder: {info.projects_root}</footer>}
      </aside>

      <main className="main">
        {error && (
          <div className="error" onClick={() => setError(null)}>
            {error}
          </div>
        )}
        {current ? (
          <>
            <h2>{current.meta.name}</h2>
            <p className="muted">
              {classLabel(current.meta.machine_class)} · created {new Date(current.meta.created).toLocaleString()} ·{" "}
              {current.path}
            </p>
            <div className="panels">
              {PANELS.map((panel) => (
                <section key={panel.title} className="panel">
                  <h3>{panel.title}</h3>
                  <p>{panel.detail}</p>
                  <span className="tag">Phase {panel.phase}</span>
                </section>
              ))}
            </div>
          </>
        ) : (
          <div className="empty">
            <h2>Pick or create a machine</h2>
            <p className="muted">Each machine is a project folder with its photos, spec, versions and exports.</p>
            {info && <p className="muted small">Geometry kernel: {info.kernel}</p>}
          </div>
        )}
      </main>
    </div>
  );
}
