// Formattazione in italiano. I valori null/NaN diventano «—» (mai 0): un dato assente resta assente.

export const DASH = "—";
const nf = (d: number) => new Intl.NumberFormat("it-IT", { maximumFractionDigits: d, minimumFractionDigits: 0 });

export function num(v: number | null | undefined, digits = 0): string {
  return v == null || !Number.isFinite(v) ? DASH : nf(digits).format(v);
}
export function pct(v: number | null | undefined, digits = 0): string {
  return v == null || !Number.isFinite(v) ? DASH : `${nf(digits).format(v)}%`;
}
export function temp(v: number | null | undefined): string {
  return v == null || !Number.isFinite(v) ? DASH : `${nf(0).format(v)} °C`;
}
export function bytes(v: number | null | undefined, digits = 1): string {
  if (v == null || !Number.isFinite(v)) return DASH;
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  let x = Math.max(0, v);
  let i = 0;
  while (x >= 1024 && i < units.length - 1) {
    x /= 1024;
    i++;
  }
  return `${nf(i === 0 ? 0 : digits).format(x)} ${units[i]}`;
}
export function rate(bps: number | null | undefined): string {
  return bps == null || !Number.isFinite(bps) ? DASH : `${bytes(bps)}/s`;
}
export function mhz(v: number | null | undefined): string {
  if (v == null || !Number.isFinite(v)) return DASH;
  return v >= 1000 ? `${nf(2).format(v / 1000)} GHz` : `${nf(0).format(v)} MHz`;
}
export function watts(v: number | null | undefined): string {
  return v == null || !Number.isFinite(v) ? DASH : `${nf(0).format(v)} W`;
}
export function mb(v: number | null | undefined): string {
  return v == null ? DASH : bytes(v * 1024 * 1024);
}

export function date(ms: number | null | undefined): string {
  if (ms == null) return DASH;
  return new Date(ms).toLocaleDateString("it-IT", { day: "2-digit", month: "short", year: "numeric" });
}
export function dateTime(ms: number | null | undefined): string {
  if (ms == null) return DASH;
  return new Date(ms).toLocaleString("it-IT", { day: "2-digit", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
}
export function time(ms: number | null | undefined): string {
  if (ms == null) return DASH;
  return new Date(ms).toLocaleTimeString("it-IT", { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}
/** «3 giorni fa», «adesso»… */
export function ago(ms: number | null | undefined, now = Date.now()): string {
  if (ms == null) return DASH;
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 45) return "adesso";
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min fa`;
  const h = Math.round(m / 60);
  if (h < 24) return h === 1 ? "1 ora fa" : `${h} ore fa`;
  const d = Math.round(h / 24);
  if (d < 60) return d === 1 ? "1 giorno fa" : `${d} giorni fa`;
  const mo = Math.round(d / 30);
  return mo < 24 ? `${mo} mesi fa` : `${Math.round(mo / 12)} anni fa`;
}
export function duration(secs: number | null | undefined): string {
  if (secs == null) return DASH;
  const s = Math.round(secs);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  if (h > 0) return `${h} h ${m} min`;
  if (m > 0) return `${m} min ${r} s`;
  return `${r} s`;
}
export function uptime(bootMs: number | null | undefined, now = Date.now()): string {
  if (bootMs == null) return DASH;
  const s = (now - bootMs) / 1000;
  const d = Math.floor(s / 86400);
  const h = Math.floor((s % 86400) / 3600);
  return d > 0 ? `${d} g ${h} h` : `${h} h ${Math.floor((s % 3600) / 60)} min`;
}

/** Percentuale di spazio libero di un volume (null se il totale è sconosciuto). */
export function freePct(total: number, free: number): number | null {
  return total > 0 ? (free / total) * 100 : null;
}

export function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v));
}

/** Nome sicuro per un file (usato solo per mostrare un'anteprima: il nucleo risanifica comunque). */
export function safeName(s: string): string {
  return s.replace(/[^A-Za-z0-9._-]+/g, "-").replace(/^-+|-+$/g, "") || "file";
}
