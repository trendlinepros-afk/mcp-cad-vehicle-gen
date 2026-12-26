/** Says once per PC, before the first run, that something costs the user's
 * own money. Returns false when they'd rather not. */
export function agreeToPay(what: "chat" | "research", limitUsd: number): boolean {
  const key = `paid-ok-${what}`;
  if (localStorage.getItem(key)) return true;
  const ok = confirm(
    (what === "chat"
      ? "This uses your own Claude API key, and Anthropic charges you for it.\n\n"
      : "Research uses your own Claude API key, and Anthropic charges you for it.\n\n") +
      `It stops at about $${limitUsd.toFixed(2)} per ${what === "chat" ? "message" : "run"}. You can change that limit ` +
      `${what === "chat" ? "under the chat box" : "beside the button"}, and "Credits" at the top right shows what this machine has cost so far.\n\n` +
      "It's optional: Claude Desktop or the ChatGPT app can build the same machine with your own account and no key (see Settings).\n\nGo ahead?",
  );
  if (ok) localStorage.setItem(key, "1");
  return ok;
}
