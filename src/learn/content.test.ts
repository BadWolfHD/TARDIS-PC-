import { describe, expect, it } from "vitest";
import { LEARN, learnEntry, learnSearch } from "./content";

describe("Learn Mode", () => {
  it("ogni voce ha identificativo univoco e tutti i campi compilati", () => {
    const ids = new Set(LEARN.map((e) => e.id));
    expect(ids.size).toBe(LEARN.length);
    for (const e of LEARN) {
      for (const k of ["title", "short", "what", "why", "normal", "worry", "todo"] as const) expect(e[k].length, `${e.id}.${k}`).toBeGreaterThan(0);
    }
  });
  it("copre tutti gli identificativi usati dal nucleo nei controlli di salute", () => {
    const used = ["smart", "windows_update", "driver", "antivirus", "whea", "ram_usage", "power_plan", "disk_space", "crash", "uptime", "uac", "throttling", "secure_boot", "hdd_ssd", "firewall", "cpu_usage", "ssd_wear", "gpu_temp", "disk_temp", "cpu_temp"];
    for (const id of used) expect(learnEntry(id), id).toBeTruthy();
  });
  it("la frase contestuale non inventa dati quando mancano", () => {
    const e = learnEntry("cpu_temp")!;
    expect(e.ctx!({ inv: null, live: null })).toMatch(/non è disponibile/);
    expect(learnEntry("uptime")!.ctx!({ inv: null, live: null })).toBeNull();
  });
  it("la ricerca trova per titolo", () => {
    expect(learnSearch("temperatura").some((e) => e.id === "cpu_temp")).toBe(true);
    expect(learnSearch("zzzzzz")).toHaveLength(0);
  });
});
