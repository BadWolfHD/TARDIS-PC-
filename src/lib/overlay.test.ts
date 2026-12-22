import { describe, expect, it } from "vitest";
import { overlayView } from "./overlay";
import type { LiveSample, RecorderStatus } from "./types";

const sensor = (value: number | null) => ({ value, source: null, confidence: null, note: null });
const gpu = (name: string, util: number | null, temp: number | null, mem = 8192) => ({ name, vendor: "", util_pct: util, temp_c: temp, mem_used_mb: null, mem_total_mb: mem, core_mhz: null, power_w: null, fan_pct: null }) as LiveSample["gpus"][number];
const sample = (over: Partial<LiveSample> = {}): LiveSample => ({
  ts_ms: 0, cpu_pct: 41.6, cpu_max_core_pct: 80, cpu_per_core: [], cpu_freq_mhz: sensor(null), cpu_temp_c: sensor(67.4), cpu_power_w: sensor(null),
  mem_used_mb: 11264, mem_total_mb: 16384, mem_avail_mb: 5120, swap_used_mb: 0, swap_total_mb: 0, gpus: [gpu("RTX 4070", 97, 71)],
  net_rx_bps: 0, net_tx_bps: 0, disk_read_bps: 0, disk_write_bps: 0, ...over,
});
const rec = (over: Partial<RecorderStatus> = {}): RecorderStatus => ({ active: true, id: "1", game: "Valorant", process: "x", elapsed_s: 30, game_seen: true, fps_available: true, fps_note: "", last_fps: 143.6, frames: 1, ...over });

describe("overlayView", () => {
  it("mostra CPU, scheda video e RAM con le temperature", () => {
    const v = overlayView(sample(), null);
    expect(v.title).toBe("Cobalto");
    expect(v.fps).toBeNull();
    expect(v.rows).toEqual([
      { k: "cpu", label: "CPU", value: "42%", extra: "67 °C", hot: false },
      { k: "gpu", label: "GPU", value: "97%", extra: "71 °C", hot: false },
      { k: "ram", label: "RAM", value: "69%", extra: null, hot: false },
    ]);
  });
  it("durante una registrazione mostra il gioco e gli FPS", () => {
    const v = overlayView(sample(), rec());
    expect(v.title).toBe("Valorant");
    expect(v.fps).toBe(144);
    expect(overlayView(sample(), rec({ last_fps: null })).fps).toBeNull();
    expect(overlayView(sample(), rec({ active: false })).title).toBe("Cobalto");
  });
  it("segna le temperature alte e salta i valori che mancano", () => {
    const v = overlayView(sample({ cpu_temp_c: sensor(null), gpus: [gpu("iGPU", null, null, 512), gpu("RTX", 50, 86)] }), null);
    expect(v.rows[0]).toEqual({ k: "cpu", label: "CPU", value: "42%", extra: null, hot: false });
    expect(v.rows[1]).toEqual({ k: "gpu", label: "GPU", value: "50%", extra: "86 °C", hot: true });
    expect(overlayView(sample({ gpus: [] }), null).rows.map((r) => r.k)).toEqual(["cpu", "ram"]);
    expect(overlayView(sample({ cpu_temp_c: sensor(95) }), null).rows[0].hot).toBe(true);
  });
  it("senza dati dice che aspetta", () => {
    expect(overlayView(null, null)).toEqual({ title: "Cobalto", fps: null, rows: [] });
  });
});
