import { describe, expect, it } from "vitest";
import { diskTile, gameTile, pcTile, routineTile, shortCpu, shortGpu, uptime } from "./homeTiles";
import type { AutoCheckInfo, GpuInfo, Inventory, Volume } from "./types";

const GB = 1024 ** 3;
const NOW = Date.UTC(2026, 11, 22, 18);
const HOUR = 3600e3;

const gpu = (name: string, vram: number | null, integrated: boolean | null): GpuInfo => ({ name, vram_bytes: vram, is_integrated: integrated } as unknown as GpuInfo);
const vol = (mount: string, total: number, free: number, removable = false): Volume => ({ mount, label: "", fs: "NTFS", total_bytes: total, free_bytes: free, removable, kind: "", disk_number: 0 });
const inv = (over: Record<string, unknown>): Inventory =>
  ({ cpu: { name: "" }, gpus: [], memory: { total_bytes: 0 }, os: { caption: "", last_boot_ms: null }, volumes: [], ...over } as unknown as Inventory);
const fmt = (n: number) => `${Math.round(n / GB)} GB`;

describe("nomi accorciati", () => {
  it("toglie marchi, frequenza e grafica integrata dal processore", () => {
    expect(shortCpu("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz")).toBe("Intel Core i7-9700K");
    expect(shortCpu("AMD Ryzen 7 5800X3D 8-Core Processor")).toBe("AMD Ryzen 7 5800X3D");
    expect(shortCpu("AMD Ryzen 5 5600G with Radeon Graphics")).toBe("AMD Ryzen 5 5600G");
    expect(shortCpu("13th Gen Intel(R) Core(TM) i5-13600KF")).toBe("Intel Core i5-13600KF");
    expect(shortCpu("  ")).toBe("");
  });
  it("toglie i marchi dalla scheda video", () => {
    expect(shortGpu("NVIDIA GeForce RTX 4070")).toBe("NVIDIA GeForce RTX 4070");
    expect(shortGpu("AMD Radeon(TM) RX 6700 XT")).toBe("AMD Radeon RX 6700 XT");
  });
});

describe("da quanto è acceso", () => {
  it("dice ore o giorni, e niente se non si sa", () => {
    expect(uptime(NOW - 10 * 60e3, NOW)).toBe("acceso da poco");
    expect(uptime(NOW - 1 * HOUR, NOW)).toBe("acceso da 1 ora");
    expect(uptime(NOW - 5 * HOUR, NOW)).toBe("acceso da 5 ore");
    expect(uptime(NOW - 30 * HOUR, NOW)).toBe("acceso da 1 giorno");
    expect(uptime(NOW - 75 * HOUR, NOW)).toBe("acceso da 3 giorni");
    expect(uptime(null, NOW)).toBeNull();
  });
});

describe("riquadro Il tuo PC", () => {
  it("sceglie la scheda dedicata con più memoria e arrotonda la RAM", () => {
    const t = pcTile(inv({
      cpu: { name: "AMD Ryzen 7 7800X3D 8-Core Processor" },
      gpus: [gpu("AMD Radeon(TM) Graphics", 512e6, true), gpu("NVIDIA GeForce GTX 1650", 4 * GB, false), gpu("NVIDIA GeForce RTX 4070", 12 * GB, false)],
      memory: { total_bytes: 31.9 * GB },
      os: { caption: "Microsoft Windows 11 Pro", last_boot_ms: NOW - 50 * HOUR },
    }), NOW);
    expect(t).toEqual({ gpu: "NVIDIA GeForce RTX 4070", cpu: "AMD Ryzen 7 7800X3D", ram: "32 GB di RAM", foot: "Windows 11 Pro · acceso da 2 giorni" });
  });
  it("con la sola scheda integrata usa quella; i dati mancanti restano null", () => {
    const t = pcTile(inv({ gpus: [gpu("Intel(R) UHD Graphics 630", null, true)] }), NOW);
    expect(t).toEqual({ gpu: "Intel UHD Graphics 630", cpu: null, ram: null, foot: "" });
  });
  it("ignora l'adattatore di base di Windows", () => {
    const t = pcTile(inv({ gpus: [gpu("Microsoft Basic Display Adapter", null, null)] }), NOW);
    expect(t.gpu).toBeNull();
  });
});

describe("riquadro Dischi", () => {
  it("mostra fino a 3 dischi fissi, colora i quasi pieni e somma il libero", () => {
    const t = diskTile([
      vol("D:", 1000 * GB, 400 * GB), vol("C:", 500 * GB, 40 * GB), vol("E:", 100 * GB, 12 * GB),
      vol("F:", 200 * GB, 100 * GB), vol("G:", 64 * GB, 60 * GB, true), vol("R:", 0.5 * GB, 0.1 * GB),
    ], fmt);
    expect(t?.rows.map((r) => [r.mount, r.usedPct, r.tone])).toEqual([["C:", 92, "crit"], ["D:", 60, "accent"], ["E:", 88, "warn"]]);
    expect(t?.more).toBe(1);
    expect(t?.foot).toBe("552 GB liberi in tutto");
  });
  it("senza dischi fissi non c'è riquadro", () => {
    expect(diskTile([vol("G:", 64 * GB, 60 * GB, true)], fmt)).toBeNull();
  });
});

describe("riquadro Giochi", () => {
  const s = (game: string, started: number, fps: number | null) => ({ game, started_ms: started, summary: { fps_available: fps != null, avg_fps: fps } });
  it("usa l'ultima partita registrata", () => {
    expect(gameTile([s("Fortnite", NOW - 50 * HOUR, 90), s("Valorant", NOW - 2 * HOUR, 143.6)], [], NOW)).toEqual({ kind: "last", game: "Valorant", fps: 144, when: "2 ore fa" });
  });
  it("senza FPS misurati non inventa un numero", () => {
    expect(gameTile([s("Valorant", NOW - 2 * HOUR, null)], [], NOW)).toEqual({ kind: "last", game: "Valorant", fps: null, when: "2 ore fa" });
  });
  it("senza partite dice quanti giochi ha trovato, o niente", () => {
    const g = (launcher: string) => ({ launcher });
    expect(gameTile([], [g("steam"), g("riot"), g("steam"), g("epic")], NOW)).toEqual({ kind: "found", count: 4, from: "Su Steam, Riot e Epic" });
    expect(gameTile([], [g("steam")], NOW)).toEqual({ kind: "found", count: 1, from: "Su Steam" });
    expect(gameTile([], [g("altro")], NOW)).toEqual({ kind: "found", count: 1, from: "" });
    expect(gameTile([], [], NOW)).toEqual({ kind: "none" });
  });
});

describe("riquadro Controllo settimanale", () => {
  const info = (enabled: boolean, last: AutoCheckInfo["last"] = null): AutoCheckInfo => ({ config: { enabled, weekday: 0, hour: 18 }, last });
  it("attivo: giorno e ora", () => {
    expect(routineTile(info(true))).toEqual({ on: true, big: "Domenica alle 18:00" });
  });
  it("spento lo dice", () => {
    expect(routineTile(info(false))).toEqual({ on: false, big: "Spento" });
    expect(routineTile(null)).toBeNull();
  });
});
