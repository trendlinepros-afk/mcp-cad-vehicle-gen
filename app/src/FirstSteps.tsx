import { useState } from "react";
import { api, type Check } from "./api";
import { Copyable } from "./Markdown";

const ASKS = [
  "Use Vehicle Studio to build a 3.5 tonne mini excavator with a canopy. Read the class guide first, build it in stages, look at the pictures after each one and fix what differs from the real machine.",
  "Use Vehicle Studio to build a small trommel gold wash plant with a hopper, sluice and pump, then paint it and show me the pictures.",
];

/** What a new player needs, in order: connect an AI, see that it works, ask
 * for a machine. Shown until the first machine exists, and in Settings. */
export function FirstSteps({ onSettings }: { onSettings?: () => void }) {
  const [added, setAdded] = useState(false);
  const [checks, setChecks] = useState<Check[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const run = async (job: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await job();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  const bad = checks?.filter((c) => c.state === "bad") ?? [];

  return (
    <div className="first-steps">
      <h2>Your first machine in three steps</h2>
      <p className="muted small">
        You describe a machine; your own Claude or ChatGPT designs it; Vehicle Studio builds it, checks that nothing clips or
        floats, and shows it here. No key and no extra cost.
      </p>
      <ol>
        <li>
          <strong>Connect your AI.</strong> With the Claude app on this PC, click the button and then Install in Claude.
          {onSettings && (
            <>
              {" "}
              For ChatGPT, or if that doesn't work,{" "}
              <button className="link" onClick={onSettings}>
                open the guides in Settings
              </button>
              .
            </>
          )}
          <div className="row wrap">
            <button className="primary" disabled={busy} onClick={() => run(async () => { await api.addToClaude(); setAdded(true); })}>
              Add to Claude Desktop
            </button>
          </div>
          {added && <p className="small">Claude should now ask to install Vehicle Studio. Then close Claude fully and open it again.</p>}
        </li>
        <li>
          <strong>See that it works.</strong>
          <div className="row wrap">
            <button disabled={busy} onClick={() => run(async () => setChecks(await api.testConnection()))}>
              Test connection
            </button>
          </div>
          {checks && bad.length === 0 && <p className="small">✓ Vehicle Studio's side works.</p>}
          {bad.map((c) => (
            <p key={c.title} className="small error-text">
              {c.title}: {c.message} {c.fix}
            </p>
          ))}
        </li>
        <li>
          <strong>Ask your AI for a machine.</strong> Copy one of these into Claude or ChatGPT, or use your own words. The machine
          appears in the list on the left and changes as it is built.
          {ASKS.map((a) => (
            <Copyable key={a} text={a} />
          ))}
        </li>
      </ol>
      {error && <p className="error-text small">{error}</p>}
    </div>
  );
}
