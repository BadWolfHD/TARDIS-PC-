import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { NAV } from "../nav";
import { TUTORIAL, helpFor } from "../lib/help";
import { useApp } from "../lib/store";
import { CobaltoMark, Wordmark } from "./Logo";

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

/** Larghezza e altezza del disegno del battito che fa da barra di avanzamento nel tutorial. */
const ECG_W = 360;
const ECG_H = 40;

/**
 * Il battito del tutorial: una linea piatta con un picco per ogni schermata. La parte accesa arriva fino al picco
 * della schermata in cui sei. Le lunghezze si calcolano dai punti veri del disegno, non a occhio.
 */
export function ecgGeometry(n: number) {
  const xs = Array.from({ length: n }, (_, k) => (n === 1 ? ECG_W / 2 : 28 + (k * (ECG_W - 56)) / (n - 1)));
  const pts: [number, number][] = [[0, 24]];
  const endIdx: number[] = [];
  xs.forEach((x) => {
    [[x - 16, 24], [x - 9, 24], [x - 4, 8], [x + 2, 38], [x + 7, 17], [x + 11, 24]].forEach((p) => pts.push(p as [number, number]));
    endIdx.push(pts.length - 1);
  });
  pts.push([ECG_W, 24]);
  const cum = [0];
  for (let k = 1; k < pts.length; k++) cum.push(cum[k - 1] + Math.hypot(pts[k][0] - pts[k - 1][0], pts[k][1] - pts[k - 1][1]));
  const total = cum[cum.length - 1];
  return { xs, d: pts.map((p, k) => `${k ? "L" : "M"}${p[0]},${p[1]}`).join(" "), upTo: endIdx.map((e) => cum[e] / total) };
}

/** Tutorial a schermo intero: si apre da solo al primo avvio e si può rivedere da Impostazioni o dal «?». */
export function Tutorial() {
  const { closeTutorial } = useApp();
  const [i, setI] = useState(0);
  const [dir, setDir] = useState<"fwd" | "back">("fwd");
  const last = i === TUTORIAL.length - 1;
  const step = TUTORIAL[i];
  const primary = useRef<HTMLButtonElement>(null);
  const ecg = useMemo(() => ecgGeometry(TUTORIAL.length), []);
  const go = (n: number) => {
    setDir(n >= i ? "fwd" : "back");
    setI(Math.max(0, Math.min(TUTORIAL.length - 1, n)));
  };
  const next = () => (last ? closeTutorial() : go(i + 1));
  const back = () => go(i - 1);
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
  const words = step.title.split(" ");
  return createPortal(
    <div className="tut" data-step={i} data-dir={dir} role="dialog" aria-modal="true" aria-label="Tutorial di Cobalto" style={{ ["--tc" as string]: COLORS[i % COLORS.length], ["--ti" as string]: i }}>
      <div className="tut-stage" aria-hidden>
        <CobaltoMark className="tut-crystal" mode="assemble" />
      </div>
      <div className="tut-brand" aria-hidden>
        <CobaltoMark mode="static" />
        <b>Cobalto</b>
      </div>
      <div className={`tut-card ${i === 0 ? "welcome" : ""}`} key={i}>
        {i === 0 ? (
          <h2 className="tut-hello">
            <span className="hello">Benvenuto in</span>
            <Wordmark className="huge" />
          </h2>
        ) : (
          <>
            <div className="tut-art">
              <Art icon={step.icon} />
            </div>
            <h2>
              {words.map((w, k) => (
                <span key={k}>
                  <span className="w" style={{ ["--w" as string]: k }}>
                    <i>{w}</i>
                  </span>{" "}
                </span>
              ))}
            </h2>
          </>
        )}
        <p>{step.text}</p>
      </div>
      <div className="tut-foot">
        <button className="tut-skip" onClick={closeTutorial}>
          Salta
        </button>
        <div className="tut-ecg" role="group" aria-label="Schermate del tutorial">
          <svg viewBox={`0 0 ${ECG_W} ${ECG_H}`} aria-hidden>
            <path className="ecg-track" d={ecg.d} pathLength={1} />
            <path className="ecg-live" d={ecg.d} pathLength={1} style={{ strokeDasharray: `${ecg.upTo[i]} 1` }} />
          </svg>
          {ecg.xs.map((x, k) => (
            <button key={k} className={`ecg-node ${k === i ? "on" : ""} ${k < i ? "past" : ""}`} style={{ left: `${(x / ECG_W) * 100}%` }} onClick={() => go(k)} aria-label={`Schermata ${k + 1} di ${TUTORIAL.length}: ${TUTORIAL[k].title}`} aria-current={k === i ? "step" : undefined} />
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
