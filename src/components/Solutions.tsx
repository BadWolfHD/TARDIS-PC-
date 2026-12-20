import { useState } from "react";
import { useApp } from "../lib/store";
import { SOL_KIND } from "../lib/verdict";
import type { Solution } from "../lib/types";
import { CrashModal } from "./CrashModal";

export { SOL_KIND };

function Row({ s }: { s: Solution }) {
  const [open, setOpen] = useState(false);
  const [crash, setCrash] = useState(false);
  const { info, isLocal } = useApp();
  const crashGuide = s.basis.includes("hw_crashes") && !!info?.is_windows && isLocal;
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
        {crashGuide && <button className="btn primary sm" onClick={() => setCrash(true)}>Come risolvere</button>}
        {s.route && <a className="btn ghost sm" href={s.route}>{s.route_label ?? "Apri"}</a>}
        {s.details.length > 0 && <button className="chip" onClick={() => setOpen(!open)} aria-expanded={open}>{open ? "Nascondi" : "Vedi le prove"}</button>}
      </div>
      {crash && <CrashModal onClose={() => setCrash(false)} />}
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
