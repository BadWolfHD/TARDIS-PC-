import { useEffect, useMemo, useState } from "react";
import { call } from "../lib/api";
import { dateTime } from "../lib/format";
import { useAction } from "../lib/store";
import type { TuneApplyResult, TuneChange, TunePlan } from "../lib/types";
import { NvAppGuide } from "./NvApp";
import { RestoreOption } from "./RestorePoint";
import { Badge, Btn, Card, Modal, Notice } from "./ui";

export const GOALS: { id: string; label: string; text: string }[] = [
  { id: "fluidity", label: "Più fluidità", text: "Meno ritardo ai comandi: effetti e ombre più bassi, VSync spenta." },
  { id: "balanced", label: "Bilanciato", text: "Scelta prudente: qualità alta ma non al massimo, VSync spenta." },
  { id: "quality", label: "Più qualità", text: "Usa tutta la fascia stimata e attiva la VSync." },
];
export const LEVEL = ["Basso", "Medio", "Alto", "Molto alto"];
const PREF = (n: number | null): string => (n === 2 ? "alte prestazioni" : n === 1 ? "risparmio energetico" : "decide Windows");

export function FilesCard({ p, onDone }: { p: TunePlan; onDone: () => void }) {
  const files = p.plan.files;
  const all = useMemo(() => files.flatMap((f) => f.changes), [files]);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [confirm, setConfirm] = useState(false);
  const [restore, setRestore] = useState(false);
  const [done, setDone] = useState<TuneApplyResult | null>(null);
  const { busy, run } = useAction();
  useEffect(() => setSel(new Set(all.filter((c) => c.selected).map((c) => c.id))), [all]);
  const toggle = (id: string) => setSel((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  const chosen = all.filter((c) => sel.has(c.id));
  const go = () =>
    run("tune", async () => {
      const r = await call<TuneApplyResult>("gametune_apply", { game_id: p.game.id, goal: p.goal, display: p.pc.display_device || undefined, ids: chosen.map((c) => c.id), confirmed: true, restore_point: restore });
      setConfirm(false);
      setDone(r);
      onDone();
    });
  const row = (c: TuneChange) => (
    <tr key={c.id}>
      <td><input type="checkbox" checked={sel.has(c.id)} onChange={() => toggle(c.id)} disabled={!!p.running} aria-label={`Applica ${c.label} (${c.key})`} /></td>
      <td>{c.label}<div className="faint sm mono">{c.key}</div></td>
      <td className="mono">{c.current ?? "—"}</td>
      <td className="mono"><strong>{c.recommended}</strong></td>
      <td className="dim sm">{c.reason}</td>
    </tr>
  );
  return (
    <Card title="File del gioco" subtitle={files.length ? "Solo le voci già presenti nel file vengono cambiate; le altre righe restano identiche." : "Il file delle impostazioni di questo gioco non è tra quelli riconosciuti."}>
      {p.plan.notes.map((n) => <p key={n} className="dim sm" style={{ marginTop: 0 }}>{n}</p>)}
      {files.map((f) => (
        <div key={f.id} style={{ marginBottom: 14 }}>
          <div className="row" style={{ gap: 8 }}><strong>{f.adapter_label}</strong>{f.blocked && <Badge kind="warn">non modificabile</Badge>}{!f.blocked && f.changes.length === 0 && <Badge kind="ok">già a posto</Badge>}</div>
          <div className="faint sm mono" style={{ wordBreak: "break-all" }}>{f.path}</div>
          {f.blocked && <p className="sm" style={{ color: "var(--warn)" }}>{f.blocked}</p>}
          {f.notes.map((n) => <p key={n} className="faint sm" style={{ margin: "4px 0" }}>{n}</p>)}
          {f.changes.length > 0 && (
            <table className="t"><thead><tr><th /><th>Impostazione</th><th>Ora</th><th>Consigliato</th><th>Perché</th></tr></thead><tbody>{f.changes.map(row)}</tbody></table>
          )}
          {f.unchanged > 0 && <p className="faint sm">{f.unchanged} voci sono già al valore consigliato.</p>}
        </div>
      ))}
      {files.length > 0 && (
        <div className="row" style={{ gap: 12 }}>
          <Btn variant="primary" disabled={chosen.length === 0 || !!p.running} onClick={() => setConfirm(true)}>Applica {chosen.length || ""} {chosen.length === 1 ? "modifica" : "modifiche"}…</Btn>
          <span className="dim sm">{chosen.length === 0 ? "Seleziona almeno una voce." : "Prima di scrivere salvo l'originale: potrai ripristinarlo."}</span>
        </div>
      )}
      {confirm && (
        <Modal title="Confermi le modifiche ai file del gioco?" wide onClose={() => setConfirm(false)} footer={<><Btn onClick={() => setConfirm(false)}>Annulla</Btn><Btn variant="primary" busy={busy === "tune"} onClick={go}>Scrivi nei file</Btn></>}>
          <Notice kind="info" fold title="Cosa succede">Cobalto salva il contenuto originale, modifica solo le righe elencate, rilegge il file per controllare e, se qualcosa non torna, rimette l'originale. Puoi annullare dalla sezione «Annulla le modifiche» o dalla Cronologia.</Notice>
          {files.filter((f) => f.changes.some((c) => sel.has(c.id))).map((f) => (
            <div key={f.id}><strong>{f.adapter_label}</strong><ul className="mini-list">{f.changes.filter((c) => sel.has(c.id)).map((c) => <li key={c.id}>{c.label}: <span className="mono">{c.current ?? "—"} → {c.recommended}</span></li>)}</ul></div>
          ))}
          <RestoreOption checked={restore} onChange={setRestore} />
        </Modal>
      )}
      {done && (
        <Modal title="Impostazioni scritte" onClose={() => setDone(null)} footer={<Btn variant="primary" onClick={() => setDone(null)}>Chiudi</Btn>}>
          <Notice kind="ok" title="File modificati e riletti">{done.files.map((f) => <div key={f.path}><span className="mono sm">{f.path}</span> · {f.changed} {f.changed === 1 ? "voce" : "voci"}</div>)}</Notice>
          {done.restore && <p className="dim sm">Punto di ripristino: {done.restore.message}</p>}
          <p className="dim sm">Avvia il gioco e controlla le opzioni video. Se i valori sono tornati come prima, il gioco o il suo launcher li ha riscritti (vedi le note del file): in quel caso vanno cambiati dentro il gioco.</p>
        </Modal>
      )}
    </Card>
  );
}

export function ManualCard({ p }: { p: TunePlan }) {
  return (
    <Card title="Valori da impostare a mano" subtitle="Per le voci che Cobalto non scrive (o per giochi di cui non riconosce i file): sono gli stessi valori del calcolo.">
      <details open={p.plan.files.length === 0}>
        <summary>{p.plan.files.length === 0 ? "Scheda dei valori" : "Mostra la scheda dei valori"}</summary>
        <table className="t" style={{ marginTop: 8 }}><thead><tr><th>Impostazione</th><th>Valore</th><th>Perché</th></tr></thead>
          <tbody>{p.plan.manual.map((m) => <tr key={m.label}><td>{m.label}</td><td><strong>{m.value}</strong></td><td className="dim sm">{m.why}</td></tr>)}</tbody></table>
      </details>
    </Card>
  );
}

export function NvidiaCard({ p }: { p: TunePlan }) {
  const nv = p.nvidia;
  if (!nv.is_nvidia) return <Card title="Driver NVIDIA"><p className="dim sm" style={{ margin: 0 }}>Non risulta una scheda video NVIDIA su questo PC.</p></Card>;
  return (
    <Card title="Driver NVIDIA · per questo gioco" subtitle="Le due voci proposte, da cambiare nell'app NVIDIA.">
      <NvAppGuide settings={nv.settings} game={p.game.name} />
    </Card>
  );
}

export function GpuPrefCard({ p, onDone }: { p: TunePlan; onDone: () => void }) {
  const gp = p.gpu_pref;
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [confirm, setConfirm] = useState(false);
  const { busy, run } = useAction();
  useEffect(() => setSel(new Set(gp.items.filter((i) => i.current !== 2).map((i) => i.path))), [gp.items]);
  const go = () =>
    run("gp", async () => {
      await call("gpu_pref_apply", { game_id: p.game.id, goal: p.goal, exes: [...sel], confirmed: true });
      setConfirm(false);
      onDone();
    }, "Preferenza impostata e verificata.");
  if (!gp.eligible) return <Card title="Scheda video di Windows"><p className="dim sm" style={{ margin: 0 }}>{gp.reason}</p></Card>;
  return (
    <Card title="Scheda video di Windows · alte prestazioni" subtitle="Dice a Windows di usare la scheda più potente per questo gioco (utile nei portatili con due schede).">
      <table className="t"><thead><tr><th /><th>Programma</th><th>Ora</th></tr></thead>
        <tbody>{gp.items.map((i) => (
          <tr key={i.path}><td><input type="checkbox" checked={sel.has(i.path)} onChange={() => setSel((s) => { const n = new Set(s); if (n.has(i.path)) n.delete(i.path); else n.add(i.path); return n; })} aria-label={`Alte prestazioni per ${i.rel}`} /></td><td className="mono sm">{i.rel}</td><td>{PREF(i.current)}</td></tr>
        ))}</tbody></table>
      <div className="row" style={{ gap: 12, marginTop: 10 }}>
        <Btn variant="primary" disabled={sel.size === 0} onClick={() => setConfirm(true)}>Imposta alte prestazioni…</Btn>
        <span className="dim sm">Scrive un solo valore nel registro dell'utente (lo stesso di Impostazioni → Schermo → Grafica) e controlla che resti.</span>
      </div>
      {confirm && (
        <Modal title="Imposto la scheda ad alte prestazioni?" onClose={() => setConfirm(false)} footer={<><Btn onClick={() => setConfirm(false)}>Annulla</Btn><Btn variant="primary" busy={busy === "gp"} onClick={go}>Imposta</Btn></>}>
          <p>Verrà impostata per {sel.size} {sel.size === 1 ? "programma" : "programmi"}. Il valore precedente viene salvato e puoi ripristinarlo.</p>
        </Modal>
      )}
    </Card>
  );
}

export function HistoryCard({ p, onDone }: { p: TunePlan; onDone: () => void }) {
  const [id, setId] = useState<string | null>(null);
  const { busy, run } = useAction();
  if (p.history.length === 0) return null;
  const go = () =>
    run("undo", async () => {
      const r = await call<{ message?: string }>("optimizer_restore", { backup_id: id });
      setId(null);
      onDone();
      return r;
    }, (r) => r.message ?? "Stato precedente ripristinato.");
  return (
    <Card title="Annulla le modifiche" subtitle="Ogni modifica di Cobalto a questo gioco ha un backup: da qui riporti tutto com'era.">
      <div style={{ display: "grid", gap: 6 }}>
        {p.history.map((h) => (
          <div key={h.id} className="row" style={{ gap: 10 }}>
            <span style={{ flex: 1 }}>{h.title} <span className="faint sm">· {dateTime(h.ts)}</span></span>
            <Btn small onClick={() => setId(h.id)}>Ripristina…</Btn>
          </div>
        ))}
      </div>
      {id && (
        <Modal title="Ripristinare lo stato precedente?" onClose={() => setId(null)} footer={<><Btn onClick={() => setId(null)}>Annulla</Btn><Btn variant="primary" busy={busy === "undo"} onClick={go}>Ripristina</Btn></>}>
          <p>Cobalto rimette i file (o i valori) come erano prima di questa modifica. Per i file del gioco, il gioco deve essere chiuso.</p>
        </Modal>
      )}
    </Card>
  );
}
