// Indicatore in gioco: finestrella trasparente sempre in primo piano, che il mouse attraversa.
// Legge solo (dati dal vivo, registrazione, angolo scelto): niente pulsanti, niente animazioni.
import { useEffect, useState } from "react";
import { CobaltoMark } from "../components/Logo";
import { call, onSample } from "../lib/api";
import { overlayView } from "../lib/overlay";
import { lsGet } from "../lib/store";
import type { LiveSample, RecorderStatus } from "../lib/types";

type Corner = "tl" | "tr" | "bl" | "br";
const CORNERS: readonly string[] = ["tl", "tr", "bl", "br"];

export default function Overlay() {
  const [sample, setSample] = useState<LiveSample | null>(null);
  const [rec, setRec] = useState<RecorderStatus | null>(null);
  const [corner, setCorner] = useState<Corner>("tr");

  useEffect(() => {
    const root = document.documentElement;
    root.classList.add("overlay-mode");
    root.dataset.accent = lsGet("cobalto.accent") ?? "cobalto";
    return onSample(setSample);
  }, []);
  useEffect(() => {
    let alive = true;
    const tick = async () => {
      try {
        const r = await call<RecorderStatus>("session_status");
        if (alive) setRec(r);
      } catch {
        /* nessuna registrazione leggibile: si mostrano solo i valori dal vivo */
      }
    };
    // L'angolo si cambia dalle Impostazioni senza avviso: si rilegge ogni tanto.
    const place = async () => {
      try {
        const st = await call<{ corner: string }>("overlay_status");
        if (alive && CORNERS.includes(st.corner)) setCorner(st.corner as Corner);
      } catch {
        /* resta l'angolo di prima */
      }
    };
    void tick();
    void place();
    const a = setInterval(() => void tick(), 1500);
    const b = setInterval(() => void place(), 3000);
    return () => {
      alive = false;
      clearInterval(a);
      clearInterval(b);
    };
  }, []);

  const v = overlayView(sample, rec);
  return (
    <div className={`ovl c-${corner}`}>
      <div className="ovl-card">
        <div className="ovl-head">
          <CobaltoMark className="ovl-mark" />
          <span>{v.title}</span>
        </div>
        {v.fps != null && (
          <div className="ovl-fps">
            <b>{v.fps}</b>
            <span>FPS</span>
          </div>
        )}
        {v.rows.length > 0 ? (
          <dl className="ovl-rows">
            {v.rows.map((r) => (
              <div key={r.k} className={r.hot ? "hot" : undefined}>
                <dt>{r.label}</dt>
                <dd>
                  {r.value}
                  {r.extra && <span>{r.extra}</span>}
                </dd>
              </div>
            ))}
          </dl>
        ) : (
          <p className="ovl-wait">In attesa dei dati…</p>
        )}
      </div>
    </div>
  );
}
