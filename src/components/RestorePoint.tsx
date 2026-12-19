import { useEffect, useState } from "react";
import { call } from "../lib/api";
import { ago, dateTime } from "../lib/format";
import { useAction, useApp } from "../lib/store";
import type { RestoreOutcome, RestoreStatus } from "../lib/types";
import { Badge, Btn } from "./ui";

/** Stato dei punti di ripristino di Windows (solo lettura). `null` = non leggibile qui. */
export function useRestoreStatus() {
  const { info, isLocal } = useApp();
  const [st, setSt] = useState<RestoreStatus | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (!isLocal || !info?.is_windows) return;
    let off = false;
    call<RestoreStatus>("restore_status", {}).then((r) => !off && setSt(r)).catch(() => !off && setSt(null));
    return () => { off = true; };
  }, [isLocal, info?.is_windows, tick]);
  return { st, reload: () => setTick((t) => t + 1) };
}

/** Casella «crea prima un punto di ripristino». Disattivata (con il motivo) quando Windows non lo permetterebbe. */
export function RestoreOption({ checked, onChange }: { checked: boolean; onChange: (v: boolean) => void }) {
  const { info } = useApp();
  const { st } = useRestoreStatus();
  if (!info?.is_windows) return null;
  const noAdmin = !info.is_admin;
  const blocked = noAdmin;
  const last = st?.readable && st.last_ms ? `l'ultimo è di ${ago(st.last_ms)}` : st?.readable ? "non ne risultano" : null;
  return (
    <label className="switch" style={blocked ? { opacity: 0.7 } : undefined}>
      <input type="checkbox" checked={checked && !blocked} disabled={blocked} onChange={(e) => onChange(e.target.checked)} />
      <span>
        <strong>Crea prima un punto di ripristino di Windows</strong>
        <br />
        <span className="dim sm">
          {blocked ? "Serve avviare Cobalto come amministratore." : "Se qualcosa va storto puoi tornare indietro da «Ripristino configurazione di sistema»."}
          {last && ` Adesso: ${last}.`} Windows ne accetta uno ogni 24 ore: se ce n'è già uno recente, resta valido quello.
        </span>
      </span>
    </label>
  );
}

/** Barra per creare un punto di ripristino a mano. */
export function RestorePointBar() {
  const { info } = useApp();
  const { st, reload } = useRestoreStatus();
  const { busy, run } = useAction();
  const [out, setOut] = useState<RestoreOutcome | null>(null);
  if (!info?.is_windows) return null;
  const create = () =>
    run("rp", async () => {
      const r = await call<RestoreOutcome>("restore_create", { confirmed: true, reason: "manuale" });
      setOut(r);
      reload();
    });
  return (
    <div className="row" style={{ gap: 10 }}>
      <strong>Punto di ripristino</strong>
      {st?.readable ? (st.last_ms ? <Badge kind="ok" title={dateTime(st.last_ms)}>ultimo: {ago(st.last_ms)}</Badge> : <Badge kind="warn">nessuno trovato</Badge>) : <Badge kind="na" title={st?.error ?? undefined}>stato non leggibile</Badge>}
      <Btn small onClick={create} busy={busy === "rp"} disabled={!info.is_admin} title={info.is_admin ? "Crea ora un punto di ripristino di Windows" : "Serve avviare Cobalto come amministratore"}>Crea ora</Btn>
      {out && <span className={`sm ${out.created || out.already_recent ? "dim" : ""}`}>{out.message}</span>}
    </div>
  );
}
