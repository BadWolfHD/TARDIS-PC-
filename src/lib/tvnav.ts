import { useEffect, useRef } from "react";
import { NAV } from "../nav";
import { pickNext, type Dir } from "./spatial";

/** Dove porta «Esc»: un livello indietro (da una sotto-pagina alla sua pagina a riquadri, da lì alla Home). `null` sulla Home. */
export function backTarget(page: string, param: string): string | null {
  if (page === "dashboard") return null;
  if (page === "games" && param) return "#/games";
  // Nella barra laterale «Prestazioni di gioco» sta fra i Giochi: Esc torna lì, come il link in alto.
  if (page === "gaming") return "#/games";
  const nav = NAV.find((n) => n.id === page);
  if (nav && nav.tab !== nav.id) return `#/${nav.tab}`;
  return "#/dashboard";
}

const FOCUSABLE = 'a[href], button:not([disabled]), summary, [tabindex]:not([tabindex="-1"])';
const DIRS: Record<string, Dir> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };
/** Elementi che «si sollevano» e seguono il puntatore, come sull'Apple TV. */
const FX = ".poster:not(.add), .tile, .verdict-strip, .hero, .game-hero";

function visible(el: HTMLElement): boolean {
  if (el.closest("[hidden], [aria-hidden='true'], [aria-disabled='true'], .sr-only")) return false;
  const r = el.getBoundingClientRect();
  if (r.width < 2 || r.height < 2) return false;
  const cs = getComputedStyle(el);
  return cs.visibility !== "hidden" && cs.display !== "none";
}

function focusables(): HTMLElement[] {
  const root = document.querySelector(".app");
  return root ? Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(visible) : [];
}

const typing = (t: EventTarget | null) => {
  const el = t as HTMLElement | null;
  return !!el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName));
};

/** Tastiera «a telecomando» (frecce = sposta il focus, Invio = apre, Esc = indietro, ? = aiuto) ed effetto di profondità sotto il mouse.
 *  Non fa nulla mentre si scrive in un campo o c'è una finestra aperta: quelle gestiscono i propri tasti. */
export function useTvNav(opts: { page: string; param: string; onHelp: () => void }) {
  const ref = useRef(opts);
  ref.current = opts;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || typing(e.target)) return;
      const blocked = !!document.querySelector('[role="dialog"], .pop');
      if (e.key === "?") {
        if (!blocked) {
          e.preventDefault();
          ref.current.onHelp();
        }
        return;
      }
      if (blocked) return;
      if (e.key === "Escape") {
        const to = backTarget(ref.current.page, ref.current.param);
        if (to) {
          e.preventDefault();
          window.location.hash = to;
        }
        return;
      }
      const dir = DIRS[e.key];
      if (!dir || e.shiftKey) return;
      const list = focusables();
      const active = document.activeElement as HTMLElement | null;
      const cur = active && active !== document.body ? list.find((el) => el === active || el.contains(active)) : undefined;
      if (!cur) {
        // Nulla in focus: sinistra/destra portano sul primo elemento della pagina; su/giù continuano a scorrere.
        if (dir === "left" || dir === "right") {
          const first = list.find((el) => el.closest(".main"));
          if (first) {
            e.preventDefault();
            first.focus();
          }
        }
        return;
      }
      const boxes = list.map((el) => el.getBoundingClientRect());
      const i = pickNext(cur.getBoundingClientRect(), boxes, dir);
      if (i < 0) return;
      e.preventDefault();
      const next = list[i];
      next.focus({ preventScroll: true });
      const calm = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
      next.scrollIntoView({ block: "nearest", inline: "nearest", behavior: calm ? "auto" : "smooth" });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // Effetto di profondità: il puntatore imposta due variabili (-1…1) sull'elemento sotto di sé; il CSS fa il resto.
  useEffect(() => {
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;
    let cur: HTMLElement | null = null;
    let raf = 0;
    const reset = () => {
      if (cur) {
        cur.style.removeProperty("--px");
        cur.style.removeProperty("--py");
        cur = null;
      }
    };
    const move = (e: PointerEvent) => {
      if (e.pointerType !== "mouse") return;
      const el = (e.target as Element | null)?.closest?.(FX) as HTMLElement | null;
      if (el !== cur) reset();
      cur = el;
      if (!el) return;
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => {
        const r = el.getBoundingClientRect();
        el.style.setProperty("--px", (((e.clientX - r.left) / r.width) * 2 - 1).toFixed(3));
        el.style.setProperty("--py", (((e.clientY - r.top) / r.height) * 2 - 1).toFixed(3));
      });
    };
    document.addEventListener("pointermove", move, { passive: true });
    document.documentElement.addEventListener("pointerleave", reset);
    return () => {
      cancelAnimationFrame(raf);
      document.removeEventListener("pointermove", move);
      document.documentElement.removeEventListener("pointerleave", reset);
      reset();
    };
  }, []);
}
