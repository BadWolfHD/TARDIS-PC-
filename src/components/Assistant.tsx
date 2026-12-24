import { useEffect, useState, type CSSProperties } from "react";
import type { AssistantState, Ring } from "../lib/assistant";
import { motionOn } from "../lib/motion";
import { typeSteps } from "../lib/typewriter";
import { CountUp } from "./DoneBurst";
import { CobaltoMark } from "./Logo";
import { ringColor, ScanChecklist, type ScanStep } from "./StatusHero";

/** La frase di Cobalto, una parola alla volta (subito intera con le animazioni calme). */
export function Say({ text, className = "as-say", tag: Tag = "h1" }: { text: string; className?: string; tag?: "h1" | "p" }) {
  const [shown, setShown] = useState(text);
  useEffect(() => {
    const steps = typeSteps(text, !motionOn());
    setShown(steps[0]);
    if (steps.length === 1) return;
    let i = 0;
    const t = setInterval(() => {
      i += 1;
      setShown(steps[i]);
      if (i >= steps.length - 1) clearInterval(t);
    }, 90);
    return () => clearInterval(t);
  }, [text]);
  return (
    <Tag className={className} aria-label={text}>
      <span aria-hidden>{shown}</span>
    </Tag>
  );
}

/** Un anello piccolo: voto vero della categoria o «—». Fuori dalla Home (tutorial) non è un collegamento. */
export function RingMini({ r, busy, link = true, count = false, i = 0 }: { r: Ring; busy: boolean; link?: boolean; /** Il numero sale da zero (tutorial). */ count?: boolean; /** Posizione, per far partire gli anelli uno dopo l'altro. */ i?: number }) {
  const R = 40;
  const C = 2 * Math.PI * R;
  const pct = r.score == null ? 0 : Math.max(0, Math.min(100, r.score)) / 100;
  const cls = `as-ring ${r.score == null ? "empty" : ""} ${busy ? "busy" : ""}`;
  const style = { "--rc": ringColor(r.score), "--i": i } as CSSProperties;
  const label = `${r.label}: ${r.score == null ? "non misurato" : `${r.score} su 100`}`;
  const inner = (
    <>
      <svg viewBox="0 0 96 96" aria-hidden>
        <circle className="track" cx="48" cy="48" r={R} />
        <circle className="arc" cx="48" cy="48" r={R} strokeDasharray={`${C}`} strokeDashoffset={C * (1 - pct)} transform="rotate(-90 48 48)" />
      </svg>
      <b>{r.score == null ? "—" : count ? <CountUp value={r.score} fmt={String} ms={1300} /> : r.score}</b>
      <span>{r.label}</span>
    </>
  );
  return link ? (
    <a className={cls} href={r.href} style={style} aria-label={label}>{inner}</a>
  ) : (
    <div className={cls} style={style} role="img" aria-label={label}>{inner}</div>
  );
}

const LABEL: Record<NonNullable<AssistantState["primary"]>, string> = {
  scan: "Controlla il PC",
  fixall: "Sistema tutto",
  showFirst: "Mostrami il primo",
  rescan: "Controlla di nuovo",
};

/** La scheda grande della Home: Cobalto dice una cosa, mostra al massimo tre punti e propone un solo pulsante. */
export function Assistant({ state, rings, greet, steps, onPrimary, onDetails, note }: {
  state: AssistantState;
  rings: Ring[];
  greet?: string;
  steps: ScanStep[];
  onPrimary: () => void;
  onDetails?: () => void;
  /** Una riga breve sotto la frase (esito dell'ultimo controllo o intervento). */
  note?: string;
}) {
  const scanning = state.kind === "scanning";
  return (
    <section className={`hero assistant k-${state.kind}`} aria-live="polite">
      <div className="as-body">
        <div className="as-who">
          <CobaltoMark mode={scanning ? "beat" : "static"} className="as-mark" />
          <span>{greet ? `${greet}, sono Cobalto` : "Cobalto"}</span>
        </div>
        <Say text={state.say} />
        {note && <p className="as-note">{note}</p>}
        {state.chips.length > 0 && (
          <ol className="as-chips">
            {state.chips.map((c, i) => (
              <li key={c} style={{ "--i": i } as CSSProperties}>
                <b>{i + 1}</b>
                {c}
              </li>
            ))}
          </ol>
        )}
        {scanning && steps.length > 0 && <ScanChecklist steps={steps} />}
        {!scanning && (state.primary || onDetails) && (
          <div className="as-cta">
            {state.primary && <button className="pill-btn solid big" onClick={onPrimary}>{LABEL[state.primary]}</button>}
            {onDetails && <button className="pill-btn" onClick={onDetails}>Fammi vedere</button>}
          </div>
        )}
      </div>
      <div className="as-rings" aria-label="Lo stato del PC in quattro voti">
        {rings.map((r) => <RingMini key={r.id} r={r} busy={scanning} />)}
      </div>
    </section>
  );
}
