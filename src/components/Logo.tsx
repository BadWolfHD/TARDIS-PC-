import { useId } from "react";

/**
 * Il simbolo di Cobalto come SVG in linea: un cristallo a tre facce con la linea del battito.
 * Le facce e la linea sono elementi separati, così si possono animare (solo CSS, vedi «Animazioni» in Impostazioni).
 *  - static: fermo
 *  - assemble: le tre facce si compongono e poi la linea si disegna (apertura del tutorial, avvio)
 *  - beat: la linea si disegna una volta sola
 */
export type MarkMode = "static" | "assemble" | "beat";

export function CobaltoMark({ className = "", mode = "static", title }: { className?: string; mode?: MarkMode; title?: string }) {
  const id = useId().replace(/[^a-zA-Z0-9]/g, "");
  return (
    <svg className={`cmark ${mode} ${className}`.trim()} viewBox="0 0 64 64" role={title ? "img" : undefined} aria-label={title} aria-hidden={title ? undefined : true}>
      <defs>
        <linearGradient id={`${id}t`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#7dd3fc" />
          <stop offset="1" stopColor="#3b82f6" />
        </linearGradient>
        <linearGradient id={`${id}l`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#2563eb" />
          <stop offset="1" stopColor="#1e3a8a" />
        </linearGradient>
        <linearGradient id={`${id}r`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#1d4ed8" />
          <stop offset="1" stopColor="#172554" />
        </linearGradient>
      </defs>
      <polygon className="f f-top" points="32,4 56,18 32,32 8,18" fill={`url(#${id}t)`} />
      <polygon className="f f-left" points="8,18 32,32 32,60 8,46" fill={`url(#${id}l)`} />
      <polygon className="f f-right" points="56,18 32,32 32,60 56,46" fill={`url(#${id}r)`} />
      <polyline className="pulse" pathLength={1} points="13,42 22,42 27,34 33,50 38,38 42,42 51,42" fill="none" stroke="#e0f2fe" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

/**
 * La scritta «Cobalto». Con split le lettere salgono una dopo l'altra (solo con animazioni vivaci);
 * il testo resta una parola sola per chi usa uno screen reader.
 */
export function Wordmark({ className = "", text = "Cobalto", split = true }: { className?: string; text?: string; split?: boolean }) {
  if (!split) return <span className={`wm ${className}`.trim()}>{text}</span>;
  return (
    <span className={`wm split ${className}`.trim()} role="text" aria-label={text}>
      {[...text].map((ch, i) => (
        <span className="ch" key={i} aria-hidden style={{ ["--i" as string]: i }}>
          <i>{ch}</i>
        </span>
      ))}
    </span>
  );
}

/** La firma in fondo alla Home: il nome grande, e una frase vera sulla riservatezza. */
export function BrandSignature() {
  return (
    <footer className="brand-sign" aria-label="Cobalto">
      <CobaltoMark className="sign-mark" mode="beat" />
      <Wordmark split={false} className="giant" />
      <p>Tutto resta su questo PC. Nulla viene inviato a nessuno.</p>
    </footer>
  );
}
