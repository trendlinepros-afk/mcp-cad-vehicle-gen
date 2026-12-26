import { Component, type ReactNode } from "react";
import { noteError } from "./errors";
import { ReportProblem } from "./Report";

/** Shown in place of a blank window when part of the interface breaks. */
export class CrashScreen extends Component<{ children: ReactNode }, { error: string | null }> {
  state = { error: null as string | null };
  static getDerivedStateFromError(e: unknown) {
    return { error: String(e) };
  }
  componentDidCatch(e: unknown) {
    noteError("interface", e);
  }
  render() {
    if (this.state.error === null) return this.props.children;
    return (
      <div className="crash">
        <h2>Vehicle Studio ran into a problem</h2>
        <p>Your machines are safe: every change is saved as you make it. Reopen the window to carry on.</p>
        <button className="primary" onClick={() => location.reload()}>
          Reopen
        </button>
        <h3>If it keeps happening</h3>
        <ReportProblem />
        <p className="muted small">{this.state.error}</p>
      </div>
    );
  }
}
