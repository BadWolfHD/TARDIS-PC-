import { describe, expect, it } from "vitest";
import { pickNext, type Box } from "./spatial";

const box = (l: number, t: number, w = 100, h = 60): Box => ({ left: l, top: t, right: l + w, bottom: t + h });

describe("pickNext", () => {
  // Griglia 3 colonne x 2 righe, e una barra di pulsanti sopra, allineata alle colonne.
  const bar = [box(0, 0, 100, 30), box(120, 0, 100, 30), box(240, 0, 100, 30)];
  const grid = [box(0, 100), box(120, 100), box(240, 100), box(0, 200), box(120, 200), box(240, 200)];
  const all = [...bar, ...grid];

  it("destra e sinistra restano sulla stessa riga", () => {
    expect(pickNext(grid[0], all, "right")).toBe(all.indexOf(grid[1]));
    expect(pickNext(grid[4], all, "left")).toBe(all.indexOf(grid[3]));
  });
  it("giù scende nella stessa colonna", () => {
    expect(pickNext(grid[1], all, "down")).toBe(all.indexOf(grid[4]));
  });
  it("su dalla prima riga va alla barra, al pulsante più vicino in orizzontale", () => {
    expect(pickNext(grid[1], all, "up")).toBe(all.indexOf(bar[1]));
    expect(pickNext(grid[2], all, "up")).toBe(all.indexOf(bar[2]));
  });
  it("senza nulla in quella direzione dà -1 (la pagina scorre normalmente)", () => {
    expect(pickNext(grid[2], all, "right")).toBe(-1);
    expect(pickNext(grid[5], all, "down")).toBe(-1);
    expect(pickNext(bar[0], all, "left")).toBe(-1);
  });
  it("non sceglie mai l'elemento stesso e ignora quelli dietro", () => {
    expect(pickNext(grid[0], [grid[0]], "right")).toBe(-1);
    expect(pickNext(grid[3], all, "up")).toBe(all.indexOf(grid[0]));
  });
});
