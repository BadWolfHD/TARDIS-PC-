import { describe, expect, it } from "vitest";
import { diskHealth } from "./disks";

describe("diskHealth", () => {
  it("traduce gli stati di Windows e colora l'avviso in giallo, non in rosso", () => {
    expect(diskHealth("Healthy")).toEqual({ label: "Sano", kind: "ok" });
    expect(diskHealth("Warning")).toEqual({ label: "Avviso", kind: "warn" });
    expect(diskHealth("Unhealthy")).toEqual({ label: "Non sano", kind: "crit" });
    expect(diskHealth("unknown")).toEqual({ label: "Sconosciuto", kind: "na" });
  });
  it("un valore sconosciuto resta com'è e neutro; l'assenza resta assenza", () => {
    expect(diskHealth("Degraded")).toEqual({ label: "Degraded", kind: "na" });
    expect(diskHealth("")).toBeNull();
    expect(diskHealth(null)).toBeNull();
    expect(diskHealth(undefined)).toBeNull();
  });
});
