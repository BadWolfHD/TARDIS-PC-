import { useEffect, useMemo, useState } from "react";
import { call } from "../lib/api";
import { dateTime } from "../lib/format";
import { useAction, useApp, useCall } from "../lib/store";
import type { CleanGame, NvApplyResult, TuneApplyResult, TuneChange, TunePlan } from "../lib/types";
import { RestoreOption } from "./RestorePoint";
import { Badge, Btn, Card, ErrorBox, Loading, Modal, Notice } from "./ui";

const GOALS: { id: string; label: string; text: string }[] = [
  { id: "fluidity", label: "Più fluidità", text: "Meno ritardo ai comandi: effetti e ombre più bassi, VSync spenta." },
  { id: "balanced", label: "Bilanciato", text: "Scelta prudente: qualità alta ma non al massimo, VSync spenta." },
  { id: "quality", label: "Più qualità", text: "Usa tutta la fascia stimata e attiva la VSync." },
];
const LEVEL = ["Basso", "Medio", "Alto", "Molto alto"];
const PREF = (n: number | null): string => (n === 2 ? "alte prestazioni" : n === 1 ? "risparmio energetico" : "decide Windows");

/** Impostazioni video consigliate per il PC analizzato, scritte nei file del gioco con backup e ripristino. */
export function GameTune({ game }: { game: CleanGame }) {
  const { info } = useApp();
  const [goal, setGoal] = useState("balanced");
  const [display, setDisplay] = useState("");
  const plan = useCall<TunePlan>("gametune_plan", { game_id: game.id, goal, display: display || undefined });
  const p = plan.data;
  return (
    <>
      <Notice kind="info" title="Come funziona">Cobalto calcola i valori dal tuo PC (memoria video, thread della CPU, schermo) con regole semplici che vedi qui sotto, e li scrive nei file del gioco solo dove riconosce il formato. Non promette FPS: sono impostazioni prudenti e reversibili. Prima di scrivere salva l'originale; il gioco deve essere chiuso.</Notice>
      <Card title={`Impostazioni per questo PC · ${game.name}`} subtitle="Scegli l'obiettivo: cambia i valori consigliati e il perché di ognuno.">
        <div className="row" style={{ gap: 6 }} role="group" aria-label="Obiettivo">
          {GOALS.map((g) => <button key={g.id} className={`chip ${goal === g.id ? "on" : ""}`} onClick={() => setGoal(g.id)}>{g.label}</button>)}
        </div>
        <p className="dim sm" style={{ marginBottom: 0 }}>{GOALS.find((g) => g.id === goal)?.text}</p>
        {!p ? (plan.error ? <ErrorBox error={plan.error} onRetry={plan.reload} /> : <Loading label="Leggo il tuo PC e i file del gioco…" />) : (
          <>
            <div style={{ borderTop: "1px solid var(--border)", marginTop: 12, paddingTop: 12, display: "grid", gap: 4 }}>
              <strong>Il tuo PC</strong>
              <span className="sm">Scheda video: {p.pc.gpu_name || "non rilevata"}{p.pc.vram_gb ? ` · ${Math.round(p.pc.vram_gb)} GB` : " · memoria non rilevata"}{p.pc.integrated ? " · integrata" : ""}</span>
              <span className="sm">CPU: {p.pc.cpu_threads ? `${p.pc.cpu_threads} thread` : "thread non rilevati"}{p.pc.ram_gb ? ` · RAM ${Math.round(p.pc.ram_gb)} GB` : ""}{p.pc.laptop ? " · portatile" : ""}</span>
              <span className="sm">Schermo: {p.pc.width ? `${p.pc.display_name ? p.pc.display_name + " · " : ""}${p.pc.width}×${p.pc.height} a ${p.pc.hz_current || "?"} Hz${p.pc.hz > p.pc.hz_current ? ` (supporta ${p.pc.hz} Hz)` : ""}` : "non rilevato"}</span>
              {p.display_error && <span className="faint sm">Lettura dello schermo non riuscita: {p.display_error}</span>}
              {p.displays.length > 1 && (
                <label className="sm">Schermo da usare:{" "}
                  <select value={display || p.pc.display_device} onChange={(e) => setDisplay(e.target.value)} aria-label="Schermo da usare">
                    {p.displays.map((d) => <option key={d.device} value={d.device}>{d.name || d.device} · {d.w}×{d.h} {d.hz} Hz</option>)}
                  </select>
                </label>
              )}
            </div>
            <details style={{ marginTop: 12 }}>
              <summary><strong>Perché questi valori</strong> <span className="dim sm">· Texture {LEVEL[p.targets.tex_level]} · Ombre/effetti {LEVEL[p.targets.gpu_level]} · Voci CPU {LEVEL[p.targets.cpu_level]}{p.targets.fps_cap ? ` · ${p.targets.fps_cap} FPS` : ""}</span></summary>
              <ul className="mini-list">{p.targets.reasons.map((r) => <li key={r.topic}><strong>{r.topic}:</strong> <span className="dim">{r.text}</span></li>)}</ul>
            </details>
          </>
        )}
      </Card>
      {p && (
        <>
          {p.running && <Notice kind="warn" title="Il gioco è aperto">{game.name} risulta in esecuzione ({p.running}). Chiudilo prima di applicare: lo riscriverebbe all'uscita e le modifiche andrebbero perse.</Notice>}
          <FilesCard p={p} onDone={plan.reload} />
          <ManualCard p={p} />
          <NvidiaCard p={p} onDone={plan.reload} />
          <GpuPrefCard p={p} onDone={plan.reload} />
          <HistoryCard p={p} onDone={plan.reload} />
          {!info?.is_windows && <p className="faint sm">Fuori da Windows questa scheda è solo dimostrativa: i file dei giochi si trovano e si scrivono soltanto su Windows.</p>}
        </>
      )}
    </>
  );
}

function FilesCard({ p, onDone }: { p: TunePlan; onDone: () => void }) {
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
          <Notice kind="info" title="Cosa succede">Cobalto salva il contenuto originale, modifica solo le righe elencate, rilegge il file per controllare e, se qualcosa non torna, rimette l'originale. Puoi annullare dalla sezione «Annulla le modifiche» o dalla Cronologia.</Notice>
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

function ManualCard({ p }: { p: TunePlan }) {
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

function NvidiaCard({ p, onDone }: { p: TunePlan; onDone: () => void }) {
  const nv = p.nvidia;
  const [keys, setKeys] = useState<Set<string>>(new Set());
  const [exes, setExes] = useState<Set<string>>(new Set());
  const [ack, setAck] = useState(false);
  const [restore, setRestore] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [res, setRes] = useState<NvApplyResult | null>(null);
  const { busy, run } = useAction();
  useEffect(() => { setKeys(new Set(nv.settings.filter((s) => s.selected).map((s) => s.key))); setExes(new Set(nv.exes)); setAck(false); }, [nv.settings, nv.exes]);
  const flip = (set: Set<string>, setter: (s: Set<string>) => void, k: string) => { const n = new Set(set); if (n.has(k)) n.delete(k); else n.add(k); setter(n); };
  const go = () =>
    run("nv", async () => {
      const r = await call<NvApplyResult>("nvidia_apply", { game_id: p.game.id, goal: p.goal, display: p.pc.display_device || undefined, exes: [...exes], keys: [...keys], confirmed: true, third_party_ack: ack, restore_point: restore });
      setConfirm(false);
      setRes(r);
      onDone();
    });
  if (!nv.eligible) return <Card title="Driver NVIDIA"><p className="dim sm" style={{ margin: 0 }}>{nv.reason}</p></Card>;
  return (
    <Card title="Driver NVIDIA · profilo per questo gioco" subtitle={`Crea il profilo «${nv.profile}» nel driver, con due sole impostazioni.`}>
      <Notice kind="warn" title="Usa uno strumento di terze parti">
        Per scrivere nel driver Cobalto usa <strong>NVIDIA Profile Inspector</strong> di Orbmu2k (licenza MIT): <strong>non è un prodotto NVIDIA</strong> e modifica il database dei profili del driver. È incorporato in Cobalto in una versione fissata e il suo codice viene controllato con un'impronta SHA-256 prima di ogni uso; non scarica nulla. Viene creato un profilo nuovo: i profili di NVIDIA e i tuoi non vengono toccati. {nv.is_admin ? "Cobalto è già amministratore." : "Windows chiederà il permesso di amministratore fino a 3 volte (backup, applicazione, verifica); per una sola richiesta riavvia Cobalto come amministratore."}
      </Notice>
      <div style={{ display: "grid", gap: 4, margin: "10px 0" }}>
        {nv.settings.map((s) => (
          <label key={s.key} className="switch" style={{ alignItems: "flex-start" }}>
            <input type="checkbox" checked={keys.has(s.key)} disabled={!!p.running} onChange={() => flip(keys, setKeys, s.key)} />
            <span><strong>{s.name}</strong> <span className="faint sm mono">ID 0x{s.id.toString(16).toUpperCase()} = {s.value} ({s.value_label})</span><br /><span className="dim sm">{s.why}</span>{s.caution && <span className="sm" style={{ display: "block", color: "var(--warn)" }}>{s.caution}</span>}</span>
          </label>
        ))}
      </div>
      <strong className="sm">Programmi a cui associarlo</strong>
      <div className="row" style={{ marginTop: 6, marginBottom: 10 }}>{nv.exes.map((e) => <button key={e} className={`chip ${exes.has(e) ? "on" : ""}`} onClick={() => flip(exes, setExes, e)}>{e}</button>)}{nv.exes.length === 0 && <span className="dim sm">Nessun eseguibile del gioco trovato.</span>}</div>
      <label className="switch"><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>Ho capito che si usa uno strumento di terze parti, non di NVIDIA, e che serve l'amministratore.</span></label>
      <div className="row" style={{ gap: 12, marginTop: 10 }}>
        <Btn variant="primary" disabled={!ack || keys.size === 0 || exes.size === 0 || !!p.running} onClick={() => setConfirm(true)}>Crea il profilo…</Btn>
        <span className="dim sm">Se l'eseguibile appartiene già a un profilo predefinito di NVIDIA il driver rifiuta e Cobalto te lo dice.</span>
      </div>
      {confirm && (
        <Modal title="Creo il profilo nel driver NVIDIA?" onClose={() => setConfirm(false)} footer={<><Btn onClick={() => setConfirm(false)}>Annulla</Btn><Btn variant="primary" busy={busy === "nv"} onClick={go}>Crea il profilo</Btn></>}>
          <p>Prima Cobalto esporta in un file i tuoi profili attuali (backup), poi crea «{nv.profile}» e controlla di nuovo cosa risulta nel driver.</p>
          <ul className="mini-list">{nv.settings.filter((s) => keys.has(s.key)).map((s) => <li key={s.key}>{s.name}</li>)}</ul>
          <RestoreOption checked={restore} onChange={setRestore} />
        </Modal>
      )}
      {res && (
        <Modal title={res.applied ? "Profilo creato e verificato" : "Profilo non applicato"} wide onClose={() => setRes(null)} footer={<Btn variant="primary" onClick={() => setRes(null)}>Chiudi</Btn>}>
          <Notice kind={res.applied ? "ok" : "warn"}>{res.message}</Notice>
          <p className="faint sm">Backup dei profili precedenti: <span className="mono">{res.backup_nip}</span></p>
          {res.restore && <p className="dim sm">Punto di ripristino: {res.restore.message}</p>}
        </Modal>
      )}
    </Card>
  );
}

function GpuPrefCard({ p, onDone }: { p: TunePlan; onDone: () => void }) {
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

function HistoryCard({ p, onDone }: { p: TunePlan; onDone: () => void }) {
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
