import { useEffect, useLayoutEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { learnEntry } from "../learn/content";
import { useApp } from "../lib/store";
import type { CheckClass, CheckStatus, Confidence, Sensor } from "../lib/types";
import { DASH } from "../lib/format";
import type { Tone } from "../nav";
import { CopyReportButton } from "./DiagnosticReport";

export type Kind = "ok" | "info" | "warn" | "crit" | "na" | "accent";

export function Badge({ kind = "na", children, title }: { kind?: Kind; children: ReactNode; title?: string }) {
  return (
    <span className={`badge ${kind}`} title={title}>
      {children}
    </span>
  );
}

export function statusKind(s: CheckStatus): Kind {
  return s === "ok" ? "ok" : s === "info" ? "info" : s === "warning" ? "warn" : s === "critical" ? "crit" : "na";
}
export const STATUS_LABEL: Record<CheckStatus, string> = { ok: "Ok", info: "Info", warning: "Attenzione", critical: "Critico", unavailable: "Non disponibile" };
export const CLASS_LABEL: Record<CheckClass, string> = { real: "Problema reale", possible: "Anomalia possibile", unavailable: "Dato non disponibile" };

export function StatusBadge({ status, cls }: { status: CheckStatus; cls?: CheckClass }) {
  const label = status === "ok" || status === "info" || status === "unavailable" ? STATUS_LABEL[status] : cls === "possible" ? "Possibile anomalia" : STATUS_LABEL[status];
  return <Badge kind={statusKind(status)}>{label}</Badge>;
}

export function Btn({ variant = "ghost", busy, small, children, className = "", ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "primary" | "ghost" | "danger"; busy?: boolean; small?: boolean }) {
  return (
    <button {...rest} disabled={rest.disabled || busy} className={`btn ${variant} ${small ? "sm" : ""} ${className}`}>
      {busy && <span className="spinner" aria-hidden />}
      {children}
    </button>
  );
}

export function Card({ title, subtitle, actions, children, className = "", hint, flush }: { title?: ReactNode; subtitle?: ReactNode; actions?: ReactNode; children: ReactNode; className?: string; hint?: string; flush?: boolean }) {
  return (
    <section className={`card ${className}`}>
      {(title || actions) && (
        <header className="card-head">
          <div>
            <h3>
              {title} {hint && <Hint id={hint} />}
            </h3>
            {subtitle && <p className="dim sm">{subtitle}</p>}
          </div>
          {actions && <div className="row">{actions}</div>}
        </header>
      )}
      <div className={flush ? "" : "card-body"}>{children}</div>
    </section>
  );
}

/** Parte secondaria di una pagina, chiusa di default: tutto resta, ma non si legge per forza. */
export function Fold({ title, children }: { title: string; children: ReactNode }) {
  return (
    <details className="fold">
      <summary>{title}</summary>
      <div className="fold-body">{children}</div>
    </details>
  );
}

export function PageHeader({ title, subtitle, actions }: { title: string; subtitle?: ReactNode; actions?: ReactNode }) {
  return (
    <div className="page-head">
      <div>
        <h1>{title}</h1>
        {subtitle && <p className="dim">{subtitle}</p>}
      </div>
      <div className="row">{actions}</div>
    </div>
  );
}

export function Notice({ kind = "info", title, children, fold }: { kind?: "info" | "warn" | "crit" | "ok"; title?: string; children?: ReactNode; fold?: boolean }) {
  // `fold`: spiegazione lunga, chiusa di default dietro il titolo (interfaccia più pulita).
  if (fold && title && children) {
    return (
      <details className={`notice ${kind}`}>
        <summary>{title}</summary>
        <div>{children}</div>
      </details>
    );
  }
  return (
    <div className={`notice ${kind}`} role={kind === "crit" ? "alert" : undefined}>
      {title && <strong>{title}</strong>}
      {children && <div>{children}</div>}
    </div>
  );
}

/** Scelta fra poche opzioni (stile iOS). */
export function Segmented<T extends string>({ options, value, onChange, label }: { options: { id: T; label: string }[]; value: T; onChange: (v: T) => void; label?: string }) {
  return (
    <div className="seg" role="group" aria-label={label}>
      {options.map((o) => (
        <button key={o.id} type="button" aria-pressed={o.id === value} className={o.id === value ? "on" : ""} onClick={() => onChange(o.id)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** Tessera della Home: icona nel colore della sezione, titolo, una riga di spiegazione e, se serve, lo stato. */
export function Tile({ href, icon, title, text, badge, off, tone = "blue", compact }: { href: string; icon: ReactNode; title: string; text: string; badge?: ReactNode; off?: boolean; tone?: Tone; compact?: boolean }) {
  return (
    <a className={`tile ${compact ? "compact" : ""} ${off ? "off" : ""}`} href={href} aria-disabled={off || undefined}>
      <span className={`tile-ic tone-ic t-${tone}`}>{icon}</span>
      <span className="tile-t">
        <strong>{title}</strong>
        <span className="dim sm">{text}</span>
      </span>
      {badge && <span className="tile-badge">{badge}</span>}
    </a>
  );
}

export function Modal({ title, onClose, children, footer, wide, sheet }: { title: string; onClose: () => void; children: ReactNode; footer?: ReactNode; wide?: boolean; /** Pannello che sale dal basso, largo quanto la pagina. */ sheet?: boolean }) {
  const back = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // Con due finestre aperte (un dettaglio sopra «Fammi vedere») Esc chiude solo quella in cima.
    const f = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      const all = document.querySelectorAll(".modal-back");
      if (all[all.length - 1] === back.current) onClose();
    };
    window.addEventListener("keydown", f);
    return () => window.removeEventListener("keydown", f);
  }, [onClose]);
  // Disegnata sul <body>: le schede hanno uno sfondo sfocato che intrappola gli elementi «fixed» dei loro figli.
  return createPortal(
    <div ref={back} className={`modal-back ${sheet ? "sheet-back" : ""}`} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className={`modal ${wide ? "wide" : ""} ${sheet ? "sheet" : ""}`} role="dialog" aria-modal="true" aria-label={title}>
        <header>
          <h3>{title}</h3>
          <button className="icon-btn" onClick={onClose} aria-label="Chiudi">
            ✕
          </button>
        </header>
        <div className="modal-body">{children}</div>
        {footer && <footer>{footer}</footer>}
      </div>
    </div>,
    document.body,
  );
}

/** Pulsantino «?» con spiegazione contestuale tratta da «Spiegazioni». Rispetta l'impostazione «mostra suggerimenti».
 *  Il riquadro è disegnato sul <body> (non può essere coperto dalle schede vicine) e resta dentro lo schermo. */
export function Hint({ id, extra }: { id: string; extra?: string | null }) {
  const { hints } = useApp();
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState<{ top: number; left: number } | null>(null);
  const btn = useRef<HTMLButtonElement>(null);
  const pop = useRef<HTMLSpanElement>(null);
  const e = learnEntry(id);
  useEffect(() => {
    if (!open) return;
    const down = (ev: MouseEvent) => {
      const t = ev.target as Node;
      if (!btn.current?.contains(t) && !pop.current?.contains(t)) setOpen(false);
    };
    const key = (ev: KeyboardEvent) => ev.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", down);
    window.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", down);
      window.removeEventListener("keydown", key);
    };
  }, [open]);
  useLayoutEffect(() => {
    if (!open) {
      setPos(null);
      return;
    }
    const place = () => {
      const r = btn.current?.getBoundingClientRect();
      if (!r) return;
      const w = pop.current?.offsetWidth ?? 300;
      const h = pop.current?.offsetHeight ?? 140;
      const left = Math.min(Math.max(8, r.left - 8), Math.max(8, window.innerWidth - w - 8));
      const below = r.bottom + 8;
      const top = below + h > window.innerHeight - 8 ? Math.max(8, r.top - h - 8) : below;
      setPos({ top, left });
    };
    place();
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => {
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [open]);
  if (!hints || !e) return null;
  return (
    <span className="hint">
      <button ref={btn} className="hint-btn" aria-label={`Spiega: ${e.title}`} aria-expanded={open} onClick={() => setOpen(!open)}>
        ?
      </button>
      {open &&
        createPortal(
          <span ref={pop} className="pop" role="tooltip" style={pos ? { top: pos.top, left: pos.left } : { visibility: "hidden" }}>
            <strong>{e.title}</strong>
            <span>{e.short}</span>
            {extra && <span className="ctx">{extra}</span>}
            <a href={`#/learn/${e.id}`} onClick={() => setOpen(false)}>
              Approfondisci in «Spiegazioni» →
            </a>
          </span>,
          document.body,
        )}
    </span>
  );
}

export function Kv({ k, children, hint, extra }: { k: string; children: ReactNode; hint?: string; extra?: string | null }) {
  return (
    <div className="kv">
      <span className="k">
        {k} {hint && <Hint id={hint} extra={extra} />}
      </span>
      <span className="v">{children}</span>
    </div>
  );
}

export function Na({ why, children }: { why?: string; children?: ReactNode }) {
  return (
    <span className="na-text" title={why}>
      {children ?? "Non disponibile"}
      {why && (
        <>
          <span className="na-sep"> · </span>
          <span className="na-why">{why}</span>
        </>
      )}
    </span>
  );
}

const CONF: Record<Confidence, string> = { high: "alta", medium: "media", low: "bassa" };
export function SensorText({ s, fmt }: { s: Sensor | null | undefined; fmt: (v: number | null) => string }) {
  if (!s || s.value == null) return <Na why={s?.note ?? undefined} />;
  return (
    <span title={[s.source ? `Fonte: ${s.source}` : "", s.note ?? ""].filter(Boolean).join(" — ")}>
      {fmt(s.value)}
      {s.confidence && s.confidence !== "high" && <Badge kind={s.confidence === "low" ? "warn" : "info"} title={s.note ?? undefined}>affidabilità {CONF[s.confidence]}</Badge>}
    </span>
  );
}

export function Stat({ label, value, sub, hint, extra, children }: { label: string; value: ReactNode; sub?: ReactNode; hint?: string; extra?: string | null; children?: ReactNode }) {
  return (
    <div className="stat">
      <div className="stat-label">
        {label} {hint && <Hint id={hint} extra={extra} />}
      </div>
      <div className="stat-value">{value}</div>
      {sub && <div className="stat-sub dim">{sub}</div>}
      {children}
    </div>
  );
}

export function Bar({ value, max = 100, kind = "accent" }: { value: number | null; max?: number; kind?: Kind }) {
  const p = value == null || max <= 0 ? 0 : Math.max(0, Math.min(100, (value / max) * 100));
  return (
    <div className="bar" role="meter" aria-valuenow={value ?? undefined} aria-valuemin={0} aria-valuemax={max}>
      <div className={`bar-fill ${kind}`} style={{ width: `${p}%` }} />
    </div>
  );
}

export function Empty({ title, children, action, icon }: { title: string; children?: ReactNode; action?: ReactNode; icon?: ReactNode }) {
  return (
    <div className={`empty ${icon ? "with-ic" : ""}`}>
      {icon && <span className="empty-ic" aria-hidden>{icon}</span>}
      <strong>{title}</strong>
      {children && <p className="dim">{children}</p>}
      {action}
    </div>
  );
}

export function Loading({ label = "Caricamento…" }: { label?: string }) {
  return (
    <div className="loading">
      <span className="spinner big" aria-hidden /> {label}
    </div>
  );
}

export function ErrorBox({ error, onRetry }: { error: string; onRetry?: () => void }) {
  return (
    <Notice kind="crit" title="Qualcosa non ha funzionato">
      <p>{error}</p>
      <div className="row">
        {onRetry && (
          <Btn small onClick={onRetry}>
            Riprova
          </Btn>
        )}
        <CopyReportButton />
      </div>
    </Notice>
  );
}

export function Tabs<T extends string>({ tabs, value, onChange }: { tabs: { id: T; label: string }[]; value: T; onChange: (v: T) => void }) {
  return (
    <div className="tabs" role="tablist">
      {tabs.map((t) => (
        <button key={t.id} role="tab" aria-selected={t.id === value} className={t.id === value ? "active" : ""} onClick={() => onChange(t.id)}>
          {t.label}
        </button>
      ))}
    </div>
  );
}

/** Banner per le pagine che agiscono sul PC: disponibili solo per il PC su cui gira l'app. */
export function LocalOnly() {
  const { device } = useApp();
  return (
    <Notice kind="info" title="Disponibile solo sul PC locale">
      «{device?.name ?? "Questo dispositivo"}» è un PC importato da un pacchetto: i suoi dati sono in sola lettura. Per analizzare, misurare o modificare un PC, apri Cobalto su quel computer.
    </Notice>
  );
}

export function Toasts() {
  const { toasts, dismissToast } = useApp();
  return (
    <div className="toasts" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast ${t.kind}`} onClick={() => dismissToast(t.id)}>
          {t.text}
        </div>
      ))}
    </div>
  );
}

export const PROC_CLASS: Record<string, string> = { system: "Windows", security: "Sicurezza", driver: "Driver / hardware", browser: "Browser", launcher: "Launcher di giochi", communication: "Comunicazione", overlay: "Overlay / registrazione", sync: "Sincronizzazione", peripheral: "Periferiche / RGB", game: "Gioco", cobalto: "Cobalto", other: "Applicazione" };

export const orDash = (v: ReactNode | null | undefined): ReactNode => (v == null || v === "" ? DASH : v);
