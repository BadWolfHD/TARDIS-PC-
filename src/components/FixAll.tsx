import { useState } from "react";
import { call } from "../lib/api";
import { useApp } from "../lib/store";
import type { ActionInfo, ApplyOutcome } from "../lib/types";
import { RestoreOption } from "./RestorePoint";
import { Btn, Modal, Notice } from "./ui";

type RowState = "wait" | "run" | "ok" | "fail";
interface Row { a: ActionInfo; state: RowState; msg?: string }

/** «Sistema N cose»: mostra cosa cambia, chiede conferma, poi applica una alla volta con l'esito vero di ognuna. */
export function FixAllModal({ actions, onClose, onDone }: { actions: ActionInfo[]; onClose: () => void; onDone: () => void }) {
  const { info } = useApp();
  const [restore, setRestore] = useState(false);
  const [rows, setRows] = useState<Row[]>(() => actions.map((a) => ({ a, state: "wait" })));
  const [phase, setPhase] = useState<"confirm" | "running" | "done">("confirm");
  const set = (i: number, p: Partial<Row>) => setRows((rs) => rs.map((r, j) => (j === i ? { ...r, ...p } : r)));

  const start = async () => {
    setPhase("running");
    for (let i = 0; i < actions.length; i++) {
      const a = actions[i];
      set(i, { state: "run" });
      try {
        // Il punto di ripristino si chiede una volta sola, alla prima: Windows ne accetta uno ogni 24 ore.
        const r = await call<ApplyOutcome>("optimizer_apply", { action_id: a.id, target: a.target, confirmed: true, restore_point: restore && i === 0 });
        set(i, { state: r.ok ? "ok" : "fail", msg: r.message });
      } catch (e) {
        set(i, { state: "fail", msg: e instanceof Error ? e.message : String(e) });
      }
    }
    setPhase("done");
    onDone();
  };

  const okN = rows.filter((r) => r.state === "ok").length;
  const failN = rows.filter((r) => r.state === "fail").length;
  const needRestart = rows.some((r) => r.state === "ok" && r.a.requires_restart);
  return (
    <Modal
      title={phase === "done" ? "Fatto" : `Sistema ${actions.length} ${actions.length === 1 ? "cosa" : "cose"}`}
      wide
      onClose={phase === "running" ? () => undefined : onClose}
      footer={
        phase === "confirm" ? (
          <>
            <Btn onClick={onClose}>Annulla</Btn>
            <Btn variant="primary" onClick={start} disabled={!info?.is_windows}>Conferma e sistema</Btn>
          </>
        ) : phase === "done" ? (
          <Btn variant="primary" onClick={onClose}>Chiudi</Btn>
        ) : (
          <Btn busy disabled>Sto sistemando…</Btn>
        )
      }
    >
      {phase === "confirm" && (
        <>
          <Notice kind="info" title="Solo interventi sicuri e annullabili">Prima di ogni modifica Cobalto salva com'era, così puoi tornare indietro da «Ottimizzazione» → Cronologia. Nulla parte finché non confermi.</Notice>
          <RestoreOption checked={restore} onChange={setRestore} />
        </>
      )}
      <ul className="fix-list">
        {rows.map((r) => (
          <li key={`${r.a.id}:${r.a.target ?? ""}`} className={`fix-row ${r.state}`}>
            <span className="fix-ico" aria-hidden>{r.state === "run" ? <span className="spinner" /> : r.state === "ok" ? "✓" : r.state === "fail" ? "!" : <i />}</span>
            <div className="fix-text">
              <strong>{r.a.title}</strong>
              <span className="dim sm">{r.state === "wait" ? r.a.changes : r.msg ?? r.a.changes}</span>
            </div>
          </li>
        ))}
      </ul>
      {phase === "done" && (
        <>
          <p style={{ margin: 0 }}>{failN === 0 ? `Sistemate ${okN} su ${rows.length}.` : `Sistemate ${okN} su ${rows.length}; ${failN} non riuscite (vedi sopra il motivo).`}</p>
          {needRestart && <p className="dim sm" style={{ margin: 0 }}>Per applicare del tutto qualche modifica serve riavviare Windows.</p>}
        </>
      )}
    </Modal>
  );
}
