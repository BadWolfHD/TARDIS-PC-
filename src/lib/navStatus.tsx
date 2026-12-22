import type { ReactNode } from "react";
import { Badge } from "../components/ui";
import { useCall } from "./store";
import type { MaintItem, Trends } from "./types";

/** Stato breve da mostrare sui riquadri delle sezioni («2 da guardare», «1 da rifare»): solo da misure vere, mai inventato. */
export function useNavBadges(isLocal: boolean): Record<string, ReactNode> {
  const trends = useCall<Trends>(isLocal ? "history_get" : null, {}, { every: 120000 });
  const maint = useCall<MaintItem[]>(isLocal ? "maintenance_get" : null, {});
  const out: Record<string, ReactNode> = {};
  const watch = (trends.data?.metrics ?? []).filter((m) => m.state === "watch").length;
  const due = (maint.data ?? []).filter((m) => m.state === "due").length;
  if (watch > 0) out.trends = <Badge kind="warn">{watch} da guardare</Badge>;
  if (due > 0) out.maintenance = <Badge kind="warn">{due} da rifare</Badge>;
  return out;
}
