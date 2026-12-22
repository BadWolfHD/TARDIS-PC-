import { describe, expect, it } from "vitest";
import { runPlan, scanPlanSteps, scanProgress, tutorialScenes, type ScanStep } from "./scanPlan";
import { TOUR } from "./help";

describe("passi del controllo", () => {
  it("su Windows con i consigli accesi: tutti i passi, nell'ordine della Home", () => {
    expect(scanPlanSteps({ win: true, improve: true }).map((s) => s.id)).toEqual(["inv", "health", "verdict", "opt", "clean", "tune", "maint"]);
  });
  it("fuori da Windows niente pulizia né RAM/monitor; senza consigli niente ottimizzazione", () => {
    expect(scanPlanSteps({ win: false, improve: true }).map((s) => s.id)).toEqual(["inv", "health", "verdict", "opt", "maint"]);
    expect(scanPlanSteps({ win: true, improve: false }).map((s) => s.id)).toEqual(["inv", "health", "verdict", "maint"]);
  });
  it("ogni passo ha un'etichetta da leggere", () => {
    for (const s of scanPlanSteps({ win: true, improve: true })) expect(s.label.trim()).not.toBe("");
  });
});

describe("runPlan", () => {
  it("segna «fatto» solo dopo la chiamata, prosegue dopo un errore e ne tiene la nota", async () => {
    const seen: string[] = [];
    const out = await runPlan(
      [
        { id: "a", label: "A", fn: async () => {} },
        { id: "b", label: "B", fn: async () => { throw new Error("x".repeat(200)); } },
        { id: "c", label: "C", fn: async () => {} },
      ],
      (st) => seen.push(st.map((s) => s.state[0]).join("")),
    );
    expect(out.map((s) => s.state)).toEqual(["ok", "fail", "ok"]);
    expect(out[1].note?.length).toBe(90);
    expect(seen[0]).toBe("www");
    expect(seen).toContain("rww");
    expect(seen).toContain("orw");
    expect(seen[seen.length - 1]).toBe("ofo");
  });
});

describe("scene del tutorial", () => {
  it("al primo avvio fa il controllo dal vivo", () => {
    expect(tutorialScenes(false)).toEqual(["hello", "ask", "scan", "result", "tour"]);
  });
  it("rivisto dopo un controllo salta domanda e controllo", () => {
    expect(tutorialScenes(true)).toEqual(["hello", "result", "tour"]);
  });
  it("il giro del menu passa dalle 4 voci, una parola ciascuna", () => {
    expect(TOUR.map((t) => t.id)).toEqual(["dashboard", "games", "pc", "tools"]);
    for (const t of TOUR) expect(t.word.split(" ").length).toBeLessThanOrEqual(3);
  });
});

describe("scanProgress", () => {
  const st = (...s: ScanStep["state"][]): ScanStep[] => s.map((state, k) => ({ id: `s${k}`, label: "x", state }));
  it("conta i passi finiti, riusciti o no, sul totale", () => {
    expect(scanProgress(st("ok", "fail", "run", "wait"))).toBe(0.5);
    expect(scanProgress(st("ok", "ok"))).toBe(1);
  });
  it("senza passi o all'inizio è zero", () => {
    expect(scanProgress([])).toBe(0);
    expect(scanProgress(st("run", "wait"))).toBe(0);
  });
});
