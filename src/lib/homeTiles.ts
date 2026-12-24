// Dati dei riquadri della Home sotto il riquadro principale: Il tuo PC, Dischi, Giochi, Controllo settimanale.
// Solo dati già letti dal nucleo; un valore che manca resta null e il riquadro dice cosa fare, mai uno zero.
import { ago } from "./format";
import { WEEKDAYS } from "./background";
import type { AutoCheckInfo, GpuInfo, Inventory, Volume } from "./types";

const GB = 1024 ** 3;

/** Toglie marchi registrati e parole che non aiutano a riconoscere il pezzo. */
function clean(name: string): string {
  return name.replace(/\((R|TM|C)\)/gi, "").replace(/\s+/g, " ").trim();
}

export function shortCpu(name: string): string {
  return clean(name)
    .replace(/^\d+(st|nd|rd|th) Gen /i, "")
    .replace(/ with Radeon.*$/i, "")
    .replace(/ @ .*$/, "")
    .replace(/ \d+-Core Processor$/i, "")
    .replace(/ (CPU|Processor)$/i, "")
    .trim();
}

export function shortGpu(name: string): string {
  return clean(name);
}

const FAKE_GPU = /basic (display|render)|remote display|virtual|parsec|meta(?:ns)? display/i;

/** La dedicata con più memoria; se non ce ne sono, la prima vera (anche integrata). */
function pickGpu(gpus: GpuInfo[]): GpuInfo | null {
  const real = gpus.filter((g) => g.name.trim() && !FAKE_GPU.test(g.name));
  const dedicated = real.filter((g) => g.is_integrated === false);
  const pool = dedicated.length ? dedicated : real;
  return pool.reduce<GpuInfo | null>((a, b) => (!a || (b.vram_bytes ?? 0) > (a.vram_bytes ?? 0) ? b : a), null);
}

export function uptime(bootMs: number | null | undefined, now: number): string | null {
  if (bootMs == null) return null;
  const h = Math.floor((now - bootMs) / 3600e3);
  if (h < 1) return "acceso da poco";
  if (h < 24) return h === 1 ? "acceso da 1 ora" : `acceso da ${h} ore`;
  const d = Math.floor(h / 24);
  return d === 1 ? "acceso da 1 giorno" : `acceso da ${d} giorni`;
}

export interface PcTile { gpu: string | null; cpu: string | null; ram: string | null; foot: string }

export function pcTile(inv: Inventory, now: number): PcTile {
  const g = pickGpu(inv.gpus ?? []);
  const cpu = shortCpu(inv.cpu?.name ?? "");
  const total = inv.memory?.total_bytes ?? 0;
  const os = (inv.os?.caption ?? "").replace(/^Microsoft /, "").trim();
  return {
    gpu: g ? shortGpu(g.name) : null,
    cpu: cpu || null,
    ram: total > 0 ? `${Math.round(total / GB)} GB di RAM` : null,
    foot: [os, uptime(inv.os?.last_boot_ms, now)].filter(Boolean).join(" · "),
  };
}

export interface DiskRow { mount: string; label: string; usedPct: number; tone: "crit" | "warn" | "accent" }

/** Stesse soglie della scheda «Spazio sui dischi»: rosso sotto il 10 % libero, arancione sotto il 15 %. */
export function diskTile(vols: Volume[], fmtBytes: (n: number) => string): { rows: DiskRow[]; more: number; foot: string } | null {
  const fixed = vols.filter((v) => !v.removable && v.total_bytes >= GB).sort((a, b) => a.mount.localeCompare(b.mount));
  if (!fixed.length) return null;
  const rows = fixed.slice(0, 3).map((v): DiskRow => {
    const free = (v.free_bytes / v.total_bytes) * 100;
    return { mount: v.mount, label: v.label, usedPct: Math.round(100 - free), tone: free < 10 ? "crit" : free < 15 ? "warn" : "accent" };
  });
  const totalFree = fixed.reduce((s, v) => s + v.free_bytes, 0);
  return { rows, more: fixed.length - rows.length, foot: `${fmtBytes(totalFree)} liberi in tutto` };
}

interface SessionLike { game: string; started_ms: number; summary: { fps_available: boolean; avg_fps?: number | null } }
export type GameTile = { kind: "last"; game: string; fps: number | null; when: string } | { kind: "found"; count: number; from: string } | { kind: "none" };

const LAUNCHER: Record<string, string> = { steam: "Steam", epic: "Epic", riot: "Riot" };

/** «Steam, Epic e Riot»: solo i negozi dove ho davvero trovato giochi. */
function joinLaunchers(launchers: string[]): string {
  const names = [...new Set(launchers.map((l) => LAUNCHER[l] ?? "").filter(Boolean))];
  if (names.length <= 1) return names[0] ? `Su ${names[0]}` : "";
  return `Su ${names.slice(0, -1).join(", ")} e ${names[names.length - 1]}`;
}

export function gameTile(sessions: SessionLike[], games: { launcher: string }[], now: number): GameTile {
  const last = sessions.reduce<SessionLike | null>((a, b) => (!a || b.started_ms > a.started_ms ? b : a), null);
  if (last) {
    const fps = last.summary.fps_available && last.summary.avg_fps != null ? Math.round(last.summary.avg_fps) : null;
    return { kind: "last", game: last.game, fps, when: ago(last.started_ms, now) };
  }
  return games.length > 0 ? { kind: "found", count: games.length, from: joinLaunchers(games.map((g) => g.launcher)) } : { kind: "none" };
}

export function routineTile(info: AutoCheckInfo | null): { on: boolean; big: string } | null {
  if (!info) return null;
  if (!info.config.enabled) return { on: false, big: "Spento" };
  const day = WEEKDAYS.find((w) => w.value === info.config.weekday)?.label ?? "";
  return { on: true, big: `${day} alle ${String(info.config.hour).padStart(2, "0")}:00` };
}
