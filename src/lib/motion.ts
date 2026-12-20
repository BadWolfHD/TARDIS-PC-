import { useEffect, useRef, useState } from "react";

/** Le animazioni vivaci sono accese solo se l'utente non ha scelto «Sobrie» e Windows non chiede di ridurle. */
export function motionOn(): boolean {
  if (typeof document === "undefined" || typeof window === "undefined") return false;
  if (document.documentElement.dataset.anim !== "vivid") return false;
  return !window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
}

/** Valore a metà strada tra `from` e `to` (t da 0 a 1), arrotondato: il numero mostrato è sempre un intero vero tra i due. */
export function tweenAt(from: number, to: number, t: number): number {
  const k = Math.min(1, Math.max(0, t));
  const e = 1 - Math.pow(1 - k, 3);
  return k >= 1 ? to : Math.round(from + (to - from) * e);
}

/**
 * Fa scorrere un numero dal valore di prima a quello nuovo, solo quando il valore cambia davvero (dopo un controllo o un intervento).
 * Alla prima comparsa mostra subito il valore misurato. Un clic o Esc porta subito al valore finale. Con animazioni sobrie o ridotte non anima.
 */
export function useTween(target: number | null, ms = 750): number | null {
  const [shown, setShown] = useState<number | null>(target);
  const prev = useRef<number | null>(target);
  const cur = useRef<number | null>(target);
  cur.current = shown;
  useEffect(() => {
    const from = prev.current;
    prev.current = target;
    if (target == null || from == null || from === target || !motionOn()) { setShown(target); return; }
    const start = performance.now();
    const base = cur.current ?? from;
    let raf = 0;
    const finish = () => { cancelAnimationFrame(raf); setShown(target); off(); };
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") finish(); };
    const off = () => { window.removeEventListener("pointerdown", finish); window.removeEventListener("keydown", onKey); };
    window.addEventListener("pointerdown", finish, { once: true });
    window.addEventListener("keydown", onKey);
    const step = (now: number) => {
      const t = (now - start) / ms;
      setShown(tweenAt(base, target, t));
      if (t < 1) raf = requestAnimationFrame(step); else off();
    };
    raf = requestAnimationFrame(step);
    return () => { cancelAnimationFrame(raf); off(); };
  }, [target, ms]);
  return shown;
}

/** Esc salta le animazioni in corso (CSS): le disattiva per un attimo. Da chiamare una volta all'avvio. */
export function installMotionSkip(): void {
  if (typeof window === "undefined") return;
  window.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") return;
    const root = document.documentElement;
    root.dataset.motion = "skip";
    window.setTimeout(() => { delete root.dataset.motion; }, 400);
  });
}

export const sleep = (ms: number) => new Promise<void>((r) => window.setTimeout(r, ms));
