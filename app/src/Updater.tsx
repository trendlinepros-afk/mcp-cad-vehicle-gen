import { useEffect, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

type State =
  | { kind: "idle" }
  | { kind: "available"; update: Update }
  | { kind: "installing"; percent: number | null }
  | { kind: "error"; message: string };

/** Checks GitHub Releases on start-up and offers a one-click update. */
export function UpdateBanner() {
  const [state, setState] = useState<State>({ kind: "idle" });

  useEffect(() => {
    if (import.meta.env.DEV) return;
    check()
      .then((update) => update && setState({ kind: "available", update }))
      // No network or updater not configured: stay quiet, the app works offline.
      .catch((e) => console.warn("update check failed", e));
  }, []);

  if (state.kind === "idle") return null;

  const install = async (update: Update) => {
    let total = 0;
    let done = 0;
    setState({ kind: "installing", percent: null });
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") total = event.data.contentLength ?? 0;
        if (event.event === "Progress") {
          done += event.data.chunkLength;
          setState({ kind: "installing", percent: total ? Math.round((done / total) * 100) : null });
        }
      });
      await relaunch();
    } catch (e) {
      setState({ kind: "error", message: String(e) });
    }
  };

  return (
    <div className="banner" role="status">
      {state.kind === "available" && (
        <>
          <span>Vehicle Studio {state.update.version} is available.</span>
          <button onClick={() => install(state.update)}>Update and restart</button>
        </>
      )}
      {state.kind === "installing" && (
        <span>Downloading update{state.percent !== null ? ` (${state.percent}%)` : ""}…</span>
      )}
      {state.kind === "error" && <span>Update failed: {state.message}</span>}
    </div>
  );
}
