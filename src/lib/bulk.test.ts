import { describe, expect, it } from "vitest";
import { NAV, TABS } from "../nav";
import { bulkEligible } from "./bulk";
import { backTarget } from "./tvnav";
import type { ActionInfo } from "./types";

const act = (o: Partial<ActionInfo>): ActionInfo => ({
  id: "x", target: null, title: "t", tier: "A", category: "c", problem: "", why: "", changes: "", benefits: "", risks: "", restore: "",
  reversible: true, requires_admin: false, requires_restart: false, state: "applicable", state_reason: "", evidence: [], estimated_bytes: null, ...o,
});

describe("«Sistema N cose»", () => {
  it("prende solo interventi sicuri, annullabili e applicabili", () => {
    const list = [act({ id: "a" }), act({ id: "b", tier: "B" }), act({ id: "c", tier: "C" }), act({ id: "d", tier: "D" }), act({ id: "e", reversible: false }), act({ id: "f", state: "already_applied" }), act({ id: "g", state: "info" })];
    expect(bulkEligible(list, true).map((a) => a.id)).toEqual(["a", "b"]);
  });
  it("senza amministratore lascia fuori ciò che lo richiede", () => {
    const list = [act({ id: "a" }), act({ id: "b", requires_admin: true })];
    expect(bulkEligible(list, false).map((a) => a.id)).toEqual(["a"]);
    expect(bulkEligible(list, true).map((a) => a.id)).toEqual(["a", "b"]);
  });
});

describe("barra in alto", () => {
  it("ha quattro voci: Home, Giochi, Il mio PC, Altro", () => {
    expect(TABS.map((t) => t.label)).toEqual(["Home", "Giochi", "Il mio PC", "Altro"]);
  });
  it("Diagnosi si raggiunge dalla Home e NVIDIA dai Giochi, e Esc ci torna", () => {
    expect(NAV.find((n) => n.id === "diagnosis")?.tab).toBe("dashboard");
    expect(NAV.find((n) => n.id === "nvidia")?.tab).toBe("games");
    expect(backTarget("diagnosis", "")).toBe("#/dashboard");
    expect(backTarget("nvidia", "")).toBe("#/games");
  });
});
