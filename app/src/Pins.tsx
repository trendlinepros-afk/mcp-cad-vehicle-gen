import type { Pin, PinStatus } from "./api";

const STATUS: { value: PinStatus; label: string }[] = [
  { value: "open", label: "Open" },
  { value: "planned", label: "Planned" },
  { value: "fixed", label: "Fixed" },
  { value: "wont_fix", label: "Won't fix" },
];

/** Every pin on the machine: what's wrong, the plan, and its status. */
export function Pins({
  pins,
  onFocus,
  onUpdate,
  onDelete,
}: {
  pins: Pin[];
  onFocus: (p: Pin) => void;
  onUpdate: (p: Pin, change: { note?: string; status?: PinStatus; plan?: string }) => void;
  onDelete: (p: Pin) => void;
}) {
  if (pins.length === 0) {
    return (
      <p className="muted small">
        Click a spot on the machine, then <strong>Drop pin here</strong> to mark an issue. Pins are shared with Claude (chat
        and MCP), which can zoom in, plan a fix and mark them done.
      </p>
    );
  }
  return (
    <ul className="pins">
      {pins.map((p) => (
        <li key={p.id} className={`pin ${p.status}`}>
          <div className="pin-head">
            <button className="pin-num" onClick={() => onFocus(p)} title="Zoom to this pin">
              {p.number}
            </button>
            <span className="small">
              <strong>{p.part.replace(/_/g, " ")}</strong> <span className="muted">· {p.author}</span>
            </span>
            <select value={p.status} onChange={(e) => onUpdate(p, { status: e.target.value as PinStatus })}>
              {STATUS.map((s) => (
                <option key={s.value} value={s.value}>
                  {s.label}
                </option>
              ))}
            </select>
            <button className="pin-del" onClick={() => onDelete(p)} title="Delete pin">
              ×
            </button>
          </div>
          <textarea
            className="small"
            defaultValue={p.note}
            onBlur={(e) => e.target.value !== p.note && onUpdate(p, { note: e.target.value })}
          />
          {p.plan && (
            <p className="pin-plan small">
              <span className="muted">Plan: </span>
              {p.plan}
            </p>
          )}
        </li>
      ))}
    </ul>
  );
}
