import { useEffect, useMemo, useState } from "react";
import { api } from "./api";

type Entry = { id: string; title: string; summary: string };

/** Minimal Markdown rendering: headings, lists, tables, paragraphs, bold. */
function Markdown({ text }: { text: string }) {
  const blocks = useMemo(() => text.split(/\n{2,}/), [text]);
  const inline = (s: string) =>
    s.split(/(\*\*[^*]+\*\*)/g).map((part, i) =>
      part.startsWith("**") ? <strong key={i}>{part.slice(2, -2)}</strong> : <span key={i}>{part}</span>,
    );
  return (
    <div className="md">
      {blocks.map((b, i) => {
        const t = b.trim();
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
        if (/^[-*] /m.test(t) && t.split("\n").every((l) => /^\s*([-*] |\d+\. )/.test(l) || l.startsWith("  "))) {
          return (
            <ul key={i}>
              {t.split(/\n(?=\s*[-*] |\d+\. )/).map((l, j) => (
                <li key={j}>{inline(l.replace(/^\s*([-*]|\d+\.)\s+/, ""))}</li>
              ))}
            </ul>
          );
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

function CylinderCalc() {
  const [v, setV] = useState({ bore: 120, rod: 85, pressure: 35, flow: 205 });
  const [out, setOut] = useState<Awaited<ReturnType<typeof api.calcCylinder>> | null>(null);
  useEffect(() => {
    api.calcCylinder(v.bore, v.rod, v.pressure, v.flow).then(setOut).catch(() => setOut(null));
  }, [v]);
  const field = (k: keyof typeof v, label: string, unit: string) => (
    <label className="prop">
      <span>{label}</span>
      <input type="number" value={v[k]} onChange={(e) => setV({ ...v, [k]: Number(e.target.value) })} />
      <span className="muted small">{unit}</span>
    </label>
  );
  return (
    <fieldset className="calc">
      <legend>Hydraulic cylinder</legend>
      {field("bore", "Bore", "mm")}
      {field("rod", "Rod", "mm")}
      {field("pressure", "Pressure", "MPa")}
      {field("flow", "Flow", "L/min")}
      {out && (
        <p className="small">
          Push <strong>{out.push_kn.toFixed(0)} kN</strong> · pull {out.pull_kn.toFixed(0)} kN · extend {out.extend_m_s.toFixed(2)} m/s ·
          retract {out.retract_m_s.toFixed(2)} m/s · {out.hydraulic_kw.toFixed(0)} kW hydraulic
        </p>
      )}
    </fieldset>
  );
}

/** The built-in machinery knowledge base: search, read, calculate. */
export function Knowledge() {
  const [index, setIndex] = useState<Entry[]>([]);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<Entry[] | null>(null);
  const [article, setArticle] = useState<{ title: string; body: string; summary: string } | null>(null);

  useEffect(() => {
    api.knowledgeIndex().then(setIndex).catch(() => setIndex([]));
  }, []);
  useEffect(() => {
    if (!query.trim()) return setHits(null);
    const t = setTimeout(() => api.knowledgeSearch(query).then(setHits), 150);
    return () => clearTimeout(t);
  }, [query]);

  const groups = useMemo(() => {
    const g: Record<string, Entry[]> = {};
    for (const e of index) (g[e.id.split("/")[0]] ??= []).push(e);
    return g;
  }, [index]);
  const open = (id: string) => api.knowledgeArticle(id).then(setArticle);
  const list = hits ?? null;

  return (
    <div className="knowledge">
      <aside className="kb-nav">
        <input placeholder="Search: hydraulics, bucket linkage, DPF…" value={query} onChange={(e) => setQuery(e.target.value)} />
        {list
          ? list.map((h) => (
              <button key={h.id} className="project" onClick={() => open(h.id)}>
                <span>{h.title}</span>
              </button>
            ))
          : Object.entries(groups).map(([g, items]) => (
              <div key={g}>
                <h4 className="muted">{g}</h4>
                {items.map((e) => (
                  <button key={e.id} className="project" onClick={() => open(e.id)}>
                    <span>{e.title}</span>
                  </button>
                ))}
              </div>
            ))}
        <CylinderCalc />
      </aside>
      <article className="kb-article">
        {article ? (
          <>
            <h2>{article.title}</h2>
            <p className="muted">{article.summary}</p>
            <Markdown text={article.body} />
          </>
        ) : (
          <div className="empty">
            <h2>Machinery knowledge base</h2>
            <p className="muted">
              {index.length} articles on how heavy equipment works and what its parts look like: hydraulics, linkages,
              engines, drivetrains, tracks, cabs and every machine type. Claude reads these while modelling.
            </p>
          </div>
        )}
      </article>
    </div>
  );
}
