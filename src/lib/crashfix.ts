import type { CrashReport } from "./types";

/** «id:ms,id:ms» → mappa dei passi segnati come fatti, con la data. Ignora ciò che non torna. */
export function parseDone(v: string | undefined | null): Record<string, number> {
  const out: Record<string, number> = {};
  for (const it of (v ?? "").split(",")) {
    const [id, ms] = it.split(":");
    const n = Number(ms);
    if (id && Number.isFinite(n) && n > 0) out[id] = n;
  }
  return out;
}

export function serializeDone(m: Record<string, number>): string {
  return Object.entries(m).map(([id, ms]) => `${id}:${Math.round(ms)}`).join(",");
}

export interface SinceStep {
  since: number;
  count: number;
  days: number;
  /** "early" = troppo presto per dire; "quiet" = nessun arresto da allora; "again" = continuano. */
  state: "early" | "quiet" | "again";
}

/** Gli arresti avvenuti dopo l'ultimo passo segnato. Non dice «risolto»: dice solo cosa è successo da allora. */
export function sinceLastStep(r: Pick<CrashReport, "bugchecks" | "power_losses" | "display_resets">, done: Record<string, number>, now: number): SinceStep | null {
  const since = Math.max(0, ...Object.values(done));
  if (since <= 0) return null;
  const events = [...r.bugchecks.map((b) => b.ms ?? 0), ...r.power_losses, ...r.display_resets].filter((ms) => ms > 0);
  const count = events.filter((ms) => ms > since).length;
  const days = Math.max(0, Math.floor((now - since) / 86400000));
  return { since, count, days, state: count > 0 ? "again" : days < 7 ? "early" : "quiet" };
}
