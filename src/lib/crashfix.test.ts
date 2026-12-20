import { describe, expect, it } from "vitest";
import { parseDone, serializeDone, sinceLastStep } from "./crashfix";

const DAY = 86400000;
const rep = (b: number[], p: number[], d: number[]) => ({ bugchecks: b.map((ms) => ({ ms, code: "0x1", params: [], name: "", meaning: "", area: "", dump: "" })), power_losses: p, display_resets: d });

describe("crashfix", () => {
  it("salva e rilegge i passi fatti, scartando le voci rotte", () => {
    const m = { updates: 1_700_000_000_000, memory: 1_700_000_100_000 };
    expect(parseDone(serializeDone(m))).toEqual(m);
    expect(parseDone("updates:abc,:5,memory:1700000000000")).toEqual({ memory: 1_700_000_000_000 });
    expect(parseDone(undefined)).toEqual({});
  });
  it("senza passi segnati non dice nulla", () => {
    expect(sinceLastStep(rep([1], [2], [3]), {}, Date.now())).toBeNull();
  });
  it("conta solo gli arresti dopo l'ultimo passo e non dichiara mai «risolto» troppo presto", () => {
    const now = 100 * DAY;
    const done = { updates: 50 * DAY, memory: 98 * DAY };
    const r = sinceLastStep(rep([60 * DAY, 99 * DAY], [70 * DAY], []), done, now)!;
    expect(r.count).toBe(1);
    expect(r.state).toBe("again");
    const quiet = sinceLastStep(rep([60 * DAY], [], []), { updates: 80 * DAY }, now)!;
    expect(quiet).toMatchObject({ count: 0, days: 20, state: "quiet" });
    const early = sinceLastStep(rep([], [], []), { updates: 98 * DAY }, now)!;
    expect(early.state).toBe("early");
  });
});
