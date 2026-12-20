import { describe, expect, it } from "vitest";
import { squarify } from "./treemap";

describe("squarify", () => {
  const items = [{ id: "a", value: 60 }, { id: "b", value: 25 }, { id: "c", value: 10 }, { id: "d", value: 5 }];
  it("riempie tutta l'area e l'area di ogni blocco è proporzionale al peso", () => {
    const r = squarify(items, 400, 200);
    expect(r).toHaveLength(4);
    const area = (q: { w: number; h: number }) => q.w * q.h;
    expect(r.reduce((s, q) => s + area(q), 0)).toBeCloseTo(400 * 200, 3);
    const a = r.find((q) => q.item.id === "a")!;
    expect(area(a) / (400 * 200)).toBeCloseTo(0.6, 5);
  });
  it("i blocchi non escono dal riquadro e non si sovrappongono", () => {
    const r = squarify(items, 300, 300);
    for (const q of r) { expect(q.x).toBeGreaterThanOrEqual(-1e-9); expect(q.y).toBeGreaterThanOrEqual(-1e-9); expect(q.x + q.w).toBeLessThanOrEqual(300 + 1e-6); expect(q.y + q.h).toBeLessThanOrEqual(300 + 1e-6); }
    for (let i = 0; i < r.length; i++) for (let j = i + 1; j < r.length; j++) {
      const a = r[i], b = r[j];
      const ox = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
      const oy = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
      expect(ox > 1e-6 && oy > 1e-6).toBe(false);
    }
  });
  it("ignora pesi nulli, negativi o non finiti e non inventa nulla se non c'è niente", () => {
    expect(squarify([{ value: 0 }, { value: -3 }, { value: NaN }], 100, 100)).toEqual([]);
    expect(squarify([], 100, 100)).toEqual([]);
    expect(squarify([{ value: 5 }], 0, 100)).toEqual([]);
  });
});
