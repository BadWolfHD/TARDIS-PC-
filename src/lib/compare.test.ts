import { describe, expect, it } from "vitest";
import { alignBySecond, compareMetric, compareSessions, CMP_METRICS, headline } from "./compare";
import type { SessionSummary } from "./types";

const base = (o: Partial<SessionSummary> = {}): SessionSummary => ({
  duration_s: 60, fps_available: true, fps_note: "", frames: 3600, avg_fps: 100, min_fps: 70, low1_fps: 80, low01_fps: 60,
  frametime_avg_ms: 10, frametime_p99_ms: 12.5, frametime_max_ms: 30, stutters: 4, stutter_share_pct: 0.1,
  cpu_avg: 50, cpu_max: 80, cpu_core_max_avg: 60, gpu_util_avg: 90, gpu_util_max: 99, ram_pct_avg: 60, ram_pct_max: 65, swap_peak_mb: 0,
  cpu_temp_max: 70, gpu_temp_max: 72, cpu_freq_avg: 4000, gpu_throttle: [], gpu_slowdown_c: null, gpu_max_operating_c: null, drops: [], anomalies: [], ...o,
});
const row = (id: string, a: SessionSummary, b: SessionSummary) => compareMetric(CMP_METRICS.find((m) => m.id === id)!, a, b);

describe("compare", () => {
  it("più FPS è meglio, più frame time è peggio, e sotto il 3% è «simile»", () => {
    expect(row("avg", base(), base({ avg_fps: 120 })).state).toBe("better");
    expect(row("avg", base(), base({ avg_fps: 80 })).state).toBe("worse");
    expect(row("avg", base(), base({ avg_fps: 102 })).state).toBe("same");
    expect(row("p99", base(), base({ frametime_p99_ms: 20 })).state).toBe("worse");
    expect(row("avg", base(), base({ avg_fps: 120 })).relPct).toBeCloseTo(20, 9);
  });

  it("una misura che manca in una delle due non si confronta e non diventa zero", () => {
    const r = row("low01", base(), base({ low01_fps: null }));
    expect(r.state).toBe("na");
    expect(r.diff).toBeNull();
    expect(row("low01", base({ low01_fps: undefined }), base()).state).toBe("na");
    const noFps = base({ fps_available: false, avg_fps: null, stutters: 0, stutter_share_pct: null });
    expect(row("stut", base(), noFps).state).toBe("na");
    expect(row("share", base(), noFps).state).toBe("na");
  });

  it("scatti e temperature usano soglie assolute, non percentuali", () => {
    expect(row("stut", base({ stutters: 0 }), base({ stutters: 2 })).state).toBe("worse");
    expect(row("stut", base({ stutters: 0 }), base({ stutters: 0 })).state).toBe("same");
    expect(row("tcpu", base(), base({ cpu_temp_max: 71 })).state).toBe("same");
    expect(row("tcpu", base(), base({ cpu_temp_max: 78 })).state).toBe("worse");
    expect(row("tcpu", base({ cpu_temp_max: 78 }), base()).state).toBe("better");
  });

  it("CPU e GPU medie sono solo informative: non sono né meglio né peggio", () => {
    expect(row("cpu", base(), base({ cpu_avg: 90 })).state).toBe("info");
    expect(row("gpu", base(), base({ gpu_util_avg: null })).state).toBe("na");
  });

  it("la frase di sintesi conta le misure chiave e non promette nulla senza dati", () => {
    const better = headline(compareSessions(base(), base({ avg_fps: 130, low1_fps: 100, low01_fps: 80, frametime_p99_ms: 9, stutter_share_pct: 0.0 })));
    expect(better.kind).toBe("ok");
    expect(better.text).toContain("5 meglio, 0 peggio");
    expect(headline(compareSessions(base(), base())).kind).toBe("info");
    const worse = headline(compareSessions(base(), base({ avg_fps: 60, low1_fps: 40 })));
    expect(worse.kind).toBe("warn");
    expect(worse.text).toContain("0 meglio, 2 peggio");
    const mixed = headline(compareSessions(base(), base({ avg_fps: 130, low1_fps: 40 })));
    expect(mixed.kind).toBe("info");
    expect(mixed.text).toContain("Risultato misto");
    const none = base({ fps_available: false, avg_fps: null, min_fps: null, low1_fps: null, low01_fps: null, frametime_p99_ms: null, stutter_share_pct: null });
    expect(headline(compareSessions(none, none)).kind).toBe("na");
  });

  it("allinea le serie per secondo e lascia vuoti i secondi che una sessione non ha", () => {
    const r = alignBySecond([{ t: 0, v: 60 }, { t: 1, v: 61 }, { t: 2, v: null }], [{ t: 0, v: 50 }, { t: 4, v: 55 }]);
    expect(r.times).toEqual([0, 1, 2, 3, 4]);
    expect(r.a).toEqual([60, 61, null, null, null]);
    expect(r.b).toEqual([50, null, null, null, 55]);
    expect(alignBySecond([], []).times).toEqual([]);
  });
});
