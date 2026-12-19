import { useState } from "react";
import { call } from "../lib/api";
import { bytes } from "../lib/format";
import { useAction, useApp } from "../lib/store";
import type { ActionInfo, ApplyOutcome } from "../lib/types";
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

export function ActionCard({ a, onDone }: { a: ActionInfo; onDone: () => void }) {
  const { info } = useApp();
  const [open, setOpen] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [understood, setUnderstood] = useState(false);
  const [result, setResult] = useState<ApplyOutcome | null>(null);
  const { busy, run } = useAction();
  const t = TIER[a.tier] ?? TIER.B;
  const s = STATE[a.state];
  const needsAdmin = a.requires_admin && !info?.is_admin;
  const strong = a.tier === "C" || a.tier === "D" || !a.reversible;

  const apply = async () => {
    const r = await run("apply", () => call<ApplyOutcome>("optimizer_apply", { action_id: a.id, target: a.target, confirmed: true }));
    if (r) {
      setConfirm(false);
      setResult(r);
      onDone();
    }
  };

  return (
    <Card className="action">
      <div className="row">
        <span className={`tier ${a.tier}`} title={`Livello ${a.tier}: ${t.label}`}>{a.tier}</span>
        <strong style={{ flex: 1, minWidth: 200 }}>{a.title}</strong>
        <Badge kind={t.kind}>{t.label}</Badge>
        <Badge kind={s.kind}>{s.label}</Badge>
        {a.state === "applicable" && <Btn variant="primary" small onClick={() => { setUnderstood(false); setConfirm(true); }}>Applica…</Btn>}
      </div>
      <p className="dim" style={{ margin: 0 }}>{a.state === "applicable" || a.state === "info" ? a.problem : a.state_reason || a.problem}</p>
      {a.evidence.length > 0 && <ul className="mini-list sm">{a.evidence.slice(0, 4).map((e, i) => <li key={i}>{e}</li>)}</ul>}
      <div className="row">
        <button className="chip" onClick={() => setOpen(!open)}>{open ? "Nascondi dettagli" : "Dettagli completi"}</button>
        {a.estimated_bytes != null && <Badge kind="info">circa {bytes(a.estimated_bytes)} recuperabili</Badge>}
        {a.requires_admin && <Badge kind="warn">richiede amministratore</Badge>}
        {a.requires_restart && <Badge kind="info">serve un riavvio</Badge>}
        <Badge kind={a.reversible ? "ok" : "warn"}>{a.reversible ? "annullabile" : "non annullabile"}</Badge>
        {a.state_reason && a.state !== "applicable" && <span className="faint sm">{a.state_reason}</span>}
      </div>
      {open && <Details a={a} />}

      {confirm && (
        <Modal title={a.title} wide onClose={() => setConfirm(false)} footer={<>
          <Btn onClick={() => setConfirm(false)}>Annulla</Btn>
          {needsAdmin ? <Btn busy={busy === "elev"} onClick={() => run("elev", () => call("restart_elevated", {}), "Conferma la richiesta di Windows, poi riapri qui l'operazione.")}>Riavvia come amministratore</Btn>
            : <Btn variant={strong ? "danger" : "primary"} busy={busy === "apply"} disabled={strong && !understood} onClick={apply}>Conferma e applica</Btn>}
        </>}>
          <Notice kind={strong ? "warn" : "info"} title={`Livello ${a.tier} · ${t.label}`}>Prima di modificare, l'app salva lo stato attuale{a.reversible ? " così potrai ripristinarlo dalla Cronologia" : ""}. Nulla viene toccato finché non confermi.</Notice>
          <Details a={a} />
          {needsAdmin && <Notice kind="warn" title="Serve il permesso di amministratore">Questa operazione modifica impostazioni di sistema. Riavvia l'app come amministratore: Windows mostrerà la sua richiesta di conferma.</Notice>}
          {strong && !needsAdmin && <label className="switch"><input type="checkbox" checked={understood} onChange={(e) => setUnderstood(e.target.checked)} /><span>Ho letto rischi e ripristino{!a.reversible ? " e so che questa operazione non si può annullare" : ""}.</span></label>}
        </Modal>
      )}
      {result && (
        <Modal title={result.ok ? "Fatto" : "Operazione non riuscita"} onClose={() => setResult(null)} footer={<Btn variant="primary" onClick={() => setResult(null)}>Chiudi</Btn>}>
          <Notice kind={result.ok ? "ok" : "crit"} title={result.title}>{result.message}</Notice>
          {result.freed_bytes != null && <p>Spazio recuperato: <strong>{bytes(result.freed_bytes)}</strong></p>}
          {result.details.length > 0 && <ul className="mini-list">{result.details.slice(0, 12).map((d, i) => <li key={i} className="mono">{d}</li>)}</ul>}
          {result.backup_id && <p className="dim sm">Ripristino salvato (codice {result.backup_id.slice(0, 8)}): disponibile in PC Optimizer → Cronologia.</p>}
          {result.requires_restart && <p><Badge kind="info">Serve un riavvio di Windows per applicare del tutto la modifica.</Badge></p>}
        </Modal>
      )}
    </Card>
  );
}

function Details({ a }: { a: ActionInfo }) {
  const rows: [string, string, string?][] = [["Problema", a.problem], ["Perché", a.why], ["Cosa cambia", a.changes], ["Benefici", a.benefits], ["Rischi", a.risks], ["Come ripristinare", a.restore]];
  return (
    <div className="grid g2" style={{ gap: "10px 18px" }}>
      {rows.map(([k, v]) => <div key={k}><b className="faint sm" style={{ textTransform: "uppercase", letterSpacing: ".05em" }}>{k}</b><div className="sm">{v}</div></div>)}
      <div className="faint sm">Informazioni: <Hint id="tiers" /></div>
    </div>
  );
}
