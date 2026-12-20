import type { Kind } from "../components/ui";
import type { CauseStatus, Solution, VerdictCause, VerdictKind } from "./types";

/** Il tipo di una soluzione, con il nome che vede l'utente. */
export const SOL_KIND: Record<Solution["kind"], string> = { subito: "Subito", manutenzione: "Manutenzione", hardware: "Hardware" };

// Un colore per esito: rosso = guasto, arancio = da controllare, blu = potenza, verde acqua = si sistema, verde = tutto bene.
export const VERDICT_COLOR: Record<VerdictKind, string> = { fault: "#8c2234", mixed: "#8f4f0c", limit: "#1d4f91", fixable: "#0e6262", check: "#8f4f0c", fine: "#3f6b1f", unknown: "#3a3a46" };

export const CAUSE_STATUS_LABEL: Record<VerdictCause["id"], Record<CauseStatus, string>> = {
  wear: { supported: "Segni trovati", possible: "Da verificare", not_supported: "Nessun segno", unknown: "Non so" },
  limit: { supported: "Al limite", possible: "Indizi", not_supported: "Non è il limite", unknown: "Serve una partita" },
  fixable: { supported: "Da correggere", possible: "Da controllare", not_supported: "Niente da fare", unknown: "Non so" },
};

export function causeKind(c: VerdictCause): Kind {
  if (c.status === "supported") return c.findings.some((f) => f.severity === "critical") ? "crit" : "warn";
  return c.status === "possible" ? "info" : c.status === "not_supported" ? "ok" : "na";
}
