import { describe, expect, it } from "vitest";
import { ecgGeometry } from "./Help";

describe("battito del tutorial", () => {
  it("la parte accesa cresce a ogni schermata e arriva al massimo alla fine della linea", () => {
    const g = ecgGeometry(5);
    expect(g.xs).toHaveLength(5);
    expect(g.upTo).toHaveLength(5);
    for (let k = 1; k < g.upTo.length; k++) expect(g.upTo[k]).toBeGreaterThan(g.upTo[k - 1]);
    expect(g.upTo[0]).toBeGreaterThan(0);
    expect(g.upTo[4]).toBeLessThan(1);
  });
  it("un picco per schermata, in ordine da sinistra a destra", () => {
    const g = ecgGeometry(5);
    expect([...g.xs].sort((a, b) => a - b)).toEqual(g.xs);
    expect(g.d.startsWith("M0,24")).toBe(true);
  });
  it("con una sola schermata non si rompe", () => {
    const g = ecgGeometry(1);
    expect(g.xs).toHaveLength(1);
    expect(g.upTo[0]).toBeGreaterThan(0);
  });
});
