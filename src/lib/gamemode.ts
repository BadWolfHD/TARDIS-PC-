// Testi della modalità gioco: cosa propone, cosa ha fatto, cosa resta cambiato.
import type { GameModeProc, GameModeStart, GameModeStatus } from "./types";

/** All'apertura si spuntano solo le voci che il nucleo suggerisce (oggi la sincronizzazione). */
export const initialPick = (close: GameModeProc[]): Set<string> => new Set(close.filter((p) => p.suggested).map((p) => p.name));

const andList = (xs: string[]) => (xs.length <= 1 ? xs.join("") : `${xs.slice(0, -1).join(", ")} e ${xs[xs.length - 1]}`);

export function gameModeStarted(r: GameModeStart): { say: string; warn: string | null } {
  const did = [r.closed > 0 && `ho chiuso ${r.closed} ${r.closed === 1 ? "programma" : "programmi"}`, r.power_plan_changed && (r.closed > 0 ? "alzato il piano energetico" : "ho alzato il piano energetico")].filter(Boolean) as string[];
  const say = did.length ? `Modalità gioco attiva: ${did.join(" e ")}.` : "Modalità gioco attiva.";
  const warn = [r.failed.length > 0 && `Non sono riuscito a chiudere: ${r.failed.join(", ")}.`, r.power_plan_error && `Piano energetico non cambiato: ${r.power_plan_error}`].filter(Boolean).join(" ");
  return { say, warn: warn || null };
}

export function gameModeActive(st: GameModeStatus, time: (ms: number) => string): string[] {
  const out = [st.started_ms ? `Attiva dalle ${time(st.started_ms)}.` : "Attiva."];
  if (st.closed.length) out.push(`Ho chiuso ${andList(st.closed)}: non si riaprono da soli.`);
  if (st.power_plan_changed) out.push("Piano energetico alzato: quando termini lo rimetto com'era.");
  return out;
}
