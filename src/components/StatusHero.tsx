import type { CSSProperties, ReactNode } from "react";
import { useTween } from "../lib/motion";
import { HeroArt } from "./Shelf";

export type StepState = "wait" | "run" | "ok" | "fail";
/** Un passo del controllo: lo stato cambia solo quando la chiamata vera è finita. */
export interface ScanStep { id: string; label: string; state: StepState; note?: string }

/** Colore dell'anello per il voto: stessa scala dell'anello classico, in tinte chiare per stare sullo sfondo blu. */
export function ringColor(score: number | null): string {
  if (score == null) return "rgba(255,255,255,.55)";
  return score >= 90 ? "#30d158" : score >= 75 ? "#64d2ff" : score >= 55 ? "#ffd60a" : "#ff6961";
}

const TICK = (
  <svg viewBox="0 0 24 24" aria-hidden width="13" height="13" fill="none" stroke="currentColor" strokeWidth="3.2" strokeLinecap="round" strokeLinejoin="round">
    <path d="m5 12.5 4.5 4.5L19 7.5" />
  </svg>
);

/** L'elenco dei passi del controllo, con stato reale per ognuno. */
export function ScanChecklist({ steps }: { steps: ScanStep[] }) {
  return (
    <ol className="scan-steps" aria-label="Avanzamento del controllo" aria-live="polite">
      {steps.map((s) => (
        <li key={s.id} className={`scan-step ${s.state}`}>
          <span className="scan-ico" aria-hidden>
            {s.state === "run" ? <span className="spinner" /> : s.state === "ok" ? TICK : s.state === "fail" ? "!" : <i />}
          </span>
          <span className="scan-label">{s.label}</span>
          {s.state === "fail" && <span className="scan-note">{s.note ?? "non riuscito"}</span>}
        </li>
      ))}
    </ol>
  );
}

/** La grande scheda della Home: voto di salute nell'anello, titolo, pulsante «Controlla il PC» e, durante il controllo, i passi veri. */
export function StatusHero({ score, title, sub, scanning, done, steps, actions, onRing, delta, greet, explain, idle }: {
  score: number | null;
  title: string;
  sub?: ReactNode;
  scanning: boolean;
  /** Un controllo è appena finito in questa sessione. */
  done: boolean;
  steps: ScanStep[];
  actions?: ReactNode;
  onRing?: () => void;
  /** Punti guadagnati dall'ultima misura (solo se positivi): compare un attimo accanto all'anello. */
  delta?: number | null;
  /** Saluto in cima alla scheda (secondo l'ora). */
  greet?: string;
  /** Una frase che spiega cosa vuol dire il voto. */
  explain?: string;
  /** Nessun controllo fatto finora: l'anello resta vuoto e dice «Non ancora controllato». */
  idle?: boolean;
}) {
  const r = 54;
  const c = 2 * Math.PI * r;
  const col = ringColor(score);
  // Quando il voto cambia dopo un controllo o un intervento, il numero scorre dal valore di prima a quello misurato.
  const shown = useTween(score);
  return (
    <section className={`hero status-hero ${idle ? "idle" : ""} ${scanning ? "scanning" : ""} ${done && !scanning ? "done" : ""}`} aria-label={title}>
      <HeroArt />
      <div className="hero-body">
        <div className="hero-eyebrow">{greet ? <span className="hero-greet">{greet}</span> : "Stato del PC"}</div>
        <h1>{title}</h1>
        {sub && <p className="hero-sub">{sub}</p>}
        {explain && !scanning && <p className="hero-explain">{explain}</p>}
        {scanning ? <ScanChecklist steps={steps} /> : actions && <div className="hero-cta">{actions}</div>}
      </div>
      <button className="status-ring" onClick={onRing} disabled={!onRing} style={{ "--rc": col } as CSSProperties} aria-label={idle ? "Salute del PC: non ancora controllata" : `Salute del PC: ${score ?? "non calcolabile"}. Apri i dettagli`}>
        <span className="radar" aria-hidden />
        <svg viewBox="0 0 128 128" aria-hidden>
          <circle className="track" cx="64" cy="64" r={r} fill="none" strokeWidth="8" />
          <circle className="arc" cx="64" cy="64" r={r} fill="none" stroke={col} strokeWidth="8" strokeLinecap="round" strokeDasharray={`${((score ?? 0) / 100) * c} ${c}`} transform="rotate(-90 64 64)" style={{ "--c": c } as CSSProperties} />
        </svg>
        <span className="ring-center">
          <b>{shown ?? "—"}</b>
          <span>{idle ? "Non ancora controllato" : "Salute del PC"}</span>
        </span>
        {delta != null && delta > 0 && <span className="ring-delta" role="status">+{delta}</span>}
      </button>
    </section>
  );
}
