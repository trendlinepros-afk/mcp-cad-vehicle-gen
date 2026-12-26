import { useCallback, useEffect, useState } from "react";
import { api, MACHINE_CLASSES, type AppInfo, type Field, type MachineClass, type Project, type ProjectList } from "./api";
import { UpdateCheck } from "./Updater";
import { Workspace } from "./Workspace";
import { Knowledge } from "./Knowledge";
import { Settings } from "./Settings";
import { FirstSteps } from "./FirstSteps";

function classLabel(c: MachineClass) {
  return MACHINE_CLASSES.find((m) => m.value === c)?.label ?? c;
}

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [list, setList] = useState<ProjectList>({ projects: [], broken: [] });
  const [selected, setSelected] = useState<string | null>(null);
  const [showKnowledge, setShowKnowledge] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [identity, setIdentity] = useState({ make: "", model: "", variant: "" });
  const [showSettings, setShowSettings] = useState(false);
  const [machineClass, setMachineClass] = useState<MachineClass>("excavator");
  const [fields, setFields] = useState<Record<string, Field[]>>({});

  const refresh = useCallback(async () => {
    try {
      setList(await api.listProjects());
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    api.appInfo().then(setInfo).catch((e) => setError(String(e)));
    api
      .machineFields()
      .then((fs) => setFields(Object.fromEntries(fs.map((f) => [f.family, f.fields]))))
      .catch((e) => setError(String(e)));
    refresh();
    // A connected AI makes projects too: they show up by themselves.
    const t = setInterval(() => {
      api.listProjects().then(setList).catch(() => {});
    }, 4000);
    return () => clearInterval(t);
  }, [refresh]);

  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const p = await api.createProject(
        name,
        machineClass,
        identity.make || undefined,
        identity.model || undefined,
        identity.variant || undefined,
      );
      setName("");
      setIdentity({ make: "", model: "", variant: "" });
      await refresh();
      setSelected(p.path);
    } catch (err) {
      setError(String(err));
    }
  };

  const current: Project | undefined = list.projects.find((p) => p.path === selected);

  return (
    <div className="app">
      <aside className="sidebar">
        <header>
          <h1>
            Vehicle Studio <span className="beta" title="A test version: things can break or change. Your machines are saved as plain folders on this PC.">BETA</span>
          </h1>
          {info && <span className="muted">v{info.version}</span>}
        </header>

        <form className="new-project" onSubmit={create}>
          <input
            placeholder="New machine, e.g. 20 t excavator"
            value={name}
            onChange={(e) => setName(e.target.value)}
            maxLength={120}
          />
          <details className="identity">
            <summary className="muted small">Real machine (optional): make and model to look up exact specs</summary>
            <input placeholder="Make" value={identity.make} onChange={(e) => setIdentity({ ...identity, make: e.target.value })} />
            <input placeholder="Model" value={identity.model} onChange={(e) => setIdentity({ ...identity, model: e.target.value })} />
            <input
              placeholder="Variant / year (optional)"
              value={identity.variant}
              onChange={(e) => setIdentity({ ...identity, variant: e.target.value })}
            />
          </details>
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
              onClick={() => {
                setSelected(p.path);
                setShowKnowledge(false);
                setShowSettings(false);
              }}
            >
              <span>{p.meta.name}</span>
              <span className="muted">
                {p.meta.make || p.meta.model ? `${p.meta.make ?? ""} ${p.meta.model ?? ""}`.trim() : classLabel(p.meta.machine_class)}
              </span>
            </button>
          ))}
          {list.broken.map((b) => (
            <div key={b.path} className="project broken" title={b.error}>
              <span>{b.path.split(/[\\/]/).pop()}</span>
              <span className="muted">can't be read</span>
            </div>
          ))}
        </nav>

        <UpdateCheck />
        <button
          className={showSettings ? "project active" : "project"}
          onClick={() => {
            setShowSettings(true);
            setShowKnowledge(false);
          }}
        >
          <span>Settings</span>
          <span className="muted">AI · help</span>
        </button>
        <button
          className={showKnowledge ? "project active" : "project"}
          onClick={() => {
            setShowKnowledge(true);
            setShowSettings(false);
          }}
        >
          <span>Knowledge base</span>
          <span className="muted">machines · hydraulics · engines</span>
        </button>
        {info && <footer className="muted small">Projects folder: {info.projects_root}</footer>}
      </aside>

      <main className="main">
        {error && (
          <div className="error" onClick={() => setError(null)}>
            {error}
          </div>
        )}
        {showSettings ? (
          <Settings />
        ) : showKnowledge ? (
          <Knowledge />
        ) : current ? (
          <Workspace key={current.path} project={current} fields={fields} />
        ) : (
          <div className="empty">
            {list.projects.length === 0 ? (
              <FirstSteps onSettings={() => setShowSettings(true)} />
            ) : (
              <>
                <h2>Pick or create a machine</h2>
                <p className="muted">Each machine is a project folder with its photos, spec, versions and exports.</p>
                <p className="muted">
                  Your own Claude or ChatGPT does the designing, at no extra cost.{" "}
                  <button className="link" onClick={() => setShowSettings(true)}>Connect it in Settings</button>
                </p>
              </>
            )}
            {info && <p className="muted small">Geometry kernel: {info.kernel}</p>}
          </div>
        )}
      </main>
    </div>
  );
}
