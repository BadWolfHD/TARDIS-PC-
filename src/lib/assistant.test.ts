import { describe, expect, it } from "vitest";
import { assistantState, nextThing, ringsFrom, tutorialSay } from "./assistant";
import type { Check, HealthReport, MaintItem } from "./types";

const chk = (id: string, status: Check["status"]): Check => ({ id, category: "x", title: id, status, class: "real", summary: "", evidence: [], penalty: 0, learn_id: null, fix_hint: null });
const report = (total: number | null, scores: Record<string, number | null> = {}, checks: Check[] = []): HealthReport =>
  ({
    generated_ms: 0, total, label: "", coverage_pct: 100, factors: [], method: "", config: {} as HealthReport["config"],
    categories: ["hardware", "temperature", "performance", "storage", "software", "security"].map((id) => ({ id, name: id, weight: 1, score: id in scores ? scores[id] : 80, checks_available: 1, checks_total: 1, note: null, checks: id === "storage" ? checks : [] })),
  }) as HealthReport;
const base = { local: true, checked: true, scanning: false, report: report(90), todoTitles: [] as string[], bulkCount: 0 };

describe("cosa dice Cobalto", () => {
  it("prima del primo controllo chiede di controllare", () => {
    expect(assistantState({ ...base, checked: false, report: null })).toMatchObject({ kind: "first", say: "Ciao! Controllo il tuo PC?", primary: "scan", chips: [] });
  });
  it("durante il controllo", () => {
    expect(assistantState({ ...base, scanning: true })).toMatchObject({ kind: "scanning", say: "Sto guardando…", primary: null });
  });
  it("con cose da fare mostra le prime tre e propone di sistemarle", () => {
    const s = assistantState({ ...base, todoTitles: ["a", "b", "c", "d"], bulkCount: 2 });
    expect(s).toMatchObject({ kind: "todo", say: "Ho trovato 4 cose da sistemare.", chips: ["a", "b", "c"], primary: "fixall" });
    expect(assistantState({ ...base, todoTitles: ["a"] })).toMatchObject({ say: "Ho trovato 1 cosa da sistemare.", primary: "showFirst" });
  });
  it("tutto a posto", () => {
    expect(assistantState(base)).toMatchObject({ kind: "ok", say: "Il tuo PC sta bene.", primary: "rescan" });
  });
  it("senza voto chiede più misure", () => {
    expect(assistantState({ ...base, report: report(null) })).toMatchObject({ kind: "partial", say: "Mi servono più misure per darti un voto.", primary: "rescan" });
  });
  it("un PC importato non propone interventi", () => {
    expect(assistantState({ ...base, local: false, checked: false, todoTitles: ["a"], bulkCount: 3 })).toMatchObject({ kind: "remote", say: "Ultima analisi salvata di questo PC.", primary: null });
  });
  it("mentre legge il primo risultato non dice che va tutto bene", () => {
    expect(assistantState({ ...base, report: null })).toMatchObject({ kind: "scanning" });
  });
});

describe("anelli", () => {
  it("quattro anelli dai voti veri delle categorie", () => {
    const r = ringsFrom(report(70, { performance: 61, storage: 40, security: 95, hardware: 88 }));
    expect(r.map((x) => [x.id, x.label, x.score, x.href])).toEqual([
      ["speed", "Velocità", 61, "#/diagnosis"],
      ["space", "Spazio", 40, "#/storage"],
      ["protect", "Protezione", 95, "#/integrity"],
      ["parts", "Componenti", 88, "#/hardware"],
    ]);
  });
  it("categoria senza voto o nessun controllo: anello vuoto, mai un numero", () => {
    expect(ringsFrom(report(70, { storage: null })).find((x) => x.id === "space")?.score).toBeNull();
    expect(ringsFrom(null).every((x) => x.score === null)).toBe(true);
  });
});

describe("prossima cosa", () => {
  const NOW = Date.UTC(2026, 11, 21);
  const m = (p: Partial<MaintItem>): MaintItem => ({ id: "dust", title: "Pulizia della polvere", hint: "", months: 6, last_ms: 0, due_ms: null, months_ago: 1, state: "ok", ...p });
  it("niente da dire: nessuna scheda", () => {
    expect(nextThing({ maint: [], report: report(90), now: NOW })).toBeNull();
  });
  it("prima la manutenzione scaduta, poi quella in arrivo", () => {
    expect(nextThing({ maint: [m({ state: "due" })], report: null, now: NOW })).toMatchObject({ title: "È ora di: Pulizia della polvere", href: "#/maintenance" });
    expect(nextThing({ maint: [m({ due_ms: NOW + 3 * 864e5 })], report: null, now: NOW })).toMatchObject({ title: "Fra 3 giorni: Pulizia della polvere" });
    expect(nextThing({ maint: [m({ due_ms: NOW + 20 * 864e5 })], report: null, now: NOW })).toBeNull();
  });
  it("poi disco pieno, aggiornamenti e riavvio", () => {
    expect(nextThing({ maint: [], report: report(60, {}, [chk("stor_system", "critical")]), now: NOW })).toMatchObject({ title: "Disco quasi pieno", href: "#/tidy" });
    expect(nextThing({ maint: [], report: report(60, {}, [chk("sw_pending_updates", "warning")]), now: NOW })).toMatchObject({ title: "Aggiornamenti in attesa", href: "#/updates" });
    expect(nextThing({ maint: [], report: report(60, {}, [chk("sw_reboot", "info")]), now: NOW })).toMatchObject({ title: "Riavvia per finire gli aggiornamenti" });
  });
});

describe("frase del voto nel tutorial", () => {
  it("mentre aspetta il voto lo dice", () => expect(tutorialSay(false, null)).toBe("Un attimo…"));
  it("col voto dice il numero vero", () => expect(tutorialSay(true, report(83))).toBe("Voto 83 su 100."));
  it("senza voto calcolabile non inventa un numero", () => expect(tutorialSay(true, report(null))).toBe("Mi servono più misure per darti un voto."));
  it("se il voto non è arrivato non dice di stare ancora guardando", () => {
    const say = tutorialSay(true, null);
    expect(say).not.toBe("Sto guardando…");
    expect(say).toBe("Il voto non è arrivato: riprova dalla Home.");
  });
});
