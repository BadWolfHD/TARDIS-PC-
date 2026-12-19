import { describe, expect, it } from "vitest";
import { ago, bytes, clamp, DASH, duration, freePct, mhz, num, pct, safeName, temp } from "./format";

describe("formattazione", () => {
  it("un dato assente non diventa mai zero", () => {
    expect(num(null)).toBe(DASH);
    expect(pct(undefined)).toBe(DASH);
    expect(temp(null)).toBe(DASH);
    expect(temp(Number.NaN)).toBe(DASH);
    expect(bytes(null)).toBe(DASH);
  });
  it("formatta byte, frequenze e percentuali", () => {
    expect(bytes(0)).toBe("0 B");
    expect(bytes(1536)).toBe("1,5 KB");
    expect(bytes(5 * 1024 ** 3)).toBe("5 GB");
    expect(mhz(3600)).toBe("3,6 GHz");
    expect(mhz(800)).toBe("800 MHz");
    expect(pct(12.34, 1)).toBe("12,3%");
    expect(temp(71.4)).toBe("71 °C");
  });
  it("durate e tempi relativi", () => {
    expect(duration(75)).toBe("1 min 15 s");
    expect(duration(3 * 3600 + 120)).toBe("3 h 2 min");
    expect(ago(1_000_000, 1_000_000 + 10_000)).toBe("adesso");
    expect(ago(0, 3 * 3600 * 1000)).toBe("3 ore fa");
    expect(ago(0, 2 * 86400 * 1000)).toBe("2 giorni fa");
  });
  it("spazio libero e clamp", () => {
    expect(freePct(0, 0)).toBeNull();
    expect(freePct(200, 50)).toBe(25);
    expect(clamp(150, 0, 100)).toBe(100);
  });
  it("nomi file sicuri", () => {
    expect(safeName("PC di Marco/..\\x")).toBe("PC-di-Marco-..-x");
    expect(safeName("***")).toBe("file");
  });
});
