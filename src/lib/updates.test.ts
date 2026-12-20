import { describe, expect, it } from "vitest";
import { isFirmware } from "./updates";

describe("isFirmware", () => {
  it("riconosce firmware, BIOS, UEFI e microcodice", () => {
    expect(isFirmware("System Firmware Update - 1.2.3", "Driver")).toBe(true);
    expect(isFirmware("Aggiornamento del BIOS", "")).toBe(true);
    expect(isFirmware("Realtek Audio", "UEFI Drivers")).toBe(true);
    expect(isFirmware("Intel Corporation - Processor - Microcode Update", "Driver")).toBe(true);
  });
  it("non confonde aggiornamenti normali e driver", () => {
    expect(isFirmware("Aggiornamento cumulativo 2026-12 per Windows 11", "Aggiornamenti di sicurezza")).toBe(false);
    expect(isFirmware("NVIDIA - Display - 32.0.15.7", "Driver")).toBe(false);
  });
});
