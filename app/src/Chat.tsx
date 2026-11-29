import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type ChatMessage, type Pin } from "./api";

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
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api.loadChat(path).then(setMessages);
    api.apiKeyStatus().then(setHasKey);
  }, [path, version]);
  useEffect(() => {
    if (attach !== null) {
      setAttached((a) => (a.includes(attach) ? a : [...a, attach]));
      setCollapsed(false);
      onAttached();
    }
  }, [attach]);
  useEffect(() => {
    listRef.current?.scrollTo({ top: listRef.current.scrollHeight });
  }, [messages, busy]);
  useEffect(() => {
    const un = listen<string>("chat-progress", (e) => setBusy(STEP_LABEL[e.payload] ?? `Using ${e.payload}…`));
    return () => {
      un.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (request) {
      setCollapsed(false);
      send(request.text);
    }
  }, [request?.key]);

  const waiting = messages.length > 0 && messages[messages.length - 1].role === "user";

  const send = async (override?: string) => {
    const body = (override ?? text).trim();
    if (!body || busy) return;
    setError(null);
    try {
      await api.postChat(path, body, override ? [] : attached);
      setText("");
      setAttached([]);
      setMessages(await api.loadChat(path));
      const key = await api.apiKeyStatus();
      setHasKey(key);
      if (key) {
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
    <div className="chat" onPointerDown={(e) => e.stopPropagation()}>
      <header>
        <strong>Chat</strong>
        <span className="muted small">{hasKey ? "Claude API" : "via Claude over MCP"}</span>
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
            attach it, or write its number like #2.
            <div className="chat-suggest">
              <button onClick={() => send("Design the model from scratch, part by part, from the reference photos and the spec.")}>Build from photos</button>
              <button onClick={() => send("Run the texture step: study the photos and paint and weather the model to match them.")}>
                Texture it
              </button>
              <button onClick={() => send("Match the model to the photos: for each reference photo use compare_photo, match the camera, then fix every difference in shape and detail (pin what you can't fix).")}>Match to photos</button>
            </div>
          </div>
        )}
        {messages.map((m) => (
          <div key={m.id} className={`msg ${m.role}`}>
            <div className="msg-text">{m.text}</div>
            <div className="msg-meta muted">
              {m.pins.map(pinChip)}
              <span>{m.role === "user" ? "You" : m.author.includes("mcp") ? "Claude (MCP)" : "Claude"}</span>
            </div>
          </div>
        ))}
        {busy && <div className="msg assistant busy muted small">{busy}</div>}
        {!busy && waiting && !hasKey && (
          <div className="muted small chat-wait">
            Waiting for Claude. In Claude Desktop or Claude Code (connected over MCP), say: "answer the Vehicle Studio chat".
            Or add an API key in Settings to chat here directly.
          </div>
        )}
        {error && <div className="error-text small">{error}</div>}
      </div>
      <div className="chat-compose">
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
        <textarea
          value={text}
          placeholder={busy ? "Claude is working…" : "Ask for a change…"}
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
        <button className="primary" onClick={() => send()} disabled={!!busy || !text.trim()}>
          Send
        </button>
      </div>
    </div>
  );
}
