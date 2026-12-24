import { useEffect, useState, type CSSProperties, type ReactNode } from "react";
import { motionOn, useTween } from "../lib/motion";

/** Un numero che sale da zero al valore vero (subito intero con le animazioni sobrie). */
export function CountUp({ value, fmt, ms = 1100 }: { value: number; fmt: (n: number) => string; ms?: number }) {
  const [target, setTarget] = useState(() => (motionOn() ? 0 : value));
  useEffect(() => setTarget(value), [value]);
  const shown = useTween(target, ms);
  return <span className="count-up" aria-label={fmt(value)}><span aria-hidden>{fmt(shown ?? value)}</span></span>;
}

/** Il momento «fatto»: una spunta che si disegna, qualche scintilla, e il risultato in grande. */
export function DoneBurst({ title, children }: { title: ReactNode; children?: ReactNode }) {
  return (
    <div className="done-burst" role="status">
      <div className="db-art" aria-hidden>
        <span className="db-sparks">
          {Array.from({ length: 8 }, (_, k) => <i key={k} style={{ "--k": k } as CSSProperties} />)}
        </span>
        <svg viewBox="0 0 64 64">
          <circle className="db-c" cx="32" cy="32" r="28" pathLength={1} />
          <path className="db-t" d="M20 33.5l8 8 16-17" pathLength={1} />
        </svg>
      </div>
      <div className="db-text">
        <strong className="db-title">{title}</strong>
        {children && <p className="dim">{children}</p>}
      </div>
    </div>
  );
}
