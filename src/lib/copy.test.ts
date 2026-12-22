import { describe, expect, it } from "vitest";
import { PAGE_SUB, words } from "./copy";
import { HELP, helpFor } from "./help";
import { NAV, TABS } from "../nav";

describe("testi corti", () => {
  it("ogni sottotitolo di pagina sta in 8 parole", () => {
    for (const [page, s] of Object.entries(PAGE_SUB)) expect(words(s), `${page}: «${s}»`).toBeLessThanOrEqual(8);
  });
  it("ogni pagina con un sottotitolo ha anche il suo «?», dove vanno le spiegazioni lunghe", () => {
    for (const page of Object.keys(PAGE_SUB)) expect(helpFor(page, ""), page).not.toBe(HELP.default);
  });
  it("le frasi tolte dalle pagine restano nel «?»", () => {
    expect(HELP.trends.notes?.join(" ")).toContain("registra solo mentre è aperto");
    expect(HELP.tidy.notes?.join(" ")).toContain("non cancella nulla da solo");
    expect(HELP.hardware.notes?.join(" ")).toContain("non lo indovina");
    expect(HELP.monitor.notes?.join(" ")).toContain("non viene disegnato come zero");
  });
  it("le descrizioni del menu e dei riquadri stanno in 8 parole", () => {
    for (const t of TABS) expect(words(t.blurb), t.id).toBeLessThanOrEqual(8);
    for (const n of NAV) expect(words(n.blurb), n.id).toBeLessThanOrEqual(8);
  });
  it("words conta le parole vere", () => {
    expect(words("  Dischi, spazio e   pulizia ")).toBe(4);
    expect(words("")).toBe(0);
  });
});
