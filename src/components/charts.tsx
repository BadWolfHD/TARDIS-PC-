import { useEffect, useMemo, useRef, useState } from "react";
import { time as fmtTime } from "../lib/format";
import { useTween } from "../lib/motion";
import { squarify } from "../lib/treemap";

const nz = (v: number | null | undefined): v is number => v != null && Number.isFinite(v);

/** Linea con area, per riquadri compatti. I valori null creano interruzioni: il dato mancante non è disegnato come zero. */
export function Sparkline({ values, min = 0, max, color = "var(--accent)", height = 36 }: { values: (number | null)[]; min?: number; max?: number; color?: string; height?: number }) {
  const W = 120;
  const present = values.filter(nz);
  if (present.length < 2) return <div className="spark-empty" style={{ height }} />;
  const lo = min;
  const hi = max ?? Math.max(1, ...present);
  const x = (i: number) => (i / Math.max(1, values.length - 1)) * W;
  const y = (v: number) => height - 2 - ((Math.min(hi, Math.max(lo, v)) - lo) / (hi - lo || 1)) * (height - 4);
  let d = "";
  let area = "";
  let seg: [number, number][] = [];
  const flush = () => {
    if (seg.length > 1) {
      d += seg.map((p, i) => `${i ? "L" : "M"}${p[0].toFixed(1)},${p[1].toFixed(1)}`).join("");
      area += `M${seg[0][0].toFixed(1)},${height}` + seg.map((p) => `L${p[0].toFixed(1)},${p[1].toFixed(1)}`).join("") + `L${seg[seg.length - 1][0].toFixed(1)},${height}Z`;
    }
    seg = [];
  };
  values.forEach((v, i) => (nz(v) ? seg.push([x(i), y(v)]) : flush()));
  flush();
  return (
    <svg className="spark" viewBox={`0 0 ${W} ${height}`} preserveAspectRatio="none" width="100%" height={height} aria-hidden>
      <path d={area} fill={color} opacity="0.14" />
      <path d={d} fill="none" stroke={color} strokeWidth="1.6" vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
    </svg>
  );
}

/** Oltre questa durata (circa un giorno e mezzo) l'asse del tempo mostra i giorni, non le ore. */
const LONG_SPAN_MS = 1.3e8;
const fmtDay = (ms: number) => new Date(ms).toLocaleDateString("it-IT", { day: "2-digit", month: "short" });
const fmtDayTime = (ms: number) => new Date(ms).toLocaleString("it-IT", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" });
/** Etichetta dell'asse orizzontale: ora del giorno per le finestre brevi, giorno per quelle lunghe, secondi per le sessioni di gioco. */
export function xLabel(t: number, t0: number, t1: number): string {
  if (t1 > 1e11) return t1 - t0 > LONG_SPAN_MS ? fmtDay(t) : fmtTime(t);
  return t1 - t0 > 1e7 ? t.toFixed(0) : `${Math.round(t)} s`;
}

export interface Series {
  name: string;
  color: string;
  values: (number | null)[];
  fmt?: (v: number) => string;
}
export interface Mark { value: number; label: string; color?: string }

/** Massimo «tondo» per l'asse verticale, diviso in 4 tacche: 2,6 MB → 4 MB (tacche 1-2-3-4 MB) invece di 2,9 MB con tacche da 727 KB.
 *  `bin` = unità binarie (byte, ×1024), come le mostra `bytes()`. */
export function niceTop(span: number, bin = false): number {
  if (!(span > 0) || !Number.isFinite(span)) return 1;
  const base = bin ? 1024 : 1000;
  const unit = bin ? Math.pow(base, Math.max(0, Math.floor(Math.log(span) / Math.log(base)))) : 1;
  const step = span / unit / 4;
  const mag = Math.pow(10, Math.floor(Math.log10(step)));
  const nice = [1, 2, 2.5, 5, 10].map((f) => f * mag).find((v) => v >= step - 1e-9) ?? 10 * mag;
  return nice * 4 * unit;
}

/** Grafico a linee con asse tempo, griglia, linee guida opzionali e tooltip. */
export function LineChart({ times, series, yMin = 0, yMax, yNice = "dec", height = 170, marks = [], yFmt, emptyText = "Nessun dato in questo intervallo." }: { times: number[]; series: Series[]; yMin?: number; yMax?: number; yNice?: "dec" | "bin"; height?: number; marks?: Mark[]; yFmt?: (v: number) => string; emptyText?: string }) {
  const wrap = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(600);
  const [hover, setHover] = useState<number | null>(null);
  useEffect(() => {
    const el = wrap.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setW(Math.max(200, Math.floor(el.getBoundingClientRect().width))));
    ro.observe(el);
    setW(Math.max(200, Math.floor(el.getBoundingClientRect().width)));
    return () => ro.disconnect();
  }, []);
  const padL = 46, padR = 10, padT = 8, padB = 22;
  const all = series.flatMap((s) => s.values.filter(nz));
  const lo = yMin;
  const hi = yMax ?? (all.length ? lo + niceTop(Math.max(...all, ...marks.map((m) => m.value)) * 1.05 - lo, yNice === "bin") : 1);
  const t0 = times[0] ?? 0;
  const t1 = times[times.length - 1] ?? 1;
  const x = (i: number) => padL + (times.length > 1 ? ((times[i] - t0) / (t1 - t0 || 1)) * (w - padL - padR) : 0);
  const y = (v: number) => padT + (1 - (Math.min(hi, Math.max(lo, v)) - lo) / (hi - lo || 1)) * (height - padT - padB);
  const paths = useMemo(
    () =>
      series.map((s) => {
        let d = "";
        let pen = false;
        s.values.forEach((v, i) => {
          if (!nz(v)) {
            pen = false;
            return;
          }
          d += `${pen ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`;
          pen = true;
        });
        return d;
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [series, times, w, hi, lo, height],
  );
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((f) => lo + (hi - lo) * f);
  const fy = yFmt ?? ((v: number) => String(Math.round(v)));
  if (times.length < 2 || all.length === 0) return <div ref={wrap} className="chart"><div className="chart-empty" style={{ height }}>{emptyText}</div></div>;
  const onMove = (e: React.MouseEvent<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const px = e.clientX - r.left;
    let best = 0;
    let bd = Infinity;
    for (let i = 0; i < times.length; i++) {
      const dd = Math.abs(x(i) - px);
      if (dd < bd) {
        bd = dd;
        best = i;
      }
    }
    setHover(best);
  };
  const hx = hover != null ? x(hover) : 0;
  return (
    <div ref={wrap} className="chart">
      <div className="legend">
        {series.map((s) => (
          <span key={s.name}>
            <i style={{ background: s.color }} /> {s.name}
          </span>
        ))}
      </div>
      <svg width={w} height={height} onMouseMove={onMove} onMouseLeave={() => setHover(null)} role="img" aria-label={series.map((s) => s.name).join(", ")}>
        {ticks.map((v, i) => (
          <g key={i}>
            <line x1={padL} x2={w - padR} y1={y(v)} y2={y(v)} className="grid" />
            <text x={padL - 6} y={y(v) + 3} textAnchor="end" className="axis">
              {fy(v)}
            </text>
          </g>
        ))}
        {[0, 0.5, 1].map((f) => {
          const t = t0 + (t1 - t0) * f;
          return (
            <text key={f} x={padL + f * (w - padL - padR)} y={height - 6} textAnchor={f === 0 ? "start" : f === 1 ? "end" : "middle"} className="axis">
              {xLabel(t, t0, t1)}
            </text>
          );
        })}
        {marks.map((m) => (
          <g key={m.label}>
            <line x1={padL} x2={w - padR} y1={y(m.value)} y2={y(m.value)} stroke={m.color ?? "var(--warn)"} strokeDasharray="4 4" opacity="0.7" />
            <text x={w - padR - 2} y={y(m.value) - 3} textAnchor="end" className="axis" fill={m.color ?? "var(--warn)"}>
              {m.label}
            </text>
          </g>
        ))}
        {paths.map((d, i) => (
          <path key={series[i].name} d={d} fill="none" stroke={series[i].color} strokeWidth="1.8" strokeLinejoin="round" strokeLinecap="round" />
        ))}
        {hover != null && (
          <g>
            <line x1={hx} x2={hx} y1={padT} y2={height - padB} stroke="var(--border-strong)" />
            {series.map((s) => (nz(s.values[hover]) ? <circle key={s.name} cx={hx} cy={y(s.values[hover] as number)} r="3.5" fill={s.color} /> : null))}
          </g>
        )}
      </svg>
      {hover != null && (
        <div className="tip" style={{ left: Math.min(hx + 12, w - 170), top: 26 }}>
          <div className="dim">{t1 > 1e11 ? (t1 - t0 > LONG_SPAN_MS ? fmtDayTime(times[hover]) : fmtTime(times[hover])) : `${Math.round(times[hover])} s`}</div>
          {series.map((s) => (
            <div key={s.name}>
              <i style={{ background: s.color }} /> {s.name}: <b>{nz(s.values[hover]) ? (s.fmt ?? fy)(s.values[hover] as number) : "n.d."}</b>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

/** Anello del punteggio 0–100. Con punteggio assente mostra un trattino, non uno zero. */
export function ScoreRing({ value, label, size = 168 }: { value: number | null; label: string; size?: number }) {
  const r = 54;
  const c = 2 * Math.PI * r;
  const v = value ?? 0;
  const shown = useTween(value);
  const color = value == null ? "var(--na)" : value >= 90 ? "var(--ok)" : value >= 75 ? "var(--accent-2)" : value >= 55 ? "var(--warn)" : "var(--crit)";
  return (
    <div className="ring" style={{ width: size, height: size }}>
      <svg viewBox="0 0 128 128" width={size} height={size} role="img" aria-label={value == null ? "Punteggio non disponibile" : `Punteggio ${value} su 100`}>
        <circle cx="64" cy="64" r={r} fill="none" stroke="var(--border)" strokeWidth="9" />
        <circle cx="64" cy="64" r={r} fill="none" stroke={color} strokeWidth="9" strokeLinecap="round" strokeDasharray={`${(v / 100) * c} ${c}`} transform="rotate(-90 64 64)" className="ring-arc" style={{ "--c": c } as React.CSSProperties} />
      </svg>
      <div className="ring-text">
        <div className="ring-num" style={{ color }}>
          {shown ?? "—"}
        </div>
        <div className="ring-label">{label}</div>
      </div>
    </div>
  );
}

/** Mappa a blocchi: l'area di ogni blocco è proporzionale allo spazio realmente occupato. */
export function Treemap({ items, fmt, onOpen }: { items: { id: string; label: string; value: number; sub?: string; dir?: boolean }[]; fmt: (v: number) => string; onOpen?: (id: string) => void }) {
  const W = 100, H = 38;
  const rects = squarify(items, W, H);
  const total = items.reduce((s, i) => s + (i.value > 0 ? i.value : 0), 0);
  if (!rects.length) return <p className="dim sm">Niente da mostrare: la cartella è vuota o non si riesce a leggere.</p>;
  return (
    <div className="treemap" style={{ aspectRatio: `${W} / ${H}` }} role="list" aria-label="Mappa dello spazio occupato">
      {rects.map((r, k) => {
        const big = r.w > 14 && r.h > 9, mid = r.w > 8 && r.h > 6;
        const share = total > 0 ? (r.item.value / total) * 100 : 0;
        const open = r.item.dir && onOpen;
        const style = { left: `${(r.x / W) * 100}%`, top: `${(r.y / H) * 100}%`, width: `${(r.w / W) * 100}%`, height: `${(r.h / H) * 100}%`, "--i": k } as React.CSSProperties;
        const title = `${r.item.label} · ${fmt(r.item.value)} (${share.toFixed(share < 10 ? 1 : 0)}%)${r.item.sub ? ` · ${r.item.sub}` : ""}${open ? " · clic per entrare" : ""}`;
        const body = (<>{mid && <span className="tm-name">{r.item.label}</span>}{big && <span className="tm-size">{fmt(r.item.value)}</span>}</>);
        return open
          ? <button key={r.item.id} role="listitem" className={`tm-cell dir lv${Math.min(4, k)}`} style={style} title={title} onClick={() => onOpen!(r.item.id)}>{body}</button>
          : <div key={r.item.id} role="listitem" className={`tm-cell file lv${Math.min(4, k)}`} style={style} title={title}>{body}</div>;
      })}
    </div>
  );
}

/** Barre orizzontali ordinate (per spazio occupato). */
export function BarList({ items, fmt }: { items: { label: string; value: number; sub?: string }[]; fmt: (v: number) => string }) {
  const max = Math.max(1, ...items.map((i) => i.value));
  return (
    <div className="barlist">
      {items.map((i) => (
        <div key={i.label} className="barlist-row">
          <div className="barlist-label" title={i.label}>
            {i.label}
            {i.sub && <span className="dim sm"> · {i.sub}</span>}
          </div>
          <div className="bar">
            <div className="bar-fill accent" style={{ width: `${(i.value / max) * 100}%` }} />
          </div>
          <div className="barlist-val">{fmt(i.value)}</div>
        </div>
      ))}
    </div>
  );
}
