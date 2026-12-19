import { describe, expect, it } from "vitest";
import { causeKind, CAUSE_STATUS_LABEL, VERDICT_COLOR } from "./verdict";
import type { VerdictCause } from "./types";

const cause = (status: VerdictCause["status"], severities: ("critical" | "warning" | "info")[] = []): VerdictCause => ({
  id: "wear", label: "x", question: "y", status, summary: "", ok: [], missing: [],
  findings: severities.map((severity, i) => ({ id: String(i), title: "t", summary: "", severity, real: true, evidence: [], todo: [], source: "salute" as const })),
});

describe("verdict helpers", () => {
  it("colora in rosso solo un problema critico, altrimenti arancio", () => {
    expect(causeKind(cause("supported", ["critical"]))).toBe("crit");
    expect(causeKind(cause("supported", ["warning"]))).toBe("warn");
  });
  it("«non trovato» è verde, «da verificare» è informativo, «non so» è neutro", () => {
    expect(causeKind(cause("not_supported"))).toBe("ok");
    expect(causeKind(cause("possible", ["info"]))).toBe("info");
    expect(causeKind(cause("unknown"))).toBe("na");
  });
  it("ogni causa ha un'etichetta per ogni stato e ogni esito ha un colore", () => {
    for (const id of ["wear", "limit", "fixable"] as const) {
      for (const st of ["supported", "possible", "not_supported", "unknown"] as const) expect(CAUSE_STATUS_LABEL[id][st].length).toBeGreaterThan(2);
    }
    for (const k of ["fault", "mixed", "limit", "fixable", "check", "fine", "unknown"] as const) expect(VERDICT_COLOR[k]).toMatch(/^#[0-9a-f]{6}$/);
  });
});
