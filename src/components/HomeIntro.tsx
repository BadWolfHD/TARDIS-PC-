import { useState, type ReactNode } from "react";

const P = (d: string): ReactNode => (
  <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d={d} />
  </svg>
);

export const INTRO_POINTS: { title: string; text: string; icon: ReactNode }[] = [
  { title: "Controlla", text: "Legge hardware, dischi e impostazioni e dice cosa va e cosa no. Non cambia nulla nel sistema.", icon: P("M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14Zm9 16-4-4") },
  { title: "Ti spiega", text: "Ogni giudizio ha la sua prova misurata. Se un dato non c'è, lo dice invece di indovinare.", icon: P("M12 8v.01M12 11v5m9-4a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z") },
  { title: "Sistema, se vuoi", text: "Ogni intervento ti mostra cosa cambia e parte solo con il tuo «sì». Dove si può, c'è il ripristino.", icon: P("M5 12.5 9.5 17 19 7.5") },
];

/** Scheda di benvenuto della Home: tre punti, chiudibile una volta per tutte. */
export function HomeIntro({ onClose }: { onClose: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <section className={`home-intro ${open ? "open" : "compact"}`} aria-label="Cosa fa Cobalto">
      <div className="intro-head">
        <div>
          <h2>Cosa fa Cobalto, in tre punti</h2>
          <p className="dim sm">Controlla, spiega e sistema solo se vuoi. Tutto resta su questo PC: nessun dato viene inviato a nessuno.</p>
        </div>
        <div className="row" style={{ gap: 8, flexShrink: 0 }}>
          <button className="chip" aria-expanded={open} aria-controls="intro-points" onClick={() => setOpen(!open)}>{open ? "Nascondi i tre punti" : "Mostra i tre punti"}</button>
          <button className="chip" onClick={onClose}>Ho capito</button>
        </div>
      </div>
      {open && (
        <ol className="intro-points" id="intro-points">
          {INTRO_POINTS.map((p) => (
            <li key={p.title}>
              <span className="intro-ic">{p.icon}</span>
              <span>
                <strong>{p.title}</strong>
                <span className="dim sm">{p.text}</span>
              </span>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
