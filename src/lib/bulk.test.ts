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

describe("menu laterale", () => {
  it("ha quattro sezioni principali: Home, Giochi, Il mio PC, Strumenti", () => {
    expect(TABS.map((t) => t.label)).toEqual(["Home", "Giochi", "Il mio PC", "Strumenti"]);
  });
  it("ogni pagina visibile appartiene a una delle sezioni", () => {
    const ids: string[] = [...TABS.map((t) => t.id), "settings"];
    for (const n of NAV.filter((x) => !x.hidden)) expect(ids).toContain(n.tab);
  });
  it("Esc e la freccia in alto tornano alla sezione giusta", () => {
    expect(NAV.find((n) => n.id === "nvidia")?.tab).toBe("games");
    expect(backTarget("diagnosis", "")).toBe("#/dashboard");
    expect(backTarget("nvidia", "")).toBe("#/games");
    expect(backTarget("gaming", "")).toBe("#/games");
    expect(backTarget("optimizer", "")).toBe("#/tools");
    expect(backTarget("report", "")).toBe("#/tools");
    expect(backTarget("learn", "")).toBe("#/settings");
    expect(backTarget("hardware", "")).toBe("#/pc");
  });
  it("le pagine principali tornano alla Home", () => {
    expect(backTarget("tools", "")).toBe("#/dashboard");
    expect(backTarget("settings", "")).toBe("#/dashboard");
  });
});
