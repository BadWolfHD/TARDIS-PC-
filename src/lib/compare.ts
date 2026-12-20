import type { SessionSummary } from "./types";

/**
 * Confronto fra due sessioni di gioco. Tutto parte da misure reali: una misura che manca in una delle due
 * sessioni non viene confrontata (nessun valore inventato, nessuno zero al suo posto).
 */

/** Sotto questa variazione relativa (in %) due misure di prestazioni si considerano simili. Scelta di progetto: il rumore di misura tra due sessioni è di questo ordine. */
export const SAME_BELOW_PCT = 3;
/** Sotto questa differenza (in °C) due temperature massime si considerano simili. Scelta di progetto. */
export const SAME_BELOW_DEG = 2;

export type CmpState = "better" | "worse" | "same" | "info" | "na";

export interface CmpMetric {
  id: string;
  label: string;
  get: (m: SessionSummary) => number | null;
  digits: number;
  /** true = più alto è meglio; false = più basso è meglio; null = solo informativo. */
  higherBetter: boolean | null;
  /** Misura conteggi o temperature: la soglia «simile» è assoluta, non in percentuale. */
  absSame?: number;
  /** È una delle misure che decidono la frase di sintesi. */
  key?: boolean;
}

export const CMP_METRICS: CmpMetric[] = [
  { id: "avg", label: "FPS medi", get: (m) => m.avg_fps, digits: 0, higherBetter: true, key: true },
  { id: "low1", label: "1% low", get: (m) => m.low1_fps, digits: 0, higherBetter: true, key: true },
  { id: "low01", label: "0,1% low", get: (m) => m.low01_fps ?? null, digits: 0, higherBetter: true, key: true },
  { id: "min", label: "FPS minimi", get: (m) => m.min_fps, digits: 0, higherBetter: true },
  { id: "p99", label: "Frame time p99 (ms)", get: (m) => m.frametime_p99_ms, digits: 1, higherBetter: false, key: true },
  { id: "share", label: "Frame che scattano (%)", get: (m) => (m.fps_available ? m.stutter_share_pct ?? null : null), digits: 2, higherBetter: false, absSame: 0.05, key: true },
  { id: "stut", label: "Scatti", get: (m) => (m.fps_available ? m.stutters : null), digits: 0, higherBetter: false, absSame: 0 },
  { id: "drops", label: "Cali di FPS", get: (m) => (m.fps_available ? m.drops.length : null), digits: 0, higherBetter: false, absSame: 0 },
  { id: "cpu", label: "CPU media %", get: (m) => m.cpu_avg, digits: 0, higherBetter: null },
  { id: "gpu", label: "GPU media %", get: (m) => m.gpu_util_avg, digits: 0, higherBetter: null },
  { id: "ram", label: "RAM media %", get: (m) => m.ram_pct_avg, digits: 0, higherBetter: false, absSame: 2 },
  { id: "tcpu", label: "Temp CPU max °C", get: (m) => m.cpu_temp_max, digits: 0, higherBetter: false, absSame: SAME_BELOW_DEG },
  { id: "tgpu", label: "Temp GPU max °C", get: (m) => m.gpu_temp_max, digits: 0, higherBetter: false, absSame: SAME_BELOW_DEG },
];

export interface CmpRow {
  metric: CmpMetric;
  a: number | null;
  b: number | null;
  /** B meno A. */
  diff: number | null;
  /** Variazione di B rispetto ad A in %, solo se A non è zero. */
  relPct: number | null;
  state: CmpState;
}

export function compareMetric(metric: CmpMetric, a: SessionSummary, b: SessionSummary): CmpRow {
  const va = metric.get(a);
  const vb = metric.get(b);
  if (va == null || vb == null || !Number.isFinite(va) || !Number.isFinite(vb)) return { metric, a: va, b: vb, diff: null, relPct: null, state: "na" };
  const diff = vb - va;
  const relPct = va !== 0 ? (diff / Math.abs(va)) * 100 : null;
  if (metric.higherBetter == null) return { metric, a: va, b: vb, diff, relPct, state: "info" };
  const same = metric.absSame != null ? Math.abs(diff) <= metric.absSame : relPct != null ? Math.abs(relPct) < SAME_BELOW_PCT : diff === 0;
  if (same) return { metric, a: va, b: vb, diff, relPct, state: "same" };
  return { metric, a: va, b: vb, diff, relPct, state: (diff > 0) === metric.higherBetter ? "better" : "worse" };
}

export function compareSessions(a: SessionSummary, b: SessionSummary): CmpRow[] {
  return CMP_METRICS.map((m) => compareMetric(m, a, b));
}

export interface CmpHeadline {
  kind: "ok" | "warn" | "info" | "na";
  text: string;
}

/** La frase in cima al confronto: solo le misure chiave, contate. Mai «migliore» senza misure confrontabili. */
export function headline(rows: CmpRow[]): CmpHeadline {
  const key = rows.filter((r) => r.metric.key && r.state !== "na" && r.state !== "info");
  if (key.length === 0) return { kind: "na", text: "Non ci sono misure di fluidità presenti in entrambe le sessioni: non posso dire quale sia andata meglio." };
  const better = key.filter((r) => r.state === "better").length;
  const worse = key.filter((r) => r.state === "worse").length;
  const same = key.length - better - worse;
  const counts = `(${better} meglio, ${worse} peggio, ${same} simili su ${key.length} misure)`;
  if (better === 0 && worse === 0) return { kind: "info", text: `La sessione B è praticamente uguale ad A ${counts}.` };
  if (worse === 0) return { kind: "ok", text: `La sessione B è andata meglio di A ${counts}.` };
  if (better === 0) return { kind: "warn", text: `La sessione B è andata peggio di A ${counts}.` };
  return { kind: "info", text: `Risultato misto: B è meglio in alcune misure e peggio in altre ${counts}.` };
}

/** Allinea due serie per secondo dall'inizio: i secondi che una sessione non ha restano vuoti, mai zero. */
export function alignBySecond(a: { t: number; v: number | null }[], b: { t: number; v: number | null }[]): { times: number[]; a: (number | null)[]; b: (number | null)[] } {
  const maxT = Math.max(-1, ...a.map((p) => p.t), ...b.map((p) => p.t));
  const times = Array.from({ length: maxT + 1 }, (_, i) => i);
  const index = (s: { t: number; v: number | null }[]) => {
    const m = new Map<number, number | null>();
    for (const p of s) m.set(p.t, p.v);
    return times.map((t) => m.get(t) ?? null);
  };
  return { times, a: index(a), b: index(b) };
}
