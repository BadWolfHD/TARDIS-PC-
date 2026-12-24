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

type Entry = { ts: number; bytes: number; cmd?: string };

function read(kv: KV): Entry[] {
  try {
    const v = JSON.parse(kv.get(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((e): e is Entry => e && typeof e.ts === "number" && typeof e.bytes === "number" && e.bytes > 0 && (e.cmd === undefined || typeof e.cmd === "string")) : [];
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
  list.push({ ts: now, bytes, cmd });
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

// «Cosa ho fatto per te»: interventi del registro operazioni e pulizie annotate qui, giorno per giorno.
export type DoneKind = "clean" | "applied" | "restored" | "failed";
export interface DoneItem { ts: number; kind: DoneKind; title: string; bytes?: number }
export interface DoneDay { label: string; items: DoneItem[] }

const CLEAN_TITLE: Record<string, string> = {
  clean_run: "Pulizia profonda di Windows",
  clean_game_run: "Pulizia di un gioco",
  lol_clean_logs: "Pulizia dei log di League of Legends",
  optimizer_apply: "Intervento di Ottimizzazione",
};
const DAY = 864e5;
/** Lo spazio annotato da un intervento appartiene alla riga del registro scritta nello stesso momento. */
const MATCH_MS = 120_000;

const kindOf = (status: string): DoneKind => (status === "fallita" ? "failed" : status.startsWith("ripristin") ? "restored" : "applied");
const dayKey = (ts: number) => new Date(ts).toDateString();

function dayLabel(ts: number, now: number): string {
  if (dayKey(ts) === dayKey(now)) return "Oggi";
  const y = new Date(now);
  y.setDate(y.getDate() - 1);
  if (dayKey(ts) === y.toDateString()) return "Ieri";
  return new Date(ts).toLocaleDateString("it-IT", { weekday: "long", day: "numeric", month: "long" });
}

export function doneTimeline(history: OptHistoryRow[], now: number = Date.now(), kv: KV = browserKV): DoneDay[] {
  const from = now - 60 * DAY;
  const items: DoneItem[] = history.filter((r) => r.ts >= from && r.ts <= now).map((r) => ({ ts: r.ts, kind: kindOf(r.status), title: r.title }));
  for (const e of read(kv).filter((x) => x.ts >= from && x.ts <= now)) {
    if (e.cmd === "optimizer_apply") {
      const row = items.filter((i) => i.kind === "applied" && i.bytes == null && Math.abs(i.ts - e.ts) <= MATCH_MS).sort((a, b) => Math.abs(a.ts - e.ts) - Math.abs(b.ts - e.ts))[0];
      if (row) {
        row.bytes = e.bytes;
        continue;
      }
    }
    items.push({ ts: e.ts, kind: "clean", title: (e.cmd && CLEAN_TITLE[e.cmd]) || "Pulizia", bytes: e.bytes });
  }
  items.sort((a, b) => b.ts - a.ts);
  const days: DoneDay[] = [];
  for (const it of items.slice(0, 100)) {
    const label = dayLabel(it.ts, now);
    const last = days[days.length - 1];
    if (last && last.label === label) last.items.push(it);
    else days.push({ label, items: [it] });
  }
  return days;
}
