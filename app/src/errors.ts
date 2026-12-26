/** Errors shown since the app started, kept in memory for "Report a
 * problem". Nothing here is written down or sent by itself. */
const recent: string[] = [];

export function noteError(where: string, e: unknown) {
  const text = e instanceof Error ? `${e.message}` : String(e);
  const line = `${where}: ${text}`.slice(0, 600);
  // The same failure over and over (a poll) is one line.
  if (recent[recent.length - 1]?.endsWith(line)) return;
  recent.push(`${new Date().toISOString().slice(11, 19)} UTC ${line}`);
  if (recent.length > 50) recent.shift();
}

export const recentErrors = () => [...recent];

// The 3D view's own crashes arrive here first, with the real reason.
let panic: string | null = null;
/** Why the 3D view crashed (its exception only says "unreachable"). */
export const viewCrash = () => panic;
const consoleError = console.error;
console.error = (...args: unknown[]) => {
  const text = String(args[0] ?? "");
  if (text.startsWith("panicked at")) {
    panic = text.split("\n")[1]?.trim() || text;
    noteError("3D view", text.split("\n").slice(0, 2).join(" "));
  }
  consoleError(...args);
};
window.addEventListener("error", (e) => noteError("window", e.error ?? e.message));
window.addEventListener("unhandledrejection", (e) => noteError("window", e.reason));
