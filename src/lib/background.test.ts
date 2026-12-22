import { describe, expect, it } from "vitest";
import { autoCheckSummary, WEEKDAYS } from "./background";

const gb = (n: number) => `${(n / 1e9).toFixed(1).replace(".", ",")} GB`;
const when = () => "lunedì alle 9:00";

describe("autoCheckSummary", () => {
  it("non ancora fatto", () => {
    expect(autoCheckSummary(null, gb, when)).toBe("Non l'ho ancora fatto.");
  });
  it("cose da guardare e spazio da liberare", () => {
    expect(autoCheckSummary({ ts: 1, total: 82, todo: 2, freeable_bytes: 1.2e9 }, gb, when)).toBe("Ultimo: lunedì alle 9:00 · voto 82 · 2 cose da guardare · 1,2 GB da liberare");
    expect(autoCheckSummary({ ts: 1, total: null, todo: 1, freeable_bytes: null }, gb, when)).toBe("Ultimo: lunedì alle 9:00 · 1 cosa da guardare");
  });
  it("niente da guardare; lo spazio piccolo non si cita", () => {
    expect(autoCheckSummary({ ts: 1, total: 95, todo: 0, freeable_bytes: 2e8 }, gb, when)).toBe("Ultimo: lunedì alle 9:00 · voto 95 · niente da guardare");
  });
});

describe("WEEKDAYS", () => {
  it("da lunedì a domenica, con i numeri di Date.getDay()", () => {
    expect(WEEKDAYS.map((d) => d.value)).toEqual([1, 2, 3, 4, 5, 6, 0]);
    expect(WEEKDAYS[6].label).toBe("Domenica");
  });
});
