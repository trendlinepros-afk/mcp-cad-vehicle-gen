import { useEffect, useState } from "react";
import { api, type McpInfo } from "./api";

/** Two ways to work with Claude: the API (key stored in the Windows
 * credential store) or an MCP connection from Claude Desktop / Claude Code. */
export function Settings() {
  const [hasKey, setHasKey] = useState(false);
  const [key, setKey] = useState("");
  const [mcp, setMcp] = useState<McpInfo | null>(null);
  const [msg, setMsg] = useState<string | null>(null);

  useEffect(() => {
    api.apiKeyStatus().then(setHasKey);
    api.mcpInfo().then(setMcp);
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
  const copy = (t: string) => navigator.clipboard.writeText(t).then(() => setMsg("Copied."));

  return (
    <div className="settings">
      <h2>Settings</h2>
      <p className="muted">
        Vehicle Studio works with Claude in either of two ways, and you can use both. Without either, you can still edit
        every machine by hand.
      </p>

      <section className="panel">
        <h3>Claude over MCP (Claude Desktop or Claude Code)</h3>
        <p className="muted small">
          No API key needed. Claude drives the app: it creates projects, looks up specs with its own web search, builds and
          renders machines, and the app shows its changes live.
        </p>
        {mcp && (
          <>
            {!mcp.command && <p className="small error-text">The MCP server isn't installed beside this build yet.</p>}
            <h4>Claude Desktop: add to claude_desktop_config.json</h4>
            <pre className="code">{mcp.claude_desktop_config}</pre>
            <button onClick={() => copy(mcp.claude_desktop_config)}>Copy</button>
            <h4>Claude Code</h4>
            <pre className="code">{mcp.claude_code_command}</pre>
            <button onClick={() => copy(mcp.claude_code_command)}>Copy</button>
          </>
        )}
      </section>

      <section className="panel">
        <h3>Claude API</h3>
        <p className="muted small">
          Lets the app research specs itself (the Research button on each machine) and, soon, power the built-in chat.
          The key is kept in the Windows credential store, never in files.
        </p>
        <p className="small">{hasKey ? "A key is saved." : "No key saved."}</p>
        <div className="row">
          <input type="password" placeholder="sk-ant-…" value={key} onChange={(e) => setKey(e.target.value)} />
          <button onClick={() => save(key)} disabled={!key.trim()}>
            Save key
          </button>
          {hasKey && <button onClick={() => save("")}>Remove</button>}
        </div>
      </section>
      {msg && <p className="small muted">{msg}</p>}
    </div>
  );
}
