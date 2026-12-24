import { useState } from "react";
import { call } from "../lib/api";
import { bytes } from "../lib/format";
import { useAction, useApp } from "../lib/store";
import type { ActionInfo, ApplyOutcome } from "../lib/types";
import { CountUp, DoneBurst } from "./DoneBurst";
import { RestoreOption } from "./RestorePoint";
import { Badge, Btn, Card, Hint, Modal, Notice, type Kind } from "./ui";

const TIER: Record<string, { label: string; kind: Kind }> = {
  A: { label: "Sicuro", kind: "ok" },
  B: { label: "Consigliato", kind: "info" },
  C: { label: "Avanzato", kind: "warn" },
  D: { label: "Rischioso", kind: "crit" },
};
const STATE: Record<ActionInfo["state"], { label: string; kind: Kind }> = {
  applicable: { label: "Applicabile", kind: "accent" },
  already_applied: { label: "Già a posto", kind: "ok" },
  info: { label: "Solo informazione", kind: "info" },
  unavailable: { label: "Non disponibile", kind: "na" },
};

/** Conferma → applicazione → esito di una azione dell'Optimizer. Condiviso da PC Optimizer e dalla Dashboard. */
function useApply(a: ActionInfo, onDone: () => void) {
  const { info } = useApp();
  const [confirm, setConfirm] = useState(false);
  const [understood, setUnderstood] = useState(false);
  const [restore, setRestore] = useState(false);
  const [result, setResult] = useState<ApplyOutcome | null>(null);
  const { busy, run } = useAction();
  const t = TIER[a.tier] ?? TIER.B;
  const needsAdmin = a.requires_admin && !info?.is_admin;
  const strong = a.tier === "C" || a.tier === "D" || !a.reversible;

  const apply = async () => {
    const r = await run("apply", () => call<ApplyOutcome>("optimizer_apply", { action_id: a.id, target: a.target, confirmed: true, restore_point: restore }));
    if (r) {
      setConfirm(false);
      setResult(r);
      onDone();
    }
  };
  const start = () => {
    setUnderstood(false);
    setConfirm(true);
  };

  const modals = (
    <>
      {confirm && (
        <Modal title={a.title} wide onClose={() => setConfirm(false)} footer={<>
          <Btn onClick={() => setConfirm(false)}>Annulla</Btn>
          {needsAdmin ? <Btn busy={busy === "elev"} onClick={() => run("elev", () => call("restart_elevated", {}), "Conferma la richiesta di Windows, poi riapri qui l'operazione.")}>Riavvia come amministratore</Btn>
            : <Btn variant={strong ? "danger" : "primary"} busy={busy === "apply"} disabled={strong && !understood} onClick={apply}>Conferma e applica</Btn>}
        </>}>
          <Notice kind={strong ? "warn" : "info"} title={`Livello ${a.tier} · ${t.label}`}>Prima di modificare, l'app salva lo stato attuale{a.reversible ? " così potrai ripristinarlo dalla Cronologia" : ""}. Nulla viene toccato finché non confermi.</Notice>
          <Details a={a} />
          <RestoreOption checked={restore} onChange={setRestore} />
          {needsAdmin && <Notice kind="warn" title="Serve il permesso di amministratore">Questa operazione modifica impostazioni di sistema. Riavvia l'app come amministratore: Windows mostrerà la sua richiesta di conferma.</Notice>}
          {strong && !needsAdmin && <label className="switch"><input type="checkbox" checked={understood} onChange={(e) => setUnderstood(e.target.checked)} /><span>Ho letto rischi e ripristino{!a.reversible ? " e so che questa operazione non si può annullare" : ""}.</span></label>}
        </Modal>
      )}
      {result && (
        <Modal title={result.ok ? "Fatto" : "Operazione non riuscita"} onClose={() => setResult(null)} footer={<Btn variant="primary" onClick={() => setResult(null)}>Chiudi</Btn>}>
          {result.ok ? <DoneBurst title={result.title}>{result.message}</DoneBurst> : <Notice kind="crit" title={result.title}>{result.message}</Notice>}
          {result.freed_bytes != null && <p>Spazio recuperato: <strong><CountUp value={result.freed_bytes} fmt={(n) => bytes(n)} /></strong></p>}
          {result.details.length > 0 && <ul className="mini-list">{result.details.slice(0, 12).map((d, i) => <li key={i} className="mono">{d}</li>)}</ul>}
          {result.backup_id && <p className="dim sm">Ripristino salvato (codice {result.backup_id.slice(0, 8)}): disponibile in Ottimizzazione → Cronologia.</p>}
          {result.requires_restart && <p><Badge kind="info">Serve un riavvio di Windows per applicare del tutto la modifica.</Badge></p>}
        </Modal>
      )}
    </>
  );
  return { start, modals };
}

export function ActionCard({ a, onDone }: { a: ActionInfo; onDone: () => void }) {
  const [open, setOpen] = useState(false);
  const { start, modals } = useApply(a, onDone);
  const t = TIER[a.tier] ?? TIER.B;
  const s = STATE[a.state];

  // Un solo segnale per riga: il livello (colore + parola). Lo stato compare solo quando non si può applicare;
  // le note pratiche (riavvio, amministratore, annullabile) stanno in una riga di testo, non in tante etichette.
  const meta = [
    a.estimated_bytes != null ? `circa ${bytes(a.estimated_bytes)} recuperabili` : null,
    a.reversible ? "si può annullare" : null,
    a.requires_restart ? "serve un riavvio" : null,
    a.requires_admin ? "richiede amministratore" : null,
  ].filter(Boolean);

  return (
    <Card className={`action tier-${a.tier} ${a.state === "applicable" ? "" : "idle"}`}>
      <div className="action-head">
        <span className={`tier-tag ${a.tier}`} title={`Livello ${a.tier}: ${t.label}`}>{t.label}</span>
        <strong className="action-title">{a.title}</strong>
        {a.state === "applicable" ? <Btn variant="primary" small onClick={start}>Applica…</Btn> : <Badge kind={s.kind}>{s.label}</Badge>}
      </div>
      <p className="action-text">{a.state === "applicable" || a.state === "info" ? a.problem : a.state_reason || a.problem}</p>
      {a.evidence.length > 0 && <ul className="mini-list sm action-evidence">{a.evidence.slice(0, 4).map((e, i) => <li key={i}>{e}</li>)}</ul>}
      <div className="action-foot">
        <button className="link-btn" onClick={() => setOpen(!open)} aria-expanded={open}>{open ? "Nascondi dettagli" : "Dettagli, rischi e ripristino"}</button>
        {meta.length > 0 && <span className="faint sm">{meta.join(" · ")}</span>}
        {!a.reversible && <span className="sm warn-text">Non si può annullare</span>}
        {a.state === "info" && a.state_reason && <span className="faint sm">{a.state_reason}</span>}
      </div>
      {open && <Details a={a} />}
      {modals}
    </Card>
  );
}

/** Solo il pulsante «Applica…» (con conferma e ripristino): per le righe della Dashboard. */
export function ApplyButton({ a, onDone, label = "Applica…" }: { a: ActionInfo; onDone: () => void; label?: string }) {
  const { start, modals } = useApply(a, onDone);
  return (
    <>
      <Btn variant="primary" small onClick={start}>{label}</Btn>
      {modals}
    </>
  );
}

/** Riga compatta per la Dashboard: stessa conferma e stesso backup della scheda completa. */
export function QuickAction({ a, onDone }: { a: ActionInfo; onDone: () => void }) {
  const { start, modals } = useApply(a, onDone);
  const t = TIER[a.tier] ?? TIER.B;
  return (
    <div className="quick-row">
      <span className={`tier ${a.tier}`} title={`Livello ${a.tier}: ${t.label}`}>{a.tier}</span>
      <div className="q-text">
        <strong>{a.title}</strong>
        <span className="dim sm">{a.problem}</span>
      </div>
      {a.estimated_bytes != null && <Badge kind="info">circa {bytes(a.estimated_bytes)}</Badge>}
      <Btn variant="primary" small onClick={start}>Applica…</Btn>
      {modals}
    </div>
  );
}

function Details({ a }: { a: ActionInfo }) {
  const rows: [string, string, string?][] = [["Problema", a.problem], ["Perché", a.why], ["Cosa cambia", a.changes], ["Benefici", a.benefits], ["Rischi", a.risks], ["Come ripristinare", a.restore]];
  return (
    <div className="grid g2" style={{ gap: "10px 18px" }}>
      {rows.map(([k, v]) => <div key={k}><b className="faint sm">{k}</b><div className="sm">{v}</div></div>)}
      <div className="faint sm">Informazioni: <Hint id="tiers" /></div>
    </div>
  );
}
