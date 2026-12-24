// Testi delle funzioni che lavorano «dietro»: controllo settimanale, icona, avvisi.
import type { AutoCheckLast } from "./types";

export const WEEKDAYS: { value: number; label: string }[] = [
  { value: 1, label: "Lunedì" },
  { value: 2, label: "Martedì" },
  { value: 3, label: "Mercoledì" },
  { value: 4, label: "Giovedì" },
  { value: 5, label: "Venerdì" },
  { value: 6, label: "Sabato" },
  { value: 0, label: "Domenica" },
];

// Sotto mezzo GB la pulizia non conta tra le cose da guardare (come nel nucleo): non si cita.
const FREEABLE_MIN = 0.5e9;

/** «todo» non è il numero della Home: per questo si scrive «da guardare», non «da sistemare». */
export function autoCheckSummary(last: AutoCheckLast | null, fmtBytes: (n: number) => string, when: (ts: number) => string): string {
  if (!last) return "Non l'ho ancora fatto.";
  const parts = [`Ultimo: ${when(last.ts)}`];
  if (last.total != null) parts.push(`voto ${last.total}`);
  parts.push(last.todo === 0 ? "niente da guardare" : last.todo === 1 ? "1 cosa da guardare" : `${last.todo} cose da guardare`);
  if (last.freeable_bytes != null && last.freeable_bytes >= FREEABLE_MIN) parts.push(`${fmtBytes(last.freeable_bytes)} da liberare`);
  return parts.join(" · ");
}
