import { useState } from "react";
import { call } from "../lib/api";
import { dateTime } from "../lib/format";
import { errText } from "../lib/store";
import type { RestoreAllResult, TuneApplyResult, TunePlan } from "../lib/types";
import { NvAppGuide } from "./NvApp";
import { RestoreOption } from "./RestorePoint";
import { Btn, Modal, Notice } from "./ui";

interface Step { what: string; ok: boolean; message: string }

const KIND_LABEL: Record<string, string> = { files: "File del gioco", gpu_pref: "Scheda video di Windows", nvidia: "Profilo del driver NVIDIA (vecchio)" };

function StepList({ steps }: { steps: Step[] }) {
  return (
    <ul className="step-list">
      {steps.map((s) => (
        <li key={s.what}>
          <span className={`mark ${s.ok ? "ok" : "warn"}`} aria-hidden />
          <span><strong>{KIND_LABEL[s.what] ?? s.what}</strong>{" "}<span className="dim sm">{s.ok ? "" : "non riuscito · "}{s.message}</span></span>
        </li>
      ))}
    </ul>
  );
}

/** «Ottimizza per questo PC»: una sola finestra, ogni parte si sceglie. Il driver NVIDIA non viene toccato: le due voci si cambiano nell'app NVIDIA. */
export function OptimizeSheet({ p, onClose, onDone }: { p: TunePlan; onClose: () => void; onDone: () => void }) {
  const fileChanges = p.plan.files.flatMap((f) => f.changes.filter((c) => c.selected));
  const gpItems = p.gpu_pref.eligible ? p.gpu_pref.items.filter((i) => i.current !== 2) : [];
  const nv = p.nvidia;
  const [useFiles, setUseFiles] = useState(fileChanges.length > 0);
  const [useGp, setUseGp] = useState(gpItems.length > 0);
  const [restore, setRestore] = useState(false);
  const [busy, setBusy] = useState(false);
  const [steps, setSteps] = useState<Step[] | null>(null);
  const nothing = !(useFiles && fileChanges.length > 0) && !(useGp && gpItems.length > 0);
  const canRestorePoint = useFiles && fileChanges.length > 0;
  const inGame = p.nv_tech.cards.filter((c) => c.advice && ["present", "listed", "maybe"].includes(c.status));

  const go = async () => {
    setBusy(true);
    const out: Step[] = [];
    let rp = restore && canRestorePoint;
    const attempt = async (what: string, fn: () => Promise<string>) => {
      try { out.push({ what, ok: true, message: await fn() }); } catch (e) { out.push({ what, ok: false, message: errText(e) }); }
    };
    const display = p.pc.display_device || undefined;
    if (useFiles && fileChanges.length > 0) {
      const withRp = rp;
      rp = false;
      await attempt("files", async () => {
        const r = await call<TuneApplyResult>("gametune_apply", { game_id: p.game.id, goal: p.goal, display, ids: fileChanges.map((c) => c.id), confirmed: true, restore_point: withRp });
        return `${r.files.reduce((n, f) => n + f.changed, 0)} voci cambiate e rilette dal file per controllo.`;
      });
    }
    if (useGp && gpItems.length > 0) {
      await attempt("gpu_pref", async () => {
        await call("gpu_pref_apply", { game_id: p.game.id, goal: p.goal, exes: gpItems.map((i) => i.path), confirmed: true });
        return "Alte prestazioni impostate e verificate.";
      });
    }
    setSteps(out);
    setBusy(false);
    onDone();
  };

  if (steps) {
    const allOk = steps.every((s) => s.ok);
    const noneOk = !steps.some((s) => s.ok);
    return (
      <Modal title={allOk ? "Fatto" : noneOk ? "Non è cambiato nulla" : "Fatto in parte"} onClose={onClose} footer={<Btn variant="primary" onClick={onClose}>Chiudi</Btn>}>
        <Notice kind={allOk ? "ok" : "warn"} title={allOk ? `${p.game.name} è pronto per questo PC` : noneOk ? "Nessuna parte è stata applicata: il PC è rimasto com'era" : "Alcune parti non sono riuscite: le altre sono state applicate"} />
        <StepList steps={steps} />
        {nv.is_nvidia && nv.settings.length > 0 && (
          <details>
            <summary style={{ cursor: "pointer" }}><strong>Driver NVIDIA: cosa cambiare nell'app NVIDIA</strong></summary>
            <div style={{ marginTop: 8 }}><NvAppGuide settings={nv.settings} game={p.game.name} /></div>
          </details>
        )}
        {inGame.length > 0 && (
          <div>
            <strong>Ora, dentro il gioco</strong>
            <ul className="mini-list">{inGame.map((c) => <li key={c.id}>{c.name}: <strong>{c.advice?.value}</strong></li>)}</ul>
          </div>
        )}
        <p className="dim sm" style={{ margin: 0 }}>Per tornare com'era prima usa «Ripristina com'era prima». Se il gioco o il suo launcher riscrive i valori all'avvio, vanno cambiati dentro il gioco.</p>
      </Modal>
    );
  }
  return (
    <Modal title={`Ottimizza ${p.game.name}`} onClose={onClose} footer={<><Btn onClick={onClose} disabled={busy}>Annulla</Btn><Btn variant="primary" busy={busy} disabled={nothing} onClick={go}>Ottimizza</Btn></>}>
      <p className="dim" style={{ margin: 0 }}>Prima di cambiare qualcosa Cobalto salva com'è adesso, così puoi tornare indietro con un tasto.</p>
      <div className="rows">
        <label className="r-row switch" style={{ padding: "14px 16px" }}>
          <input type="checkbox" checked={useFiles && fileChanges.length > 0} disabled={fileChanges.length === 0} onChange={(e) => setUseFiles(e.target.checked)} />
          <span><strong>Impostazioni video nei file del gioco</strong><br /><span className="dim sm">{fileChanges.length > 0 ? `${fileChanges.length} ${fileChanges.length === 1 ? "voce" : "voci"} adattate al tuo PC` : "Nessuna modifica necessaria o file non riconosciuto."}</span></span>
        </label>
        {p.gpu_pref.eligible && (
          <label className="r-row switch" style={{ padding: "14px 16px" }}>
            <input type="checkbox" checked={useGp && gpItems.length > 0} disabled={gpItems.length === 0} onChange={(e) => setUseGp(e.target.checked)} />
            <span><strong>Scheda video di Windows: alte prestazioni</strong><br /><span className="dim sm">{gpItems.length > 0 ? "Usa la scheda più potente per questo gioco." : "Già impostata."}</span></span>
          </label>
        )}
      </div>
      {nothing && <p className="dim sm" style={{ margin: 0 }}>Seleziona almeno una parte.</p>}
      {nv.is_nvidia && <p className="dim sm" style={{ margin: 0 }}>Il driver NVIDIA non viene toccato: a fine ottimizzazione ti indico le due voci da cambiare nell'app NVIDIA.</p>}
      {canRestorePoint && <RestoreOption checked={restore} onChange={setRestore} />}
    </Modal>
  );
}

/** «Ripristina com'era prima»: rimette il gioco come prima di Cobalto; se dopo sono cambiate cose, ne salva prima una copia. */
export function RestoreSheet({ p, onClose, onDone }: { p: TunePlan; onClose: () => void; onDone: () => void }) {
  const [busy, setBusy] = useState(false);
  const [res, setRes] = useState<RestoreAllResult | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const active = p.history.filter((h) => !h.rescue);
  const hasNv = active.some((h) => h.kind === "nvidia_profile");
  const go = async () => {
    setBusy(true);
    setErr(null);
    try {
      setRes(await call<RestoreAllResult>("gametune_restore_all", { game_id: p.game.id, confirmed: true }));
      onDone();
    } catch (e) {
      setErr(errText(e));
    } finally {
      setBusy(false);
    }
  };
  if (res) {
    return (
      <Modal title="Ripristinato" onClose={onClose} footer={<Btn variant="primary" onClick={onClose}>Chiudi</Btn>}>
        <Notice kind={res.ok ? "ok" : "warn"} title={res.ok ? `${p.game.name} è com'era prima di Cobalto` : "Ripristino completato solo in parte"} />
        <StepList steps={res.steps} />
        {res.rescue_backup_id && <p className="dim sm" style={{ margin: 0 }}>Dopo Cobalto avevi cambiato qualcosa nel gioco: ne ho salvato una copia. La trovi in «Cronologia» e puoi rimetterla quando vuoi.</p>}
      </Modal>
    );
  }
  return (
    <Modal title="Ripristina com'era prima?" onClose={onClose} footer={<><Btn onClick={onClose} disabled={busy}>Annulla</Btn><Btn variant="primary" busy={busy} onClick={go}>Ripristina</Btn></>}>
      <p style={{ margin: 0 }}>Cobalto rimette {p.game.name} come era prima della sua prima modifica: i tuoi preset tornano al loro posto. Non cancella nulla.</p>
      <ul className="mini-list">{active.map((h) => <li key={h.id}>{h.title} <span className="faint sm">· {dateTime(h.ts)}</span></li>)}</ul>
      <p className="dim sm" style={{ margin: 0 }}>Se dopo Cobalto hai cambiato qualcosa nel gioco, quelle modifiche tornano indietro, ma prima ne salvo una copia.{hasNv ? " Un profilo NVIDIA creato da una versione precedente di Cobalto resta com'è: Cobalto non lo gestisce più." : ""}</p>
      {err && <Notice kind="crit" title="Non riuscito">{err}</Notice>}
    </Modal>
  );
}
