// «Questo mese»: interventi fatti e spazio liberato, solo da dati veri.
// Lo spazio liberato lo restituiscono le pulizie (`freed_bytes`); il nucleo non lo conserva in forma leggibile,
// quindi l'interfaccia lo annota qui da questa versione in poi.
import type { OptHistoryRow } from "./types";

export interface KV { get(k: string): string | null; set(k: string, v: string): void }

const KEY = "cobalto.freed";
/** Comandi che restituiscono lo spazio liberato. */
export const FREED_CMDS = ["clean_run", "clean_game_run", "optimizer_apply", "lol_clean_logs"];
const MAX = 500;

const browserKV: KV = {
  get: (k) => {
    try {
      return localStorage.getItem(k);
    } catch {
      return null;
    }
  },
  set: (k, v) => {
    try {
      localStorage.setItem(k, v);
    } catch {
      /* nessuna memoria disponibile */
    }
  },
};

type Entry = { ts: number; bytes: number };

function read(kv: KV): Entry[] {
  try {
    const v = JSON.parse(kv.get(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((e): e is Entry => e && typeof e.ts === "number" && typeof e.bytes === "number" && e.bytes > 0) : [];
  } catch {
    return [];
  }
}

/** Annota lo spazio liberato da una chiamata riuscita, se è una pulizia e ha liberato qualcosa. */
export function recordFreed(cmd: string, result: unknown, now: number = Date.now(), kv: KV = browserKV): void {
  if (!FREED_CMDS.includes(cmd) || !result || typeof result !== "object") return;
  const bytes = (result as { freed_bytes?: unknown }).freed_bytes;
  if (typeof bytes !== "number" || !Number.isFinite(bytes) || bytes <= 0) return;
  const list = read(kv);
  list.push({ ts: now, bytes });
  kv.set(KEY, JSON.stringify(list.slice(-MAX)));
}

export function freedSince(sinceMs: number, kv: KV = browserKV): number {
  return read(kv).filter((e) => e.ts >= sinceMs).reduce((n, e) => n + e.bytes, 0);
}

function monthStart(now: number): number {
  const d = new Date(now);
  return new Date(d.getFullYear(), d.getMonth(), 1).getTime();
}

/** Interventi applicati e spazio liberato nel mese di `now`. `since` è quando si è iniziato a contare lo spazio, se è dentro il mese. */
export function monthStats(history: OptHistoryRow[], now: number = Date.now(), kv: KV = browserKV): { applied: number; freed: number; since: number | null } {
  const start = monthStart(now);
  const applied = history.filter((r) => r.ts >= start && r.ts <= now && r.status === "applicata" && r.action_id !== "close_process").length;
  const all = read(kv);
  const first = all.length ? Math.min(...all.map((e) => e.ts)) : null;
  return { applied, freed: freedSince(start, kv), since: first != null && first > start ? first : null };
}
