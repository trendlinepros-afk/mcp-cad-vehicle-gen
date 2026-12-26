import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type ChatMessage, type Pin, type RunMarker } from "./api";
import { clipboardImages } from "./Photos";
import { agreeToPay } from "./paid";

/** One logged step, readable: "edit_custom_machine (parts boom): Saved..." */
function stepText(s: string): string {
  if (s.startsWith("note: ")) return s.slice(6);
  const m = s.match(/^([a-z_]+)(.*)$/);
  if (!m) return s;
  const label = STEP_LABEL[m[1]] ?? m[1].replace(/_/g, " ");
  return label.replace(/…$/, "") + m[2];
}
function stepClass(s: string): string {
  if (s.startsWith("note: ")) return "note";
  if (/ failed: |Not saved|refused|violation/i.test(s)) return "bad";
  return "";
}

/** Longest side of a screenshot sent to Claude (what the API reads best). */
const MAX_SIDE = 1600;

/** Shrink an image to MAX_SIDE and return it as a data URL (PNG keeps
 * screenshot text sharp; very large ones go JPEG). */
async function shrink(blob: Blob): Promise<string> {
  const bmp = await createImageBitmap(blob);
  const k = Math.min(1, MAX_SIDE / Math.max(bmp.width, bmp.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(bmp.width * k));
  canvas.height = Math.max(1, Math.round(bmp.height * k));
  canvas.getContext("2d")!.drawImage(bmp, 0, 0, canvas.width, canvas.height);
  bmp.close();
  const png = canvas.toDataURL("image/png");
  return png.length > 5_000_000 ? canvas.toDataURL("image/jpeg", 0.9) : png;
}

/** A screenshot in the conversation, loaded from the project. */
function Shot({ path, name, onOpen }: { path: string; name: string; onOpen: (src: string) => void }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    api.chatImage(path, name).then(setSrc).catch(() => setSrc(null));
  }, [path, name]);
  return src ? (
    <img className="chat-shot" src={src} alt="Screenshot" onClick={() => onOpen(src)} />
  ) : (
    <span className="chat-shot missing muted small">screenshot</span>
  );
}

const STEP_LABEL: Record<string, string> = {
  thinking: "Thinking…",
  render_view: "Rendering a view…",
  get_pin: "Looking at the pin…",
  get_photo: "Studying a photo…",
  list_photos: "Checking the photos…",
  set_machine_params: "Changing the model…",
  set_custom_machine: "Designing the model…",
  edit_custom_machine: "Building parts…",
  set_texture: "Texturing…",
  get_texture: "Checking materials…",
  update_pin: "Updating the pin…",
  add_pin: "Dropping a pin…",
  web_search: "Searching the web…",
  web_fetch: "Reading a page…",
  get_machine: "Reading the model…",
  check_rules: "Checking the build rules…",
  compare_photo: "Comparing with a photo…",
  get_spec: "Reading the spec…",
  knowledge_article: "Reading the knowledge base…",
  knowledge_search: "Searching the knowledge base…",
  knowledge_class: "Reading the knowledge base…",
  search_textures: "Searching textures…",
  bake_textures: "Baking textures…",
  export_model: "Exporting…",
  list_pins: "Checking the pins…",
};

/** The chat box over the viewport. Knows the pins: attach them, or write #3.
 * With an API key Claude answers here; without one the message waits for
 * Claude over MCP (get_chat / post_chat). */
export function Chat({
  path,
  pins,
  version,
  attach,
  onAttached,
  onChanged,
  onFocusPin,
  request,
}: {
  path: string;
  pins: Pin[];
  version: number;
  /** A pin to attach to the next message (set by "Ask about this pin"). */
  attach: number | null;
  onAttached: () => void;
  onChanged: () => void;
  onFocusPin: (pin: Pin) => void;
  /** A message to send from elsewhere in the app (buttons), sent when `key` changes. */
  request: { text: string; key: number } | null;
}) {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [text, setText] = useState("");
  const [attached, setAttached] = useState<number[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [hasKey, setHasKey] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  /** Screenshots waiting to be sent (data URLs). */
  const [shots, setShots] = useState<string[]>([]);
  const [viewing, setViewing] = useState<string | null>(null);
  /** What Claude has done so far in the current run (live log). */
  const [steps, setSteps] = useState<string[]>([]);
  const [logOpen, setLogOpen] = useState(true);
  /** A run the app closed in the middle of, offered for resuming. */
  const [interrupted, setInterrupted] = useState<RunMarker | null>(null);
  const listRef = useRef<HTMLDivElement>(null);
  /** The most one message may spend (USD), with an API key. */
  const [limit, setLimit] = useState(3);
  useEffect(() => {
    api.chatLimit(path).then(setLimit).catch(() => {});
  }, [path]);
  const saveLimit = (v: string) => {
    if (Number(v) > 0) api.setChatLimit(path, Number(v)).then(setLimit).catch((e) => setError(String(e)));
  };

  const addShots = async (blobs: Blob[]) => {
    try {
      const urls = await Promise.all(blobs.map(shrink));
      setShots((s) => [...s, ...urls].slice(0, 8));
    } catch (e) {
      setError(`Couldn't read that image: ${e}`);
    }
  };
  /** Ctrl+V with a screenshot on the clipboard. */
  const onPaste = (e: React.ClipboardEvent) => {
    const blobs = Array.from(e.clipboardData.items)
      .filter((i) => i.kind === "file" && i.type.startsWith("image/"))
      .map((i) => i.getAsFile())
      .filter((f): f is File => !!f);
    // Text copied from Excel or Word also carries a picture of it: paste
    // the text then, and only take the image when there's no text.
    if (blobs.length && !e.clipboardData.getData("text/plain").trim()) {
      e.preventDefault();
      addShots(blobs);
    }
  };
  /** The paste button (mouse users). */
  const pasteButton = async () => {
    try {
      const imgs = await clipboardImages();
      if (imgs.length) addShots(imgs.map((i) => i.blob));
      else setError("No image on the clipboard: take a screenshot first (Win+Shift+S).");
    } catch {
      setError("Clipboard access was blocked: click in the message box and press Ctrl+V.");
    }
  };

  useEffect(() => {
    api.loadChat(path).then(setMessages);
    api.apiKeyStatus().then(setHasKey);
    // A run still going (started before this chat was opened)...
    api.chatRunning(path).then((r) => {
      if (r) setBusy((b) => b ?? "Claude is working…");
    });
    // ...or one the app closed in the middle of.
    api.interruptedRuns(path).then((r) => setInterrupted(r.chat)).catch(() => {});
  }, [path, version]);
  useEffect(() => {
    const un = listen<{ path: string; running: boolean }>("chat-status", async (e) => {
      if (e.payload.path !== path) return;
      if (e.payload.running) {
        setBusy((b) => b ?? "Claude is working…");
        setInterrupted(null);
      } else {
        setBusy(null);
        setMessages(await api.loadChat(path));
        onChanged();
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, [path]);
  // While Claude works, follow its steps (saved with the run, so the log
  // survives switching pages and shows after reopening).
  useEffect(() => {
    if (!busy) return;
    let alive = true;
    const poll = () =>
      api
        .runLog(path)
        .then((r) => alive && setSteps(r?.steps ?? []))
        .catch(() => {});
    poll();
    const t = setInterval(poll, 1500);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [busy, path]);
  useEffect(() => {
    if (!busy) setSteps([]);
  }, [busy]);
  const resume = () => {
    if (!interrupted) return;
    const done = interrupted.steps.slice(-15);
    const text =
      `The app closed before you finished: "${interrupted.request}". ` +
      (done.length
        ? `Steps already done (the model was saved after each): ${done.join("; ")}. `
        : "") +
      "Check where the model stands (get_machine, render_view) and carry on from where you stopped.";
    setInterrupted(null);
    send(text);
  };
  useEffect(() => {
    if (attach !== null) {
      setAttached((a) => (a.includes(attach) ? a : [...a, attach]));
      setCollapsed(false);
      onAttached();
    }
  }, [attach]);
  useEffect(() => {
    listRef.current?.scrollTo({ top: listRef.current.scrollHeight });
  }, [messages, busy, steps.length]);
  useEffect(() => {
    // Only this project's run (another project may be building too).
    const un = listen<{ path: string; step: string }>("chat-progress", (e) => {
      if (e.payload.path !== path) return;
      setBusy(STEP_LABEL[e.payload.step] ?? `Using ${e.payload.step}…`);
    });
    return () => {
      un.then((f) => f());
    };
  }, [path]);

  useEffect(() => {
    if (request) {
      setCollapsed(false);
      send(request.text);
    }
  }, [request?.key]);

  const waiting = messages.length > 0 && messages[messages.length - 1].role === "user";

  const send = async (override?: string) => {
    const body = (override ?? text).trim();
    const images = override ? [] : shots;
    if ((!body && images.length === 0) || busy) return;
    setError(null);
    const paid = await api.apiKeyStatus().catch(() => false);
    if (paid && !agreeToPay("chat", limit)) return;
    try {
      const names = await Promise.all(images.map((d) => api.saveChatImage(path, d)));
      await api.postChat(path, body, override ? [] : attached, names);
      setText("");
      setAttached([]);
      if (!override) setShots([]);
      setMessages(await api.loadChat(path));
      setHasKey(paid);
      if (paid) {
        setBusy("Thinking…");
        await api.runChat(path);
        setMessages(await api.loadChat(path));
        onChanged();
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const pinChip = (n: number) => {
    const pin = pins.find((p) => p.number === n);
    return (
      <button key={n} className={`pin-chip ${pin?.status ?? ""}`} onClick={() => pin && onFocusPin(pin)} title={pin?.note}>
        #{n}
      </button>
    );
  };

  if (collapsed) {
    return (
      <button className="chat-open" onClick={() => setCollapsed(false)}>
        Chat{waiting ? " ·" : ""}
      </button>
    );
  }

  const open = pins.filter((p) => p.status === "open" || p.status === "planned");

  return (
    <div
      className="chat"
      onPointerDown={(e) => e.stopPropagation()}
      onPaste={onPaste}
      onDragOver={(e) => {
        if (Array.from(e.dataTransfer.items).some((i) => i.type.startsWith("image/"))) e.preventDefault();
      }}
      onDrop={(e) => {
        const files = Array.from(e.dataTransfer.files).filter((f) => f.type.startsWith("image/"));
        if (files.length) {
          e.preventDefault();
          addShots(files);
        }
      }}
    >
      <header>
        <strong>Chat</strong>
        <span className="muted small">{hasKey ? "your API key" : "your connected AI"}</span>
        <button className="link" onClick={async () => {
          await api.clearChat(path);
          setMessages([]);
        }} title="Clear the conversation">Clear</button>
        <button className="link" onClick={() => setCollapsed(true)} title="Hide">–</button>
      </header>
      <div className="chat-list" ref={listRef}>
        {messages.length === 0 && (
          <div className="muted small chat-empty">
            Ask for changes in plain words: "the boom is too thin, match photo 3", "fix #2". Drop a pin on the model and
            attach it, or write its number like #2. Paste a screenshot (Ctrl+V) to show Claude what you mean.
          </div>
        )}
        {messages.map((m) => (
          <div key={m.id} className={`msg ${m.role}`}>
            {m.text && <div className="msg-text">{m.text}</div>}
            {m.images && m.images.length > 0 && (
              <div className="chat-shots">
                {m.images.map((n) => (
                  <Shot key={n} path={path} name={n} onOpen={setViewing} />
                ))}
              </div>
            )}
            <div className="msg-meta muted">
              {m.pins.map(pinChip)}
              <span>{m.role === "user" ? "You" : m.author.includes("mcp") ? "Claude (MCP)" : "Claude"}</span>
            </div>
          </div>
        ))}
        {busy && (
          <div className="msg assistant busy small">
            <div className="activity-head">
              <span className="spinner" /> <span className="muted">{busy}</span>
              {steps.length > 0 && (
                <button className="link" onClick={() => setLogOpen(!logOpen)}>
                  {logOpen ? "Hide steps" : `Show steps (${steps.length})`}
                </button>
              )}
            </div>
            {logOpen && steps.length > 0 && (
              <ol className="activity">
                {steps.slice(-40).map((s, i) => (
                  <li key={i} className={stepClass(s)}>
                    {stepText(s)}
                  </li>
                ))}
              </ol>
            )}
          </div>
        )}
        {!busy && waiting && !hasKey && (
          <div className="muted small chat-wait">
            Saved. Your message waits here for your own AI: in Claude or ChatGPT (connected in Settings), say "answer the
            Vehicle Studio chat". Its answer appears here.
          </div>
        )}
        {interrupted && !busy && (
          <div className="chat-resume small">
            <strong>Claude's last run stopped when the app closed.</strong> Everything it saved is kept
            {interrupted.steps.length > 0 ? ` (${interrupted.steps.length} steps done)` : ""}.
            <div className="row">
              <button className="primary" onClick={resume} disabled={!hasKey}>
                Resume
              </button>
              <button
                onClick={() => {
                  api.dismissRun(path, "chat");
                  setInterrupted(null);
                }}
              >
                Dismiss
              </button>
            </div>
          </div>
        )}
        {error && <div className="error-text small">{error}</div>}
      </div>
      <div className="chat-compose">
        {/* Quick requests, always at hand (not only in an empty chat). */}
        {!busy && (
          <div className="chat-suggest">
            <button onClick={() => send("Design the model from scratch, part by part, from the reference photos and the spec.")}>Build from photos</button>
            <button onClick={() => send("Match the model to the photos: for each reference photo use compare_photo, match the camera, then fix every difference in shape and detail (pin what you can't fix).")}>
              Match to photos
            </button>
            <button onClick={() => send("Run the texture step: study the photos and paint and weather the model to match them.")}>Texture it</button>
          </div>
        )}
        {(attached.length > 0 || open.length > 0) && (
          <div className="chat-pins">
            {attached.map((n) => (
              <button key={n} className="pin-chip attached" onClick={() => setAttached(attached.filter((x) => x !== n))} title="Remove">
                #{n} ×
              </button>
            ))}
            {open
              .filter((p) => !attached.includes(p.number))
              .slice(0, 8)
              .map((p) => (
                <button key={p.id} className="pin-chip ghost" onClick={() => setAttached([...attached, p.number])} title={p.note}>
                  + #{p.number}
                </button>
              ))}
          </div>
        )}
        {shots.length > 0 && (
          <div className="chat-pending">
            {shots.map((s, i) => (
              <span key={i} className="chat-pending-shot">
                <img src={s} alt="Screenshot to send" onClick={() => setViewing(s)} />
                <button className="link" title="Remove" onClick={() => setShots(shots.filter((_, j) => j !== i))}>
                  ×
                </button>
              </span>
            ))}
          </div>
        )}
        {hasKey && (
          <label className="chat-cost muted small" title="Counted from Anthropic's list prices; the last step can go a little over.">
            Spends your own money (Claude API key). Stops at about ${" "}
            <input
              key={limit}
              type="number"
              min="0.1"
              step="0.5"
              defaultValue={limit}
              onBlur={(e) => saveLimit(e.target.value)}
              onKeyDown={(e) => e.stopPropagation()}
            />{" "}
            per message.
          </label>
        )}
        <textarea
          value={text}
          placeholder={busy ? "Claude is working…" : "Ask for a change… (Ctrl+V pastes a screenshot)"}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              send();
            }
            e.stopPropagation();
          }}
          rows={2}
        />
        <div className="chat-actions">
          <button onClick={pasteButton} title="Paste a screenshot from the clipboard" disabled={!!busy}>
            📎
          </button>
          <button className="primary" onClick={() => send()} disabled={!!busy || (!text.trim() && shots.length === 0)}>
            Send
          </button>
        </div>
      </div>
      {viewing && (
        <div className="chat-viewer" onClick={() => setViewing(null)} title="Click to close">
          <img src={viewing} alt="Screenshot" />
        </div>
      )}
    </div>
  );
}
