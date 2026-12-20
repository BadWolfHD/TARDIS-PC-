// Stato di salute di un disco come lo dichiara Windows (HealthStatus), in italiano.
// Un valore che non conosciamo resta com'è e neutro: non lo trasformiamo in un giudizio.

export type DiskHealthKind = "ok" | "warn" | "crit" | "na";

export function diskHealth(raw: string | null | undefined): { label: string; kind: DiskHealthKind } | null {
  const t = (raw ?? "").trim();
  if (!t) return null;
  switch (t.toLowerCase()) {
    case "healthy": return { label: "Sano", kind: "ok" };
    case "warning": return { label: "Avviso", kind: "warn" };
    case "unhealthy": return { label: "Non sano", kind: "crit" };
    case "unknown": return { label: "Sconosciuto", kind: "na" };
    default: return { label: t, kind: "na" };
  }
}
