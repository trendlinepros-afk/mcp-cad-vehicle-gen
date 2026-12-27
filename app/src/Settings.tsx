import { useEffect, useState } from "react";
import { api, type Check, type McpInfo } from "./api";
import { Copyable, Markdown } from "./Markdown";
import { FirstSteps } from "./FirstSteps";
import { ReportProblem } from "./Report";
import { graphics, type Graphics } from "./gpu";
import claudeGuide from "./guides/claude-desktop.md?raw";
import chatgptGuide from "./guides/chatgpt.md?raw";

const MARK: Record<Check["state"], string> = { ok: "✓", info: "–", warn: "!", bad: "✕" };

/** Fill the guides' blanks with this PC's own paths. */
function fill(guide: string, mcp: McpInfo) {
  return guide
    .replace("{{CONNECTOR}}", () => mcp.command ?? "(the connector is missing: install Vehicle Studio again)")
    .replace("{{CLAUDE_CONFIG}}", () => mcp.claude_desktop_config)
    .replace("{{CHATGPT_CONFIG}}", () => mcp.chatgpt_config.trim());
}

const LICENCES = [
  ["own", "Vehicle Studio"],
  ["third-party", "All software used"],
  ["lgpl", "Open CASCADE: LGPL 2.1"],
  ["occt-exception", "Open CASCADE: exception"],
] as const;

/** Connecting an AI (free, with the user's own Claude or ChatGPT), the
 * optional API key, and what a beta user needs: requirements, problem
 * reports, licences. */
export function Settings() {
  const [hasKey, setHasKey] = useState(false);
  const [key, setKey] = useState("");
  const [mcp, setMcp] = useState<McpInfo | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [guide, setGuide] = useState<"claude" | "chatgpt" | null>(null);
  const [checks, setChecks] = useState<Check[] | null>(null);
  const [testing, setTesting] = useState(false);
  const [added, setAdded] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [connectError, setConnectError] = useState<string | null>(null);
  const [licence, setLicence] = useState<{ which: string; text: string } | null>(null);

  const [g, setGraphics] = useState<Graphics | null>(null);

  useEffect(() => {
    graphics().then(setGraphics);
    api.apiKeyStatus().then(setHasKey).catch(() => {});
    api.mcpInfo().then(setMcp).catch(() => {});
  }, []);

  const save = async (value: string) => {
    try {
      await api.setApiKey(value);
      setHasKey(!!value.trim());
      setKey("");
      setMsg(value.trim() ? "Key saved to the Windows credential store." : "Key removed.");
    } catch (e) {
      setMsg(String(e));
    }
  };
  const test = async () => {
    setTesting(true);
    setConnectError(null);
    try {
      setChecks(await api.testConnection());
    } catch (e) {
      setConnectError(String(e));
    } finally {
      setTesting(false);
    }
  };
  const add = async () => {
    setAdding(true);
    setConnectError(null);
    try {
      setAdded(await api.addToClaude());
    } catch (e) {
      setConnectError(String(e));
    } finally {
      setAdding(false);
    }
  };
  const showLicence = async (which: (typeof LICENCES)[number][0]) => {
    if (licence?.which === which) return setLicence(null);
    setLicence({ which, text: await api.licenceText(which) });
  };

  if (guide && mcp) {
    return (
      <div className="settings guide">
        <button onClick={() => setGuide(null)}>← Back to Settings</button>
        <Markdown text={fill(guide === "claude" ? claudeGuide : chatgptGuide, mcp)} />
        <button onClick={() => setGuide(null)}>← Back to Settings</button>
      </div>
    );
  }
  const badChecks = checks?.filter((c) => c.state === "bad").length ?? 0;

  return (
    <div className="settings">
      <h2>Settings</h2>

      <section className="panel">
        <h3>Connect your AI (no key, no extra cost)</h3>
        <p className="muted small">
          Your own Claude or ChatGPT designs the machines; Vehicle Studio builds and checks them and shows every change as it
          happens. It uses the account you already have.
        </p>
        {mcp && !mcp.command && (
          <p className="small error-text">
            The connector is missing from this install, so no AI can connect. Install Vehicle Studio again.
          </p>
        )}
        <div className="row wrap">
          <button className="primary" onClick={add} disabled={adding || !mcp?.command}>
            {adding ? "Preparing…" : "Add to Claude Desktop"}
          </button>
          <button onClick={() => setGuide("claude")} disabled={!mcp}>
            Guide: Claude
          </button>
          <button onClick={() => setGuide("chatgpt")} disabled={!mcp}>
            Guide: ChatGPT
          </button>
          <button onClick={test} disabled={testing}>
            {testing ? "Testing…" : "Test connection"}
          </button>
        </div>
        {added && (
          <p className="small">
            Claude should now open and ask to install Vehicle Studio: click <strong>Install</strong>. If it doesn't, the Claude
            guide shows how to drag this file into Claude: <span className="path">{added}</span>
          </p>
        )}
        {connectError && <p className="error-text small">{connectError}</p>}
        {checks && (
          <>
            <p className="small">
              {badChecks === 0 ? "Vehicle Studio's side works." : `${badChecks === 1 ? "One thing needs" : `${badChecks} things need`} fixing.`}
            </p>
            <ul className="checks">
              {checks.map((c) => (
                <li key={c.title} className={c.state}>
                  <span className="mark">{MARK[c.state]}</span>
                  <div className="small">
                    <strong>{c.title}</strong>
                    <div>{c.message}</div>
                    {c.fix && (
                      <div className="muted">
                        {c.state === "info" ? "" : "What to do: "}
                        {c.fix}
                      </div>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          </>
        )}
        {mcp && (
          <details>
            <summary className="small muted">Claude Code, and settings to copy by hand</summary>
            <h4>Claude Code</h4>
            <Copyable text={mcp.claude_code_command} />
            <h4>Claude Desktop: claude_desktop_config.json</h4>
            <Copyable text={mcp.claude_desktop_config} />
            <h4>ChatGPT app and Codex: config.toml</h4>
            <Copyable text={mcp.chatgpt_config} />
          </details>
        )}
      </section>

      <section className="panel">
        <h3>Claude API key (optional, costs money)</h3>
        <p className="muted small">
          You don't need this. With your own key from Anthropic, Claude also answers in the chat box on each machine, and the
          Research button looks up a real machine's specs and photos. Anthropic charges your card for every use, on top of any
          Claude plan. Each chat message and each research run stops at a limit you set (about $3.00 to begin with).
        </p>
        <p className="muted small">The key is kept in the Windows credential store, never in files, and is sent only to Anthropic.</p>
        <p className="small">{hasKey ? "A key is saved." : "No key saved: nothing here can cost you money."}</p>
        <div className="row">
          <input type="password" placeholder="sk-ant-…" value={key} onChange={(e) => setKey(e.target.value)} />
          <button onClick={() => save(key)} disabled={!key.trim()}>
            Save key
          </button>
          {hasKey && <button onClick={() => save("")}>Remove</button>}
        </div>
        {msg && <p className="small muted">{msg}</p>}
      </section>

      <section className="panel">
        <details>
          <summary>First steps</summary>
          <FirstSteps />
        </details>
      </section>

      <section className="panel">
        <h3>Report a problem</h3>
        <ReportProblem />
      </section>

      <section className="panel">
        <h3>About this beta</h3>
        <p className="muted small">
          Vehicle Studio is a beta: things can break or change. Your machines are plain folders on this PC, and the app never
          deletes one by itself. Keep a copy of any you care about.
        </p>
        <p className="muted small">
          Uninstalling (Windows Settings, Apps) leaves your machines in Documents. Tick "Delete the application data" there to
          remove the app's settings and a saved API key too. An extension added to Claude is removed in Claude: Settings,
          Extensions.
        </p>
        <p className="muted small">
          It sends no usage data. It goes online only to ask GitHub for a newer version, and for things you ask for: pictures from
          the web, library textures, and the Claude API if you added a key.
        </p>
        <p className="muted small">
          <strong>Your PC:</strong> 64-bit Windows 10 or 11, about 8 GB of memory, and a graphics card with DirectX 12 and an
          up-to-date driver for the 3D view. These are estimates: it hasn't been tried on many PCs yet.
        </p>
        {g && (
          <p className="small">
            Graphics here: {g.name}.{" "}
            {!g.works
              ? "The 3D view can't work on this PC as it is; everything else can."
              : g.software
                ? "No graphics card is in use, so the 3D view will be slow."
                : "The 3D view is supported."}
          </p>
        )}
        <h4>Licences</h4>
        <p className="muted small">
          Vehicle Studio is free for non-commercial use. You may not sell machines made with it or use it in paid work.
        </p>
        <p className="muted small">
          Every machine you export carries a small hidden mark that shows it was made here. It holds nothing about you, your PC
          or your project.
        </p>
        <div className="row wrap">
          {LICENCES.map(([which, label]) => (
            <button key={which} className={licence?.which === which ? "active" : ""} onClick={() => showLicence(which)}>
              {label}
            </button>
          ))}
        </div>
        {licence &&
          (licence.which === "third-party" ? (
            <div className="licence">
              <Markdown text={licence.text.replace(/\[([^\]]+)\]\([^)]*\)/g, "$1").replace(/`/g, "")} />
            </div>
          ) : (
            <pre className="code licence">{licence.text}</pre>
          ))}
      </section>
    </div>
  );
}
