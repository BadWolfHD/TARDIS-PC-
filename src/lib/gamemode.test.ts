import { describe, expect, it } from "vitest";
import { gameModeStarted, gameModeActive, initialPick } from "./gamemode";

const proc = (name: string, suggested: boolean, warning: string | null = null) => ({ name, class: "sync", count: 1, cpu_pct: 1, mem_mb: 100, suggested, warning });

describe("initialPick", () => {
  it("spunta solo le voci suggerite", () => {
    expect([...initialPick([proc("OneDrive", true), proc("Steam", false, "Può chiudere il gioco."), proc("Dropbox", true)])]).toEqual(["OneDrive", "Dropbox"]);
  });
});

describe("gameModeStarted", () => {
  const r = { closed: 2, failed: [] as string[], power_plan_changed: true, power_plan_error: null as string | null, started_ms: 0 };
  it("dice cosa ha fatto", () => {
    expect(gameModeStarted(r)).toEqual({ say: "Modalità gioco attiva: ho chiuso 2 programmi e alzato il piano energetico.", warn: null });
    expect(gameModeStarted({ ...r, closed: 1, power_plan_changed: false })).toEqual({ say: "Modalità gioco attiva: ho chiuso 1 programma.", warn: null });
    expect(gameModeStarted({ ...r, closed: 0, power_plan_changed: false }).say).toBe("Modalità gioco attiva.");
    expect(gameModeStarted({ ...r, closed: 0 }).say).toBe("Modalità gioco attiva: ho alzato il piano energetico.");
  });
  it("dice cosa non è riuscito", () => {
    expect(gameModeStarted({ ...r, failed: ["Discord"], power_plan_changed: false, power_plan_error: "Accesso negato" }).warn).toBe("Non sono riuscito a chiudere: Discord. Piano energetico non cambiato: Accesso negato");
  });
});

describe("gameModeActive", () => {
  it("riassume cosa è cambiato", () => {
    expect(gameModeActive({ active: true, started_ms: Date.UTC(2026, 11, 22, 13, 5), closed: ["OneDrive", "Dropbox"], power_plan_changed: true }, (ms) => (ms ? "14:05" : ""))).toEqual(["Attiva dalle 14:05.", "Ho chiuso OneDrive e Dropbox: non si riaprono da soli.", "Piano energetico alzato: quando termini lo rimetto com'era."]);
    expect(gameModeActive({ active: true, started_ms: null, closed: [], power_plan_changed: false }, () => "")).toEqual(["Attiva."]);
  });
});
