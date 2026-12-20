import type { ActionInfo } from "./types";

/** Quali interventi si possono sistemare tutti insieme: solo livelli A/B (sicuro, consigliato), annullabili e che non chiedono permessi che non abbiamo. */
export function bulkEligible(actions: ActionInfo[], isAdmin: boolean): ActionInfo[] {
  return actions.filter((a) => a.state === "applicable" && (a.tier === "A" || a.tier === "B") && a.reversible && (!a.requires_admin || isAdmin));
}
