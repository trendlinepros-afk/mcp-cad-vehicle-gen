import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type UpdateInfo } from "./api";

type State =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "current"; version: string }
  | { kind: "available"; info: UpdateInfo }
  | { kind: "installing"; percent: number | null }
  | { kind: "error"; message: string };

/** "Check for updates" in the sidebar. Also checks quietly on start-up and
 * offers the update if there is one. */
export function UpdateCheck() {
  const [state, setState] = useState<State>({ kind: "idle" });

  const check = async (quiet: boolean) => {
    if (!quiet) setState({ kind: "checking" });
    try {
      const info = await api.checkUpdate();
      if (info.available && info.url) setState({ kind: "available", info });
      else if (!quiet) setState({ kind: "current", version: info.current });
    } catch (e) {
      if (!quiet) setState({ kind: "error", message: String(e) });
    }
  };

  useEffect(() => {
    if (!import.meta.env.DEV) check(true);
    const un = listen<number>("update-progress", (e) => setState({ kind: "installing", percent: e.payload }));
    return () => {
      un.then((f) => f());
    };
  }, []);

  const install = async (info: UpdateInfo) => {
    setState({ kind: "installing", percent: null });
    try {
      await api.installUpdate(info.url!);
    } catch (e) {
      setState({ kind: "error", message: String(e) });
    }
  };

  return (
    <div className="update-box">
      {state.kind === "available" ? (
        <>
          <p className="small">
            <strong>Version {state.info.latest}</strong> is available (you have {state.info.current}).
          </p>
          <div className="row">
            <button className="primary" onClick={() => install(state.info)}>Download and install</button>
            <button onClick={() => setState({ kind: "idle" })}>Later</button>
          </div>
        </>
      ) : state.kind === "installing" ? (
        <p className="small">
          Downloading the update{state.percent !== null ? ` · ${state.percent}%` : "…"} The app restarts when it's installed.
        </p>
      ) : (
        <>
          <button className="update-btn" onClick={() => check(false)} disabled={state.kind === "checking"}>
            {state.kind === "checking" ? "Checking…" : "Check for updates"}
          </button>
          {state.kind === "current" && <p className="muted small">You're up to date (v{state.version}).</p>}
          {state.kind === "error" && <p className="error-text small">Couldn't check: {state.message}</p>}
        </>
      )}
    </div>
  );
}
