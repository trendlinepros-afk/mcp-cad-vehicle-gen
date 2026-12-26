import { useMemo } from "react";

const inline = (s: string) =>
  s.split(/(\*\*[^*]+\*\*|\*[^*\s][^*]*\*)/g).map((part, i) =>
    part.startsWith("**") ? (
      <strong key={i}>{part.slice(2, -2)}</strong>
    ) : /^\*[^*]+\*$/.test(part) ? (
      <em key={i}>{part.slice(1, -1)}</em>
    ) : (
      <span key={i}>{part}</span>
    ),
  );

/** A block of text to copy, with its button. */
export function Copyable({ text }: { text: string }) {
  return (
    <div className="copyable">
      <pre className="code">{text}</pre>
      <button
        onClick={(e) => {
          const b = e.currentTarget;
          navigator.clipboard.writeText(text).then(
            () => (b.textContent = "Copied"),
            () => (b.textContent = "Select it and press Ctrl+C"),
          );
        }}
      >
        Copy
      </button>
    </div>
  );
}

/** Minimal Markdown rendering: headings, lists, tables, code, paragraphs, bold. */
export function Markdown({ text }: { text: string }) {
  const blocks = useMemo(() => text.split(/\n{2,}/), [text]);
  return (
    <div className="md">
      {blocks.map((b, i) => {
        const t = b.trim();
        if (t.startsWith("```")) return <Copyable key={i} text={t.replace(/^```\w*\n/, "").replace(/\n?```$/, "")} />;
        if (t.startsWith("|")) {
          const rows = t.split("\n").filter((r) => !/^\|\s*-/.test(r));
          return (
            <table key={i}>
              <tbody>
                {rows.map((r, j) => (
                  <tr key={j}>
                    {r.split("|").slice(1, -1).map((c, k) =>
                      j === 0 ? <th key={k}>{inline(c.trim())}</th> : <td key={k}>{inline(c.trim())}</td>,
                    )}
                  </tr>
                ))}
              </tbody>
            </table>
          );
        }
        const h = t.match(/^(#{1,4})\s+(.*)/);
        if (h && !t.includes("\n")) {
          const level = h[1].length;
          return level <= 1 ? <h2 key={i}>{h[2]}</h2> : level === 2 ? <h3 key={i}>{h[2]}</h3> : <h4 key={i}>{h[2]}</h4>;
        }
        if (/^([-*]|\d+\.) /m.test(t) && t.split("\n").every((l) => /^\s*([-*] |\d+\. )/.test(l) || l.startsWith("  "))) {
          const items = t.split(/\n(?=\s*[-*] |\d+\. )/).map((l, j) => (
            <li key={j}>{inline(l.replace(/^\s*([-*]|\d+\.)\s+/, ""))}</li>
          ));
          return /^\d+\. /.test(t) ? <ol key={i}>{items}</ol> : <ul key={i}>{items}</ul>;
        }
        if (h) {
          const [first, ...rest] = t.split("\n");
          return (
            <div key={i}>
              <h3>{first.replace(/^#+\s+/, "")}</h3>
              <p>{inline(rest.join(" "))}</p>
            </div>
          );
        }
        return <p key={i}>{inline(t.replace(/\n/g, " "))}</p>;
      })}
    </div>
  );
}
