import { describe, expect, it } from "vitest";
import { niceTop } from "./charts";

describe("asse verticale tondo", () => {
  it("arrotonda i byte a multipli comodi", () => {
    expect(niceTop(2.6 * 1048576, true)).toBe(4 * 1048576);
    expect(niceTop(290 * 1048576, true)).toBe(400 * 1048576);
    expect(niceTop(900, true)).toBe(1000);
  });
  it("arrotonda i numeri normali", () => {
    expect(niceTop(144)).toBe(200);
    expect(niceTop(37)).toBe(40);
    expect(niceTop(0)).toBe(1);
  });
  it("non resta mai sotto il valore", () => {
    for (const v of [1, 3.3, 17, 99, 101, 12345]) expect(niceTop(v)).toBeGreaterThanOrEqual(v);
  });
});
