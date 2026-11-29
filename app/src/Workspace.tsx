import { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type BakeIndex, type ResearchJob, type UsageSummary, type Violation, type Field, type MachineDoc, type Pin, type PickHit, type PinView, type Project } from "./api";
import { Chat } from "./Chat";
import { Photos, addImages, clipboardImages } from "./Photos";
import { Pins } from "./Pins";
import { Properties } from "./Properties";
import { Research } from "./Research";
import { Texture } from "./Texture";
import { Viewport } from "./viewport/Viewport";

type Tab = "photos" | "model" | "texture" | "pins";

/** One open machine: reference photos → model → texture, with the 3D view,
 * the chat box and pins. */
export function Workspace({ project, fields }: { project: Project; fields: Record<string, Field[]> }) {
  const [machine, setMachine] = useState<MachineDoc | null | undefined>(undefined);
  const [sceneJson, setSceneJson] = useState<string | null>(null);
  const [kernel, setKernel] = useState<{ name: string; problem: string | null }>({ name: "", problem: null });
  const [problem, setProblem] = useState<string | null>(null);
  const [saveState, setSaveState] = useState<"saved" | "saving" | "unsaved" | "error">("saved");
  const buildSeq = useRef(0);
  const loaded = useRef(false);
  const lastStamp = useRef(0);
  /** Bumped when project files change (here or over MCP): panels reload. */
  const [version, setVersion] = useState(0);
  const [texVersion, setTexVersion] = useState(0);
  const [pins, setPins] = useState<Pin[]>([]);
  const [photoCount, setPhotoCount] = useState(0);
  const [textured, setTextured] = useState(false);
  const [focus, setFocus] = useState<{ pin: Pin; key: number } | null>(null);
  const [tab, setTab] = useState<Tab>("photos");
  const [attach, setAttach] = useState<number | null>(null);
  const [request, setRequest] = useState<{ text: string; key: number } | null>(null);
  const [hasKey, setHasKey] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [bake, setBake] = useState<BakeIndex | null>(null);
  const [bakeStale, setBakeStale] = useState(false);
  const [violations, setViolations] = useState<Violation[]>([]);
  const [usage, setUsage] = useState<UsageSummary | null>(null);
  const [showRules, setShowRules] = useState(false);
  const textures = useMemo(
    () =>
      bake
        ? { index: bake, load: (key: string, kind: "albedo" | "normal" | "orm") => api.readTextureMap(project.path, key, kind) }
        : null,
    [bake?.scene_hash, project.path],
  );

  const ask = (text: string) => setRequest({ text, key: Date.now() });
  // Spec research runs in the background: track it here so it survives
  // switching pages, and pick up its photos and spec when it ends.
  const [research, setResearch] = useState<ResearchJob | null>(null);
  useEffect(() => {
    api.researchStatus(project.path).then(setResearch).catch(() => {});
    const un = listen<ResearchJob>("research-status", (e) => {
      if (e.payload.path !== project.path) return;
      setResearch(e.payload);
      if (!e.payload.running) {
        changed();
        api.listPhotos(project.path).then((p) => setPhotoCount(p.length));
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, [project.path]);
  const changed = async () => {
    lastStamp.current = await api.projectStamp(project.path);
    setVersion((v) => v + 1);
    loaded.current = false;
    setMachine(await api.loadMachine(project.path));
  };

  useEffect(() => {
    api.listPins(project.path).then(setPins);
    api.listPhotos(project.path).then((p) => setPhotoCount(p.length));
    api.loadTexture(project.path).then((t) => setTextured(!!t));
    api.apiKeyStatus().then(setHasKey);
    api.projectUsage(project.path).then(setUsage).catch(() => {});
  }, [project.path, version, texVersion]);

  const dropPin = async (hit: PickHit, note: string, view: PinView) => {
    try {
      const pin = await api.addPin(project.path, { part: hit.part, local: hit.local, world: hit.point, normal: hit.normal, note, author: "user", view });
      lastStamp.current = await api.projectStamp(project.path);
      setPins(await api.listPins(project.path));
      setAttach(pin.number);
    } catch (e) {
      setProblem(String(e));
    }
  };
  const focusPin = (pin: Pin) => setFocus({ pin, key: Date.now() });

  useEffect(() => {
    api
      .loadMachine(project.path)
      .then((m) => {
        setMachine(m);
        if (m) setTab("model");
      })
      .catch((e) => setProblem(String(e)));
  }, [project.path]);

  // Paste images anywhere (outside text fields) to add reference photos.
  useEffect(() => {
    const onPaste = async (e: ClipboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "TEXTAREA" || target.tagName === "INPUT")) return;
      // Screenshots pasted into the chat belong to the chat, not the photos.
      if (e.defaultPrevented || target?.closest(".chat")) return;
      const files = [...(e.clipboardData?.files ?? [])].filter((f) => f.type.startsWith("image/"));
      if (files.length === 0) return;
      e.preventDefault();
      const r = await addImages(project.path, files.map((f) => ({ name: f.name || "pasted.png", blob: f })));
      setNotice(`Added ${r.added} photo${r.added === 1 ? "" : "s"}${r.errors.length ? ` (${r.errors.join("; ")})` : ""}.`);
      setTab("photos");
      changed();
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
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
        setVersion((v) => v + 1);
      }
    }, 2000);
    return () => clearInterval(timer);
  }, [project.path, saveState]);

  // Rebuild on every change; ignore results that arrive out of order.
  useEffect(() => {
    if (!machine) {
      setSceneJson(null);
      return;
    }
    const seq = ++buildSeq.current;
    api
      .buildScene(machine, project.path)
      .then((r) => {
        if (seq !== buildSeq.current) return;
        setSceneJson(r.scene);
        setBake(r.textures);
        setBakeStale(r.bake_stale);
        setViolations(r.violations ?? []);
        setKernel({ name: r.kernel, problem: r.worker_problem });
        setProblem(null);
      })
      .catch((e) => seq === buildSeq.current && setProblem(String(e)));
  }, [machine, texVersion]);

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

  const openPins = pins.filter((p) => p.status === "open" || p.status === "planned").length;
  const stages: { tab: Tab; label: string; done: boolean; detail: string }[] = [
    { tab: "photos", label: "1 Reference", done: photoCount > 0, detail: `${photoCount} photo${photoCount === 1 ? "" : "s"}` },
    { tab: "model", label: "2 Model", done: !!machine, detail: machine ? "built" : "not built" },
    { tab: "texture", label: "3 Texture", done: !!bake, detail: bake ? "baked" : bakeStale ? "rebake" : textured ? "bake" : machine ? "to do" : "after model" },
  ];

  const pastePhotos = async () => {
    try {
      const r = await addImages(project.path, await clipboardImages());
      setNotice(r.added ? `Added ${r.added} photo${r.added === 1 ? "" : "s"}.` : "No image on the clipboard.");
      changed();
    } catch {
      setNotice("Clipboard access was blocked: press Ctrl+V instead.");
    }
  };

  return (
    <div className="workspace">
      <header className="ws-header">
        <div className="ws-title">
          <h2>{project.meta.name}</h2>
          <p className="muted small" title={project.path}>{project.path}</p>
        </div>
        <nav className="stages">
          {stages.map((s) => (
            <button key={s.tab} className={`stage ${s.done ? "done" : ""} ${tab === s.tab ? "active" : ""}`} onClick={() => setTab(s.tab)}>
              <span>{s.label}</span>
              <span className="muted small">{s.detail}</span>
            </button>
          ))}
        </nav>
        {machine && sceneJson && (
          <button
            className={`rules-badge ${violations.length ? "bad" : "ok"}`}
            onClick={() => setShowRules((v) => !v)}
            title="Hard build rules: no clipping, every part attached like the real machine"
          >
            {violations.length ? `${violations.length} rule violation${violations.length === 1 ? "" : "s"}` : "Rules pass"}
          </button>
        )}
        <span className="kernel muted small" title={kernel.problem ?? ""}>
          {kernel.name && (kernel.name === "preview" ? "Preview geometry" : `CAD: ${kernel.name}`)}
          {kernel.problem && " ⚠"}
        </span>
        {research?.running && (
          <button className="researching" onClick={() => setTab("model")} title="Spec research is running in the background">
            Researching…
          </button>
        )}
        <span
          className="credits"
          title={
            usage
              ? "Claude API usage for this machine (list prices)\n" +
                Object.entries(usage.by_source)
                  .map(([k, v]) => k + ": $" + v.toFixed(2))
                  .join("\n") +
                "\n" + usage.requests + " requests, " + Math.round(usage.input_tokens / 1000) + "k tokens in, " +
                Math.round(usage.output_tokens / 1000) + "k out, " + usage.web_searches + " web searches" +
                "\nWork done by Claude over MCP (Claude Desktop / Claude Code) is on your Claude plan and isn't counted here."
              : "Claude API usage for this machine"
          }
        >
          <span className="muted small">Credits</span> ${(usage?.total_usd ?? 0).toFixed(2)}
        </span>
        <span className={`save ${saveState}`}>
          {{ saved: "Saved", saving: "Saving…", unsaved: "Editing…", error: "Not saved" }[saveState]}
        </span>
      </header>
      <div className="ws-body">
        <div className="ws-center">
          <Viewport sceneJson={sceneJson} pins={pins} focus={focus} onDropPin={dropPin} onSelectPin={focusPin} textures={textures}>
            {machine === null && (
              <div className="vp-empty">
                <h3>No model yet</h3>
                <p className="muted small">
                  Claude designs every model from scratch, part by part, from your reference photos (and the real machine's
                  specs, if you give the make and model). Nothing is imported or started from a stock machine.
                </p>
                <ol>
                  <li>
                    <strong>Add reference photos</strong> · {photoCount} so far
                    <div className="row">
                      <button className="primary" onClick={pastePhotos}>Paste</button>
                      <button onClick={() => setTab("photos")}>Browse…</button>
                    </div>
                  </li>
                  <li>
                    <strong>Real machine?</strong> Enter make and model to look up exact specs and more photos.
                    <div className="row">
                      <button onClick={() => setTab("model")}>Make and model…</button>
                    </div>
                  </li>
                  <li>
                    <strong>Build it</strong>
                    <div className="row">
                      <button className="primary" disabled={photoCount === 0} onClick={() => ask("Design the model from scratch, part by part, from the reference photos and the spec.")}>
                        Build from photos with Claude
                      </button>
                    </div>
                    {!hasKey && (
                      <p className="muted small">
                        No API key: the request waits in the chat for Claude over MCP (Claude Desktop or Claude Code), or add a
                        key in Settings.
                      </p>
                    )}
                  </li>
                </ol>
              </div>
            )}
            <Chat
              path={project.path}
              pins={pins}
              version={version}
              attach={attach}
              onAttached={() => setAttach(null)}
              onChanged={changed}
              onFocusPin={focusPin}
              request={request}
            />
          </Viewport>
          {problem && <div className="error" onClick={() => setProblem(null)}>{problem}</div>}
          {showRules && violations.length > 0 && (
            <div className="rules-panel">
              <div className="row">
                <strong>Build rules broken</strong>
                <span className="muted small">No part may pass through another; every piece must attach like the real machine. Baking and export stay locked until these are fixed.</span>
              </div>
              <ul>
                {violations.slice(0, 12).map((v, i) => (
                  <li key={i} className="small">
                    <span className={`tag ${v.rule}`}>{v.rule === "no_clipping" ? "clipping" : "floating"}</span> {v.message}
                  </li>
                ))}
                {violations.length > 12 && <li className="muted small">…and {violations.length - 12} more</li>}
              </ul>
              <button
                className="primary"
                onClick={() =>
                  ask(
                    "The model breaks the hard build rules. Run check_rules, then fix every violation the way the real machine is built (move or resize parts so nothing passes through anything else; attach every piece with its real bracket, bolt, weld or hinge pin; declare only real-life overlaps as contacts). Save, and check again until all rules pass.",
                  )
                }
              >
                Have Claude fix these
              </button>
            </div>
          )}
          {notice && <div className="notice" onClick={() => setNotice(null)}>{notice}</div>}
        </div>
        <aside className="ws-side">
          <div className="tabs">
            {(
              [
                ["photos", `Photos${photoCount ? ` ${photoCount}` : ""}`],
                ["model", "Model"],
                ["texture", "Texture"],
                ["pins", `Pins${openPins ? ` ${openPins}` : ""}`],
              ] as [Tab, string][]
            ).map(([t, label]) => (
              <button key={t} className={tab === t ? "active" : ""} onClick={() => setTab(t)}>
                {label}
              </button>
            ))}
          </div>
          <div className="tab-body">
            {tab === "photos" && <Photos path={project.path} version={version} onChanged={changed} />}
            {tab === "pins" && (
              <Pins
                pins={pins}
                onFocus={focusPin}
                onUpdate={async (p, change) => {
                  await api.updatePin(project.path, p.id, change);
                  lastStamp.current = await api.projectStamp(project.path);
                  setPins(await api.listPins(project.path));
                }}
                onDelete={async (p) => {
                  await api.deletePin(project.path, p.id);
                  lastStamp.current = await api.projectStamp(project.path);
                  setPins(await api.listPins(project.path));
                }}
              />
            )}
            {tab === "texture" && (
              <Texture
                path={project.path}
                sceneJson={sceneJson}
                version={version}
                onChanged={async () => {
                  lastStamp.current = await api.projectStamp(project.path);
                  setTexVersion((v) => v + 1);
                }}
                onAsk={ask}
                bake={bake}
                bakeStale={bakeStale}
                blocked={violations.length > 0}
                onBaked={async () => {
                  lastStamp.current = await api.projectStamp(project.path);
                  setTexVersion((v) => v + 1);
                }}
              />
            )}
            {tab === "model" && (
              <>
                <Research project={project} specVersion={version} job={research} onStarted={setResearch} />
                {machine?.family === "excavator" && (
                  <Properties
                    fields={fields[machine.family] ?? []}
                    params={machine.params}
                    onChange={(params) => setMachine({ ...machine, params })}
                  />
                )}
                {machine?.family === "custom" && (
                  <>
                    <h4>Parts · {machine.params.parts.length}</h4>
                    <ul className="parts">
                      {machine.params.parts.map((p) => (
                        <li key={p.name}>
                          <span>{p.name}</span> <span className="muted small">{p.shape ? p.shape.type : `${p.shapes?.length ?? 0} shapes`} · {p.material}</span>
                        </li>
                      ))}
                    </ul>
                  </>
                )}
                {machine && (
                  <button
                    className="link danger"
                    onClick={async () => {
                      if (!confirm("Remove the model and its texture? Photos, spec, pins and chat are kept.")) return;
                      await api.clearMachine(project.path);
                      changed();
                    }}
                  >
                    Remove model and start again
                  </button>
                )}
              </>
            )}
          </div>
        </aside>
      </div>
    </div>
  );
}
