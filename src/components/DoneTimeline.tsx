import type { CSSProperties } from "react";
import { bytes } from "../lib/format";
import type { DoneDay, DoneKind } from "../lib/savings";

const ICON: Record<DoneKind, string> = {
  clean: "M5 7h14M9 7V4h6v3m-8 0 1 13h8l1-13",
  applied: "M5 12.5 10 17l9-10",
  restored: "M4 12a8 8 0 1 0 2.4-5.7M4 4v4h4",
  failed: "M12 7v6m0 4h.01",
};
const KIND_LABEL: Record<DoneKind, string> = { clean: "Pulizia", applied: "Fatto", restored: "Ripristinato", failed: "Non riuscito" };
const hhmm = (ts: number) => new Date(ts).toLocaleTimeString("it-IT", { hour: "2-digit", minute: "2-digit" });

/** «Cosa ho fatto per te»: ogni giorno le pulizie e gli interventi veri, con lo spazio liberato quando c'è. */
export function DoneTimeline({ days }: { days: DoneDay[] }) {
  if (days.length === 0) return <p className="dim">Ancora niente: quando pulisco o sistemo qualcosa lo trovi qui.</p>;
  let n = 0;
  return (
    <div className="done-tl">
      {days.map((d) => (
        <section key={d.label} className="done-day">
          <h3>{d.label}</h3>
          <ol>
            {d.items.map((it) => (
              <li key={`${it.ts}-${it.title}`} className={`done-it k-${it.kind}`} style={{ "--i": Math.min(n++, 12) } as CSSProperties}>
                <span className="done-ic" aria-label={KIND_LABEL[it.kind]}>
                  <svg viewBox="0 0 24 24" aria-hidden><path d={ICON[it.kind]} /></svg>
                </span>
                <span className="done-txt">
                  <strong>{it.title}</strong>
                  <span className="faint sm">{hhmm(it.ts)}{it.kind === "failed" ? " · non riuscito" : it.kind === "restored" ? " · riportato com'era" : ""}</span>
                </span>
                {it.bytes != null && <b className="done-bytes">{bytes(it.bytes)}</b>}
              </li>
            ))}
          </ol>
        </section>
      ))}
      <p className="faint sm">Ogni intervento si può annullare da Ottimizzazione → Cronologia e ripristino. Lo spazio liberato è contato da quando Cobalto ha iniziato ad annotarlo.</p>
    </div>
  );
}
