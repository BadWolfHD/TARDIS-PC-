import { useEffect, useMemo, useRef, useState } from "react";
import { time as fmtTime } from "../lib/format";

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

export interface Series {
  name: string;
  color: string;
  values: (number | null)[];
  fmt?: (v: number) => string;
}
export interface Mark { value: number; label: string; color?: string }

/** Grafico a linee con asse tempo, griglia, linee guida opzionali e tooltip. */
export function LineChart({ times, series, yMin = 0, yMax, height = 170, marks = [], yFmt, emptyText = "Nessun dato in questo intervallo." }: { times: number[]; series: Series[]; yMin?: number; yMax?: number; height?: number; marks?: Mark[]; yFmt?: (v: number) => string; emptyText?: string }) {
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
  });
  const padL = 46, padR = 10, padT = 8, padB = 22;
  const all = series.flatMap((s) => s.values.filter(nz));
  const hi = yMax ?? (all.length ? Math.max(...all, ...marks.map((m) => m.value)) * 1.1 : 1);
  const lo = yMin;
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
              {t1 - t0 > 1e7 ? t.toFixed(0) : t1 > 1e11 ? fmtTime(t) : `${Math.round(t)} s`}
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
          <div className="dim">{t1 > 1e11 ? fmtTime(times[hover]) : `${Math.round(times[hover])} s`}</div>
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
  const color = value == null ? "var(--na)" : value >= 90 ? "var(--ok)" : value >= 75 ? "var(--accent-2)" : value >= 55 ? "var(--warn)" : "var(--crit)";
  return (
    <div className="ring" style={{ width: size, height: size }}>
      <svg viewBox="0 0 128 128" width={size} height={size} role="img" aria-label={value == null ? "Punteggio non disponibile" : `Punteggio ${value} su 100`}>
        <circle cx="64" cy="64" r={r} fill="none" stroke="var(--border)" strokeWidth="9" />
        <circle cx="64" cy="64" r={r} fill="none" stroke={color} strokeWidth="9" strokeLinecap="round" strokeDasharray={`${(v / 100) * c} ${c}`} transform="rotate(-90 64 64)" className="ring-arc" />
      </svg>
      <div className="ring-text">
        <div className="ring-num" style={{ color }}>
          {value ?? "—"}
        </div>
        <div className="ring-label">{label}</div>
      </div>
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
