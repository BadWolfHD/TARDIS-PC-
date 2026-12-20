import { describe, expect, it } from "vitest";
import { tweenAt } from "./motion";

describe("tweenAt", () => {
  it("parte dal valore di prima e arriva esattamente a quello nuovo", () => {
    expect(tweenAt(70, 82, 0)).toBe(70);
    expect(tweenAt(70, 82, 1)).toBe(82);
    expect(tweenAt(70, 82, 2)).toBe(82);
    expect(tweenAt(70, 82, -1)).toBe(70);
  });
  it("passa solo per interi compresi tra i due valori, in salita e in discesa", () => {
    for (let i = 0; i <= 20; i++) {
      const up = tweenAt(60, 90, i / 20), down = tweenAt(90, 60, i / 20);
      expect(Number.isInteger(up) && up >= 60 && up <= 90).toBe(true);
      expect(Number.isInteger(down) && down >= 60 && down <= 90).toBe(true);
    }
  });
  it("non torna mai indietro mentre sale", () => {
    let last = -1;
    for (let i = 0; i <= 40; i++) { const v = tweenAt(10, 95, i / 40); expect(v).toBeGreaterThanOrEqual(last); last = v; }
  });
});
