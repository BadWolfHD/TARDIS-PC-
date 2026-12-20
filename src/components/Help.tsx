import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { NAV } from "../nav";
import { TUTORIAL, helpFor } from "../lib/help";
import { useApp } from "../lib/store";

export const HelpIcon = () => (
  <svg viewBox="0 0 24 24" aria-hidden>
    <path d="M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm-2.5 6.2a2.6 2.6 0 1 1 3.7 2.3c-.8.4-1.2 1-1.2 1.8M12 16.8h.01" />
  </svg>
);

/** Pannello laterale «Come funziona»: cosa fa la pagina e ogni pulsante, con cosa cambia davvero. */
export function HelpPanel({ page, param, onClose }: { page: string; param: string; onClose: () => void }) {
  const { openTutorial } = useApp();
  const h = helpFor(page, param);
  const closeRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    closeRef.current?.focus();
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("keydown", key);
      prev?.focus?.();
    };
  }, [onClose]);
  return createPortal(
    <div className="help-back" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <aside className="help" role="dialog" aria-modal="true" aria-labelledby="help-title">
        <header>
          <div>
            <span className="help-eyebrow">Come funziona</span>
            <h2 id="help-title">{h.title}</h2>
          </div>
          <button ref={closeRef} className="icon-btn" onClick={onClose} aria-label="Chiudi">
            ✕
          </button>
        </header>
        <div className="help-body">
          <p className="help-intro">{h.intro}</p>
          <dl className="help-items">
            {h.items.map((it) => (
              <div key={it.label}>
                <dt>{it.label}</dt>
                <dd>{it.text}</dd>
              </div>
            ))}
          </dl>
          {h.notes && (
            <ul className="help-notes">
              {h.notes.map((n) => (
                <li key={n}>{n}</li>
              ))}
            </ul>
          )}
        </div>
        <footer>
          <button
            className="btn"
            onClick={() => {
              onClose();
              openTutorial();
            }}
          >
            Rivedi il tutorial
          </button>
          <button className="btn primary" onClick={onClose}>
            Chiudi
          </button>
        </footer>
      </aside>
    </div>,
    document.body,
  );
}

const COLORS = ["#0a3d91", "#4b2a8c", "#0b6a5c", "#8a3a12", "#1b4f9c"];
const navIcon = (id: string) => NAV.find((n) => n.id === id)?.icon;

function Art({ icon }: { icon: string }) {
  if (icon === "logo") return <img src="/logo.svg" alt="" />;
  if (icon === "help") return <HelpIcon />;
  return <>{navIcon(icon === "pc" ? "hardware" : icon)}</>;
}

/** Tutorial a schermo intero: si apre da solo al primo avvio e si può rivedere da Impostazioni o dal «?». */
export function Tutorial() {
  const { closeTutorial } = useApp();
  const [i, setI] = useState(0);
  const last = i === TUTORIAL.length - 1;
  const step = TUTORIAL[i];
  const primary = useRef<HTMLButtonElement>(null);
  const next = () => (last ? closeTutorial() : setI((n) => n + 1));
  const back = () => setI((n) => Math.max(0, n - 1));
  useEffect(() => {
    primary.current?.focus();
  }, [i]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeTutorial();
      else if (e.key === "ArrowRight") next();
      else if (e.key === "ArrowLeft") back();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [i]);
  return createPortal(
    <div className="tut" role="dialog" aria-modal="true" aria-label="Tutorial di Cobalto" style={{ ["--tc" as string]: COLORS[i % COLORS.length] }}>
      <div className="tut-card" key={i}>
        <div className="tut-art">
          <Art icon={step.icon} />
        </div>
        <h2>{step.title}</h2>
        <p>{step.text}</p>
      </div>
      <div className="tut-foot">
        <button className="tut-skip" onClick={closeTutorial}>
          Salta
        </button>
        <div className="tut-dots" aria-hidden>
          {TUTORIAL.map((_, k) => (
            <i key={k} className={k === i ? "on" : ""} />
          ))}
        </div>
        <div className="tut-nav">
          {i > 0 && (
            <button className="pill-btn" onClick={back}>
              Indietro
            </button>
          )}
          <button ref={primary} className="pill-btn solid" onClick={next}>
            {last ? "Inizia" : "Avanti"}
          </button>
        </div>
      </div>
      <span className="sr-only" aria-live="polite">
        Schermata {i + 1} di {TUTORIAL.length}
      </span>
    </div>,
    document.body,
  );
}

