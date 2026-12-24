import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import { TOUR, helpFor } from "../lib/help";
import { call } from "../lib/api";
import { ringsFrom, tutorialSay } from "../lib/assistant";
import { motionOn } from "../lib/motion";
import { FIRST_CHECK_KEY, runPlan, SCANNED_EVENT, scanPlanSteps, scanProgress, tutorialScenes, type Scene, type ScanStep, type StepId } from "../lib/scanPlan";
import type { HealthReport, HealthResponse } from "../lib/types";
import { RingMini } from "./Assistant";
import { ScanChecklist } from "./StatusHero";
import { lsGet, lsSet, useApp } from "../lib/store";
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

/** Colore di fondo di ogni scena. */
const SCENE_COLOR: Record<Scene, string> = { hello: "#0a3d91", ask: "#1b4f9c", scan: "#123a8a", result: "#0b6a5c", tour: "#4b2a8c" };

/** Parole che salgono una alla volta (con le animazioni calme compaiono e basta). */
function Words({ text }: { text: string }) {
  return (
    <h2 aria-label={text}>
      {text.split(" ").map((w, k) => (
        <span key={k} aria-hidden>
          <span className="w" style={{ ["--w" as string]: k }}>
            <i>{w}</i>
          </span>{" "}
        </span>
      ))}
    </h2>
  );
}

/** Dove sta ogni voce del menu: rettangoli veri, misurati sulla pagina. Le voci nascoste non ci sono. */
function useTourRects(on: boolean) {
  const [rects, setRects] = useState<(DOMRect | null)[]>([]);
  useLayoutEffect(() => {
    if (!on) return;
    const measure = () =>
      setRects(
        TOUR.map((t) => {
          const r = document.querySelector(`.side [data-tour="${t.id}"]`)?.getBoundingClientRect();
          return r && r.width > 0 && r.height > 0 ? r : null;
        }),
      );
    measure();
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, [on]);
  return rects;
}

/**
 * Tutorial a schermo intero: si apre da solo al primo avvio e si può rivedere da Impostazioni.
 * È il primo controllo fatto dal vivo: saluto → domanda → controllo vero → voto → giro del menu.
 */
export function Tutorial() {
  const { closeTutorial, isLocal, device, deviceId, info, dashSections } = useApp();
  const [scenes] = useState(() => tutorialScenes(!isLocal || lsGet(FIRST_CHECK_KEY) === "1" || !!device?.last_check_ms));
  const [i, setI] = useState(0);
  const scene = scenes[i];
  const last = i === scenes.length - 1;
  const [steps, setSteps] = useState<ScanStep[]>([]);
  const [report, setReport] = useState<HealthReport | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [stop, setStop] = useState(0);
  const primary = useRef<HTMLButtonElement>(null);
  const ecg = useMemo(() => ecgGeometry(scenes.length), [scenes.length]);
  const rects = useTourRects(scene === "tour");
  const stops = TOUR.map((t, k) => ({ ...t, rect: rects[k] ?? null })).filter((t) => t.rect);
  // Con le animazioni vivaci la scena esce scivolando prima che entri la successiva; il tutorial si chiude con uno zoom.
  const [leaving, setLeaving] = useState(false);
  const [closing, setClosing] = useState(false);
  const moving = useRef(false);
  const next = () => {
    const step = () => setI((n) => Math.min(scenes.length - 1, n + 1));
    if (!motionOn()) return step();
    if (moving.current) return; // un doppio clic non salta una scena
    moving.current = true;
    setLeaving(true);
    window.setTimeout(() => {
      moving.current = false;
      setLeaving(false);
      step();
    }, 280);
  };
  const close = () => {
    if (!motionOn()) return closeTutorial();
    setClosing(true);
    window.setTimeout(closeTutorial, 420);
  };
  const finish = () => {
    if (scene === "tour") window.location.hash = "#/dashboard";
    close();
  };

  // Il controllo vero: gli stessi passi di «Controlla il PC». Il voto arriva dalla salute calcolata adesso.
  const runCheck = async () => {
    lsSet(FIRST_CHECK_KEY, "1");
    const win = !!info?.is_windows;
    const fns: Record<StepId, () => Promise<unknown>> = {
      inv: () => call("inventory_refresh", {}),
      health: async () => setReport((await call<HealthResponse>("health_get", { save: false })).report),
      verdict: () => call("verdict_get", {}),
      opt: () => call("optimizer_scan", {}),
      clean: () => call("clean_scan", {}),
      tune: () => call("tuning_scan", {}),
      maint: () => call("maintenance_get", {}),
    };
    const plan = scanPlanSteps({ win, improve: dashSections.includes("improve") }).map((p) => ({ ...p, fn: fns[p.id] }));
    await runPlan(plan, setSteps);
    setLoaded(true);
    window.dispatchEvent(new Event(SCANNED_EVENT));
  };

  // Rivisto dopo un controllo: niente controllo nuovo, si mostra il voto di adesso.
  useEffect(() => {
    if (scene !== "result" || loaded) return;
    let alive = true;
    call<HealthResponse>("health_get", { device_id: deviceId })
      .then((h) => alive && setReport(h.report))
      .catch(() => {})
      .finally(() => alive && setLoaded(true));
    return () => {
      alive = false;
    };
  }, [scene, loaded, deviceId]);

  // Il saluto passa da solo; il controllo passa al voto quando l'ultimo passo è finito.
  useEffect(() => {
    if (scene === "hello") {
      const t = setTimeout(next, 2800);
      return () => clearTimeout(t);
    }
    if (scene === "scan" && loaded) {
      const t = setTimeout(next, motionOn() ? 700 : 0);
      return () => clearTimeout(t);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scene, loaded]);

  // Il giro del menu: una luce per voce, poi si ferma sull'ultima.
  useEffect(() => {
    if (scene !== "tour") return;
    setStop(0);
    const t = setInterval(() => setStop((k) => (k >= TOUR.length - 1 ? k : k + 1)), 1500);
    return () => clearInterval(t);
  }, [scene]);

  useEffect(() => {
    primary.current?.focus();
  }, [scene]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeTutorial();
      else if (e.key === "ArrowRight" && (scene === "hello" || scene === "result")) next();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scene]);

  const say = tutorialSay(loaded, report);
  const progress = scanProgress(steps);
  const cur = stops[Math.min(stop, stops.length - 1)];

  return createPortal(
    <div className={`tut s-${scene} ${closing ? "closing" : ""}`} data-step={i} role="dialog" aria-modal="true" aria-label="Tutorial di Cobalto" style={{ ["--tc" as string]: SCENE_COLOR[scene], ["--ti" as string]: i }}>
      {scene === "tour" && cur?.rect && (
        <>
          <div className="tut-spot" aria-hidden style={{ width: cur.rect.width + 12, height: cur.rect.height + 12, transform: `translate(${cur.rect.left - 6}px, ${cur.rect.top - 6}px)` }} />
          <div className="tut-bubble" style={{ transform: `translate(${cur.rect.right + 22}px, ${cur.rect.top + cur.rect.height / 2}px)` }}>
            <span key={cur.id}>{cur.word}</span>
          </div>
        </>
      )}
      <div className="tut-aurora" aria-hidden>
        <i />
        <i />
        <i />
      </div>
      {scene === "tour" && cur?.rect && (
        <div className="tut-ping" key={`ping-${cur.id}`} aria-hidden style={{ width: cur.rect.width + 12, height: cur.rect.height + 12, transform: `translate(${cur.rect.left - 6}px, ${cur.rect.top - 6}px)` }} />
      )}
      <div className="tut-stage" aria-hidden>
        <div className="tut-core">
          <span className="tut-sparks">
            {Array.from({ length: 12 }, (_, k) => <i key={k} style={{ "--k": k } as CSSProperties} />)}
          </span>
          <svg className="tut-orbit" viewBox="0 0 100 100">
            <circle className="track" cx="50" cy="50" r="47" pathLength={1} />
            <circle className="arc" cx="50" cy="50" r="47" pathLength={1} style={{ strokeDashoffset: 1 - progress }} transform="rotate(-90 50 50)" />
          </svg>
          <span className="tut-comet" />
          <CobaltoMark className="tut-crystal" mode={scene === "hello" ? "assemble" : scene === "scan" && !loaded ? "beat" : "static"} />
        </div>
      </div>
      <div className="tut-brand" aria-hidden>
        <CobaltoMark mode="static" />
        <b>Cobalto</b>
      </div>
      <div className={`tut-card ${scene === "hello" ? "welcome" : ""} ${leaving ? "out" : ""}`} key={scene}>
        {scene === "hello" && (
          <h2 className="tut-hello">
            <span className="hello">Ciao, sono</span>
            <Wordmark className="huge" />
          </h2>
        )}
        {scene === "ask" && (
          <>
            <Words text="Do un'occhiata al tuo PC?" />
            <p>Meno di un minuto. Guardo e basta: non cambio niente.</p>
          </>
        )}
        {scene === "scan" && (
          <>
            <Words text={loaded ? "Fatto." : "Sto guardando…"} />
            <ScanChecklist steps={steps} />
          </>
        )}
        {scene === "result" && (
          <>
            <Words text={say} />
            <div className={`tut-rings ${loaded && report ? "done" : ""}`}>
              {loaded && report && <span className="tut-wave" aria-hidden />}
              {ringsFrom(report).map((r, k) => (
                <RingMini key={r.id} r={r} busy={!loaded} link={false} count i={k} />
              ))}
            </div>
            <p>In Home ti dico cosa fare, un passo alla volta.</p>
          </>
        )}
        {scene === "tour" && (
          <>
            <Words text="Il resto è qui a sinistra." />
            <p>Quattro voci. Le Impostazioni stanno in fondo.</p>
          </>
        )}
      </div>
      <div className="tut-foot">
        <button className="tut-skip" onClick={close} hidden={last}>
          {scene === "ask" ? "Più tardi" : "Salta"}
        </button>
        <div className="tut-ecg" aria-hidden>
          <svg viewBox={`0 0 ${ECG_W} ${ECG_H}`}>
            <path className="ecg-track" d={ecg.d} pathLength={1} />
            <path className="ecg-live" d={ecg.d} pathLength={1} style={{ strokeDasharray: `${ecg.upTo[i]} 1` }} />
          </svg>
          {ecg.xs.map((x, k) => (
            <span key={k} className={`ecg-node ${k === i ? "on" : ""} ${k < i ? "past" : ""}`} style={{ left: `${(x / ECG_W) * 100}%` }} />
          ))}
        </div>
        <div className="tut-nav">
          {scene === "ask" ? (
            <button ref={primary} className="pill-btn solid" onClick={() => { next(); void runCheck(); }}>
              Controlla
            </button>
          ) : scene === "scan" ? (
            <button ref={primary} className="pill-btn solid" disabled={!loaded} onClick={next}>
              {loaded ? "Avanti" : "Sto controllando…"}
            </button>
          ) : (
            <button ref={primary} className="pill-btn solid" onClick={last ? finish : next}>
              {last ? "Andiamo" : "Avanti"}
            </button>
          )}
        </div>
      </div>
      <span className="sr-only" aria-live="polite">
        Passo {i + 1} di {scenes.length}
      </span>
    </div>,
    document.body,
  );
}
