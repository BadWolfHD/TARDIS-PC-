import type { CSSProperties, ReactNode } from "react";
import { CobaltoMark } from "./Logo";
import type { CleanGame } from "../lib/types";

export const LAUNCHER: Record<string, string> = { steam: "Steam", epic: "Epic Games", riot: "Riot Games", gog: "GOG", ea: "EA", ubisoft: "Ubisoft" };

// Colori scuri e opachi (testo bianco leggibile). Il colore di un gioco è sempre lo stesso: dipende solo dal nome.
const PALETTE = ["#8c2234", "#4b3499", "#8f4f0c", "#0e6262", "#1d4f91", "#6b3a7d", "#3f6b1f", "#7a3b2e"];
export const gameColor = (name: string): string => PALETTE[[...name].reduce((n, c) => n + c.charCodeAt(0), 0) % PALETTE.length];

export const gameLauncher = (g: CleanGame): string => (g.custom ? "Aggiunto da te" : LAUNCHER[g.launcher] ?? g.launcher);

export function gameStatus(g: CleanGame): { label: string; tone: "ok" | "todo" } {
  if (!g.usable) return { label: "Cartella non trovata", tone: "todo" };
  if (g.running) return { label: "Aperto ora", tone: "todo" };
  return g.tuned ? { label: "Ottimizzato", tone: "ok" } : { label: "Da ottimizzare", tone: "todo" };
}

/** Il logo di Cobalto, grande e trasparente, dietro il testo della scheda in evidenza. */
export function HeroArt() {
  return <CobaltoMark className="hero-art" mode="beat" />;
}

/** Grande scheda in evidenza (stile Apple TV): una cosa sola, con uno o due pulsanti. */
export function Hero({ color, eyebrow, title, sub, actions, chip, children }: { color?: string; eyebrow: string; title: string; sub?: ReactNode; actions?: ReactNode; chip?: ReactNode; children?: ReactNode }) {
  return (
    <section className="hero" style={color ? ({ "--hc": color } as CSSProperties) : undefined} aria-label={title}>
      <HeroArt />
      {chip}
      <div className="hero-body">
        <div className="hero-eyebrow">{eyebrow}</div>
        <h1>{title}</h1>
        {sub && <p className="hero-sub">{sub}</p>}
        {actions && <div className="hero-cta">{actions}</div>}
        {children}
      </div>
    </section>
  );
}

const CHECK = (
  <svg viewBox="0 0 24 24" aria-hidden width="12" height="12" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round">
    <path d="m5 12.5 4.5 4.5L19 7.5" />
  </svg>
);

/** Locandina di un gioco. */
export function Poster({ g }: { g: CleanGame }) {
  const s = gameStatus(g);
  return (
    <a className={`poster ${g.usable ? "" : "off"}`} href={`#/games/${encodeURIComponent(g.id)}`} style={{ "--pc": gameColor(g.name) } as CSSProperties} aria-disabled={!g.usable || undefined}>
      <span className={`poster-badge ${s.tone}`}>{s.tone === "ok" && CHECK}{s.label}</span>
      <span>
        <span className="poster-name">{g.name}</span>
        <span className="poster-sub">{gameLauncher(g)}</span>
      </span>
    </a>
  );
}

/** Ultima locandina della fila: azione (aggiungi / vedi tutti). */
export function PosterAction({ href, onClick, label, icon }: { href?: string; onClick?: () => void; label: string; icon?: "plus" | "arrow" }) {
  const ic = icon === "arrow" ? "M9 6l6 6-6 6" : "M12 5v14M5 12h14";
  const inner = (
    <>
      <svg viewBox="0 0 24 24" aria-hidden width="30" height="30" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round"><path d={ic} /></svg>
      <span>{label}</span>
    </>
  );
  return href ? <a className="poster add" href={href}>{inner}</a> : <button type="button" className="poster add" onClick={onClick}>{inner}</button>;
}

export function ShelfHead({ title, actions, sub }: { title: string; actions?: ReactNode; /** Una riga che spiega a cosa serve la sezione. */ sub?: string }) {
  return (
    <div className="shelf-head">
      <div className="shelf-text">
        <h2 className="shelf-title">{title}</h2>
        {sub && <p className="shelf-sub">{sub}</p>}
      </div>
      {actions && <div className="row">{actions}</div>}
    </div>
  );
}

export const BOLT = (
  <svg viewBox="0 0 24 24" aria-hidden width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M13 3 5 13.5h6L10 21l8-10.5h-6z" />
  </svg>
);
