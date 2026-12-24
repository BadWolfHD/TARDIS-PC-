// La frase di Cobalto in testa alle pagine: una cosa, detta dai dati veri, e al più un pulsante che fa qualcosa davvero.

export type VoiceTone = "ok" | "todo" | "busy" | "idle";
export interface Voice<P extends string = string> { say: string; note?: string; tone: VoiceTone; primary?: P }

export function gamingVoice(i: {
  windows: boolean;
  recording: { game: string; elapsed: string; fps: number | null } | null;
  last: { game: string; avgFps: number | null } | null;
}): Voice<"stop" | "openLast" | "form"> {
  if (i.recording) {
    const r = i.recording;
    return { say: `Sto misurando ${r.game}.`, note: r.fps != null ? `${r.elapsed} · ${Math.round(r.fps)} FPS` : r.elapsed, tone: "busy", primary: "stop" };
  }
  if (i.last) {
    const fps = i.last.avgFps != null ? `, ${Math.round(i.last.avgFps)} FPS medi` : "";
    return { say: `Ultima partita: ${i.last.game}${fps}.`, tone: "ok", primary: "openLast" };
  }
  if (!i.windows) return { say: "La misura funziona solo su Windows.", tone: "idle" };
  return { say: "Misura una partita: ti dico cosa la rallenta.", tone: "idle", primary: "form" };
}

export function optimizerVoice(i: { windows: boolean; loaded: boolean; applicable: number }): Voice<"first"> {
  if (!i.windows) return { say: "Gli interventi funzionano solo su Windows.", tone: "idle" };
  if (!i.loaded) return { say: "Ricontrollo ogni voce…", tone: "busy" };
  const n = i.applicable;
  if (n > 0) return { say: `Ho ${n} ${n === 1 ? "cosa" : "cose"} da migliorare.`, tone: "todo", primary: "first" };
  return { say: "Non c'è niente da ottimizzare.", tone: "ok" };
}

export type MonitorAlert = "cpuTemp" | "gpuTemp" | "cpu" | "ram";
const CPU_BUSY = 85;
const RAM_FULL = 90;
/** Una volta superata la soglia, l'avviso resta finché il valore non scende di tanto: la frase non rimbalza a ogni secondo. */
const HYST = 5;
const HOT_NOTE = "Vicino alla soglia alta di questo modello.";
/** «al 95%», ma «all'88%», «all'11%», «all'1%». */
export const alPct = (n: number) => (n === 1 || n === 11 || String(n).startsWith("8") ? `all'${n}%` : `al ${n}%`);

export function monitorVoice(
  i: { cpu: number | null; ram: number | null; cpuTemp: number | null; gpuTemp: number | null; cpuHigh: number | null; gpuHigh: number | null },
  prev: MonitorAlert | null,
): { voice: Voice<"procs">; alert: MonitorAlert | null } {
  if (i.cpu == null && i.ram == null) return { voice: { say: "Leggo i sensori…", tone: "busy" }, alert: null };
  const over = (k: MonitorAlert, v: number | null, th: number | null) => v != null && th != null && (v >= th || (prev === k && v >= th - HYST));
  const r = Math.round;
  if (over("cpuTemp", i.cpuTemp, i.cpuHigh)) return { voice: { say: `La CPU scalda: ${r(i.cpuTemp!)} °C.`, note: HOT_NOTE, tone: "todo", primary: "procs" }, alert: "cpuTemp" };
  if (over("gpuTemp", i.gpuTemp, i.gpuHigh)) return { voice: { say: `La scheda video scalda: ${r(i.gpuTemp!)} °C.`, note: HOT_NOTE, tone: "todo" }, alert: "gpuTemp" };
  if (over("cpu", i.cpu, CPU_BUSY)) return { voice: { say: `La CPU è ${alPct(r(i.cpu!))}.`, tone: "todo", primary: "procs" }, alert: "cpu" };
  if (over("ram", i.ram, RAM_FULL)) return { voice: { say: `La memoria è piena ${alPct(r(i.ram!))}.`, tone: "todo", primary: "procs" }, alert: "ram" };
  const parts = [i.cpu != null && `CPU ${r(i.cpu)}%`, i.ram != null && `RAM ${r(i.ram)}%`, i.cpuTemp != null && `${r(i.cpuTemp)} °C`].filter(Boolean);
  return { voice: { say: "Tutto tranquillo.", note: parts.join(" · "), tone: "ok" }, alert: null };
}

export function cleanVoice(i: { usable: number; count: number; total: number; size: string; unknown: boolean; blocked: boolean }): Voice<"clean"> {
  if (i.blocked) return { say: "Prima chiudi il gioco.", tone: "idle" };
  if (i.usable === 0) return { say: "Qui è già tutto pulito.", tone: "ok" };
  if (i.count === 0) return { say: "Scegli cosa pulire qui sotto.", tone: "idle" };
  const note = `${i.count} ${i.count === 1 ? "voce scelta" : "voci scelte"} qui sotto.`;
  const say = i.total <= 0 && i.unknown ? "Posso fare spazio: alcune voci non si stimano." : `Posso liberare ${i.unknown ? "almeno" : "circa"} ${i.size}.`;
  return { say, note, tone: "todo", primary: "clean" };
}

const lowerFirst = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);
/** «A, B, C e altro» per una riga corta. */
const listShort = (xs: string[], max = 3) => (xs.length > max ? `${xs.slice(0, max).join(", ")} e altro.` : `${xs.join(", ")}.`);

export function storageVoice(vols: { mount: string; total_bytes: number; free_bytes: number; removable: boolean }[], fmt: (n: number) => string): Voice<"clean"> {
  const fixed = vols.filter((v) => !v.removable && v.total_bytes > 0);
  const sys = fixed.find((v) => v.mount.toUpperCase().startsWith("C:")) ?? fixed[0];
  if (!sys) return { say: "Non vedo dischi da misurare.", tone: "idle" };
  const pct = (sys.free_bytes / sys.total_bytes) * 100;
  const free = fmt(sys.free_bytes);
  if (pct < 10) return { say: `Il disco ${sys.mount} è quasi pieno: ${free} liberi.`, tone: "todo", primary: "clean" };
  if (pct < 15) return { say: `Il disco ${sys.mount} si sta riempiendo: ${free} liberi.`, tone: "todo", primary: "clean" };
  return { say: `Spazio a posto: ${free} liberi su ${sys.mount}.`, tone: "ok" };
}

export function updatesVoice(items: { label: string; status: "ok" | "check" | "info" | "unknown" }[]): Voice {
  const check = items.filter((i) => i.status === "check").map((i) => i.label);
  if (check.length === 1) return { say: `Da controllare: ${check[0]}.`, tone: "todo" };
  if (check.length > 1) return { say: `${check.length} cose da controllare.`, note: listShort(check), tone: "todo" };
  // Niente di letto davvero (solo «non so» o informazioni): non si può dire che sia tutto aggiornato.
  if (!items.some((i) => i.status === "ok")) return { say: "Qui non riesco a leggere le versioni.", tone: "idle" };
  return { say: "Niente di vecchio, per quello che vedo.", tone: "ok" };
}

export function maintVoice(items: { title: string; state: "never" | "ok" | "due" }[]): Voice {
  const due = items.filter((m) => m.state === "due").map((m) => m.title);
  if (due.length === 1) return { say: `È ora di: ${lowerFirst(due[0])}.`, tone: "todo" };
  if (due.length > 1) return { say: `${due.length} cose da fare.`, note: listShort(due), tone: "todo" };
  if (items.some((m) => m.state === "ok")) return { say: "Manutenzione in regola.", tone: "ok" };
  return { say: "Segna l'ultima volta: il resto lo ricordo io.", tone: "idle" };
}

type Tri = "yes" | "no" | "unknown";
export function nvidiaVoice(i: { name: string; driver: string | null; caps: { is_nvidia: boolean; dlss_sr: Tri; frame_generation: Tri; reflex: Tri } }): Voice {
  if (!i.caps.is_nvidia) return { say: "Qui non c'è una scheda NVIDIA.", tone: "idle" };
  const tech = [i.caps.dlss_sr === "yes" && "DLSS", i.caps.frame_generation === "yes" && "Frame Generation", i.caps.reflex === "yes" && "Reflex"].filter(Boolean) as string[];
  if (tech.length === 0) return { say: "Ti dico cosa attivare nei giochi.", tone: "idle" };
  const name = i.name.replace(/^NVIDIA\s+/i, "").replace(/^GeForce\s+/i, "");
  const list = tech.length === 1 ? tech[0] : `${tech.slice(0, -1).join(", ")} e ${tech[tech.length - 1]}`;
  const v: Voice = { say: `La tua ${name} supporta ${list}.`, tone: "ok" };
  if (i.driver) v.note = `Driver ${i.driver}`;
  return v;
}
