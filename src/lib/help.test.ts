import { describe, expect, it } from "vitest";
import { NAV } from "../nav";
import { HELP, TUTORIAL, helpFor } from "./help";
import { backTarget } from "./tvnav";

describe("aiuto «?»", () => {
  it("ogni pagina della barra ha una spiegazione con voci non vuote", () => {
    for (const n of NAV) {
      const h = HELP[n.id] ?? helpFor(n.id, "");
      expect(h.title.length, n.id).toBeGreaterThan(2);
      expect(h.intro.length, n.id).toBeGreaterThan(10);
      expect(h.items.length, n.id).toBeGreaterThan(0);
      for (const it of h.items) {
        expect(it.label.trim(), n.id).not.toBe("");
        expect(it.text.trim(), n.id).not.toBe("");
      }
    }
  });
  it("le pagine a riquadri e il dettaglio gioco hanno la loro spiegazione", () => {
    expect(helpFor("pc", "").items.length).toBeGreaterThan(0);
    expect(helpFor("tools", "").items.length).toBeGreaterThan(0);
    expect(helpFor("more", "")).toBe(helpFor("tools", ""));
    expect(helpFor("games", "abc")).toBe(HELP.game);
    expect(helpFor("games", "")).toBe(HELP.games);
    expect(helpFor("gaming", "")).toBe(HELP.diagnosisGaming);
  });
  it("una pagina sconosciuta ripiega sul testo generico", () => {
    expect(helpFor("non-esiste", "")).toBe(HELP.default);
  });
  it("il tutorial ha passi completi", () => {
    expect(TUTORIAL.length).toBeGreaterThanOrEqual(3);
    for (const s of TUTORIAL) {
      expect(s.title.trim()).not.toBe("");
      expect(s.text.trim()).not.toBe("");
    }
  });
});

describe("Esc = un passo indietro", () => {
  it("dalla Home non porta da nessuna parte", () => expect(backTarget("dashboard", "")).toBeNull());
  it("dal dettaglio di un gioco torna ai giochi", () => expect(backTarget("games", "x")).toBe("#/games"));
  it("da una sotto-pagina torna alla sua pagina a riquadri", () => {
    expect(backTarget("storage", "")).toBe("#/pc");
    expect(backTarget("report", "")).toBe("#/tools");
    expect(backTarget("gaming", "")).toBe("#/games"); // nella barra laterale sta fra i Giochi
  });
  it("dalle pagine principali torna alla Home", () => {
    expect(backTarget("pc", "")).toBe("#/dashboard");
    expect(backTarget("games", "")).toBe("#/dashboard");
  });
});
