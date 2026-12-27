import { useState } from "react";
import { api } from "./api";
import { recentErrors } from "./errors";
import { graphics } from "./gpu";

/** "Report a problem": saves a text file the user can read. Sends nothing. */
export function ReportProblem() {
  const [note, setNote] = useState("");
  const [saved, setSaved] = useState<{ path: string; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      const g = await graphics();
      setSaved(
        await api.saveProblemReport({
          note,
          errors: recentErrors(),
          about: [
            `3D view: ${g.works ? "supported (WebGPU)" : "not supported (no WebGPU)"}`,
            `Graphics: ${g.name}${g.software ? " (no graphics card in use: drawn by the processor)" : ""}`,
            `Window: ${innerWidth} x ${innerHeight}, scale ${devicePixelRatio}`,
            `Processor threads: ${navigator.hardwareConcurrency}`,
          ],
        }),
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <p className="muted small">
        Saves a text file on your desktop with the app's version, your Windows version and graphics card, the connection
        test and the latest errors. It leaves out your key, photos, models, name and folders. Nothing is sent: read it, then
        post the file in our Discord.
      </p>
      <textarea
        className="report-note"
        rows={3}
        value={note}
        onChange={(e) => setNote(e.target.value)}
        placeholder="What were you doing, and what went wrong? (optional)"
      />
      <div className="row">
        <button className="primary" onClick={save} disabled={busy}>
          {busy ? "Saving…" : "Save the report"}
        </button>
        {saved && <button onClick={() => api.showProblemReport().catch((e) => setError(String(e)))}>Show the file</button>}
        <button onClick={() => api.openDiscord().catch((e) => setError(String(e)))}>Open our Discord</button>
      </div>
      {error && <p className="error-text small">{error}</p>}
      {saved && (
        <>
          <p className="small">Saved: {saved.path}. This is all of it:</p>
          <pre className="code report-text">{saved.text}</pre>
        </>
      )}
    </>
  );
}

