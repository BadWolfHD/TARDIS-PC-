// Cosa mostra l'indicatore in gioco: pochi numeri, leggibili sopra il gioco.
import type { LiveSample, RecorderStatus } from "./types";

export interface OverlayRow { k: "cpu" | "gpu" | "ram"; label: string; value: string; extra: string | null; hot: boolean }
export interface OverlayView { title: string; fps: number | null; rows: OverlayRow[] }

// Sopra queste soglie il valore si colora: non è un allarme, solo «guarda qui».
const CPU_HOT = 90;
const GPU_HOT = 85;

const pctTxt = (n: number) => `${Math.round(n)}%`;
const tempTxt = (n: number | null) => (n == null ? null : `${Math.round(n)} °C`);

export function overlayView(s: LiveSample | null, rec: RecorderStatus | null): OverlayView {
  const playing = rec?.active ? rec : null;
  const title = playing?.game || "Cobalto";
  const fps = playing?.last_fps != null ? Math.round(playing.last_fps) : null;
  if (!s) return { title, fps, rows: [] };
  const rows: OverlayRow[] = [];
  const ct = s.cpu_temp_c.value;
  rows.push({ k: "cpu", label: "CPU", value: pctTxt(s.cpu_pct), extra: tempTxt(ct), hot: ct != null && ct >= CPU_HOT });
  // La scheda che lavora: quella con la percentuale letta e più memoria (la dedicata, non l'integrata).
  const g = s.gpus.filter((x) => x.util_pct != null).sort((a, b) => (b.mem_total_mb ?? 0) - (a.mem_total_mb ?? 0))[0];
  if (g) rows.push({ k: "gpu", label: "GPU", value: pctTxt(g.util_pct!), extra: tempTxt(g.temp_c), hot: g.temp_c != null && g.temp_c >= GPU_HOT });
  if (s.mem_total_mb > 0) rows.push({ k: "ram", label: "RAM", value: pctTxt((s.mem_used_mb / s.mem_total_mb) * 100), extra: null, hot: false });
  return { title, fps, rows };
}
