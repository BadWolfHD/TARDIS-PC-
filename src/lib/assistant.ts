// Cosa dice Cobalto nella Home: una frase, al massimo tre cose, un pulsante. Solo da dati veri.
import type { Check, HealthReport, MaintItem } from "./types";

export type AssistantKind = "first" | "scanning" | "todo" | "ok" | "partial" | "remote";
export type AssistantPrimary = "scan" | "fixall" | "showFirst" | "rescan" | null;
export interface AssistantState { kind: AssistantKind; say: string; chips: string[]; primary: AssistantPrimary }

export function assistantState(i: { local: boolean; checked: boolean; scanning: boolean; report: HealthReport | null; todoTitles: string[]; bulkCount: number }): AssistantState {
  if (!i.local) return { kind: "remote", say: "Ultima analisi salvata di questo PC.", chips: [], primary: null };
  if (!i.checked) return { kind: "first", say: "Ciao! Controllo il tuo PC?", chips: [], primary: "scan" };
  // Anche il primo risultato che sta ancora arrivando vale come «sto guardando»: mai dire «sta bene» prima di saperlo.
  if (i.scanning || !i.report) return { kind: "scanning", say: "Sto guardando…", chips: [], primary: null };
  const n = i.todoTitles.length;
  if (n > 0) return { kind: "todo", say: `Ho trovato ${n} ${n === 1 ? "cosa" : "cose"} da sistemare.`, chips: i.todoTitles.slice(0, 3), primary: i.bulkCount >= 1 ? "fixall" : "showFirst" };
  if (i.report.total == null) return { kind: "partial", say: "Mi servono più misure per darti un voto.", chips: [], primary: "rescan" };
  return { kind: "ok", say: "Il tuo PC sta bene.", chips: [], primary: "rescan" };
}

export type RingId = "speed" | "space" | "protect" | "parts";
export interface Ring { id: RingId; label: string; score: number | null; href: string }

const RINGS: { id: RingId; cat: string; label: string; href: string }[] = [
  { id: "speed", cat: "performance", label: "Velocità", href: "#/diagnosis" },
  { id: "space", cat: "storage", label: "Spazio", href: "#/storage" },
  { id: "protect", cat: "security", label: "Protezione", href: "#/integrity" },
  { id: "parts", cat: "hardware", label: "Componenti", href: "#/hardware" },
];

export function ringsFrom(report: HealthReport | null): Ring[] {
  return RINGS.map((r) => ({ id: r.id, label: r.label, href: r.href, score: report?.categories.find((c) => c.id === r.cat)?.score ?? null }));
}

export type NextIcon = "maint" | "disk" | "update" | "reboot";
export interface NextThing { icon: NextIcon; title: string; href: string }

const DAY = 864e5;

/** La cosa più utile da fare dopo, scelta fra quello che l'app sa già. Niente da dire → null. */
export function nextThing(i: { maint: MaintItem[]; report: HealthReport | null; now: number }): NextThing | null {
  const due = i.maint.find((m) => m.state === "due");
  if (due) return { icon: "maint", title: `È ora di: ${due.title}`, href: "#/maintenance" };
  const soon = i.maint
    .filter((m) => m.due_ms != null && m.due_ms > i.now && m.due_ms - i.now <= 7 * DAY)
    .sort((a, b) => (a.due_ms ?? 0) - (b.due_ms ?? 0))[0];
  if (soon) {
    const d = Math.max(1, Math.ceil(((soon.due_ms ?? 0) - i.now) / DAY));
    return { icon: "maint", title: `${d === 1 ? "Domani" : `Fra ${d} giorni`}: ${soon.title}`, href: "#/maintenance" };
  }
  const checks: Check[] = i.report?.categories.flatMap((c) => c.checks) ?? [];
  const has = (id: string, ...st: Check["status"][]) => checks.some((c) => c.id === id && st.includes(c.status));
  if (has("stor_system", "warning", "critical")) return { icon: "disk", title: "Disco quasi pieno", href: "#/tidy" };
  if (has("sw_pending_updates", "warning", "critical")) return { icon: "update", title: "Aggiornamenti in attesa", href: "#/updates" };
  if (has("sw_reboot", "info", "warning")) return { icon: "reboot", title: "Riavvia per finire gli aggiornamenti", href: "#/updates" };
  return null;
}

/** La frase del voto nel tutorial: il numero vero, o detto chiaro perché non c'è. */
export function tutorialSay(loaded: boolean, report: HealthReport | null): string {
  if (!loaded) return "Un attimo…";
  if (!report) return "Il voto non è arrivato: riprova dalla Home.";
  if (report.total == null) return "Mi servono più misure per darti un voto.";
  return `Voto ${report.total} su 100.`;
}
