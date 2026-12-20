import { useState } from "react";
import type { Solution } from "../lib/types";

export const SOL_KIND: Record<Solution["kind"], string> = { subito: "Subito", manutenzione: "Manutenzione", hardware: "Hardware" };

function Row({ s }: { s: Solution }) {
  const [open, setOpen] = useState(false);
  return (
    <li className={`sol ${s.severity}`}>
      <span className={`sol-tag ${s.kind}`}>{SOL_KIND[s.kind]}</span>
      <div className="sol-main">
        <strong>{s.title}</strong>
        <span className="dim sm">{s.why}{!s.real && " (da verificare)"}</span>
        {open && s.details.length > 0 && (
          <ul className="plain dim sm sol-proof">{s.details.map((d, i) => <li key={i}>{d}</li>)}</ul>
        )}
      </div>
      <div className="sol-act">
        {s.route && <a className="btn ghost sm" href={s.route}>{s.route_label ?? "Apri"}</a>}
        {s.details.length > 0 && <button className="chip" onClick={() => setOpen(!open)} aria-expanded={open}>{open ? "Nascondi" : "Vedi le prove"}</button>}
      </div>
    </li>
  );
}

/** «Cosa fare»: poche righe, ognuna con il tipo (Subito, Manutenzione, Hardware) e le prove su richiesta. */
export function SolutionList({ items, limit = 4 }: { items: Solution[]; limit?: number }) {
  const [all, setAll] = useState(false);
  const shown = all ? items : items.slice(0, limit);
  return (
    <div>
      <ul className="plain sol-list">{shown.map((s) => <Row key={s.id} s={s} />)}</ul>
      {items.length > limit && <button className="chip" style={{ marginTop: 10 }} onClick={() => setAll(!all)}>{all ? "Mostra meno" : `Mostra altre ${items.length - limit}`}</button>}
    </div>
  );
}
