import { useState } from "react";
import { ActionCard } from "../components/ActionCard";
import { RestorePointBar } from "../components/RestorePoint";
import { TuningCard } from "../components/TuningCard";
import { PageVoice } from "../components/PageVoice";
import { Badge, Btn, Card, Empty, ErrorBox, Hint, Loading, Modal, Na, Notice, Tabs } from "../components/ui";
import { call } from "../lib/api";
import { bytes, dateTime } from "../lib/format";
import { useAction, useApp, useCall } from "../lib/store";
import type { ActionInfo, AppEntry, BackupRecord, OptHistoryRow, ScanOutput, ServiceInfo, StartupEntry, StartupSigs } from "../lib/types";
import { optimizerVoice } from "../lib/pageVoice";
import { motionOn } from "../lib/motion";

type Tab = "actions" | "startup" | "services" | "apps" | "history";

export default function Optimizer() {
  const { info } = useApp();
  const [tab, setTab] = useState<Tab>("actions");
  const scan = useCall<ScanOutput>("optimizer_scan", {});
  const acts = scan.data?.actions ?? [];
  const voice = optimizerVoice({ windows: !!info?.is_windows, loaded: !!scan.data && !scan.loading, applicable: acts.filter((a) => a.state === "applicable").length });
  // «Mostrami il primo»: porta alla prima scheda applicabile e la fa brillare un attimo.
  const showFirst = () => {
    setTab("actions");
    window.setTimeout(() => {
      const el = document.querySelector<HTMLElement>("[data-applicable]");
      if (!el) return;
      el.scrollIntoView({ behavior: motionOn() ? "smooth" : "auto", block: "center" });
      el.classList.remove("flash");
      void el.offsetWidth;
      el.classList.add("flash");
      el.querySelector<HTMLElement>("button")?.focus({ preventScroll: true });
    }, 60);
  };
  return (
    <div className="page">
      <PageVoice title="Ottimizzazione" voice={voice} color="var(--t-cyan)"
        extra={<button className="pill-btn" onClick={scan.reload} disabled={scan.loading}>Ricontrolla</button>}
        action={voice.primary === "first" ? { label: "Mostrami il primo", onClick: showFirst } : undefined} />
      <Notice kind="info" fold title="Cosa non fa questa sezione">Non promette guadagni di FPS, non disattiva servizi di Windows in blocco, non modifica il registro senza motivo, non cancella file personali, non chiude processi di sistema o di sicurezza. <Hint id="tiers" /></Notice>
      <Tabs<Tab> value={tab} onChange={setTab} tabs={[{ id: "actions", label: "Interventi" }, { id: "startup", label: "Avvio automatico" }, { id: "services", label: "Servizi" }, { id: "apps", label: "Programmi installati" }, { id: "history", label: "Cronologia e ripristino" }]} />
      {tab === "actions" && info?.is_windows && <Card><RestorePointBar /></Card>}
      {tab === "actions" && (
        scan.error && !scan.data ? <ErrorBox error={scan.error} onRetry={scan.reload} /> : !scan.data ? <Loading label="Analisi in corso: ogni voce viene riverificata sul PC…" /> : (
          <>
            {scan.data.notes.map((n, i) => <Notice key={i} kind="info">{n}</Notice>)}
            {acts.length === 0 ? <Empty title="Nessun intervento proposto">Il PC non ha nulla da ottimizzare tra le cose che l'app sa fare in sicurezza.</Empty> : (
              <div style={{ display: "grid", gap: 12 }}>{acts.map((a) => <div key={`${a.id}:${a.target ?? ""}`} className="act-wrap" data-applicable={a.state === "applicable" || undefined}><ActionCard a={a} onDone={scan.reload} /></div>)}</div>
            )}
          </>
        )
      )}
      {tab === "actions" && <TuningCard />}
      {tab === "startup" && <Startup actions={acts} onDone={scan.reload} />}
      {tab === "services" && <Services actions={acts} onDone={scan.reload} />}
      {tab === "apps" && <Apps />}
      {tab === "history" && <History />}
    </div>
  );
}

function matchAction(actions: ActionInfo[], id: string, targetPrefix: string): ActionInfo | undefined {
  return actions.find((a) => a.id === id && a.target?.startsWith(targetPrefix));
}

function Startup({ actions, onDone }: { actions: ActionInfo[]; onDone: () => void }) {
  const list = useCall<StartupEntry[]>("startup_list", {});
  const sigs = useCall<StartupSigs>("startup_signatures_get", {});
  const { busy, run } = useAction();
  const [sel, setSel] = useState<ActionInfo | null>(null);
  const [askSig, setAskSig] = useState(false);
  if (list.error && !list.data) return <ErrorBox error={list.error} onRetry={list.reload} />;
  if (!list.data) return <Loading />;
  const sigOf = (exe: string) => sigs.data?.items.find((x) => x.path.toLowerCase() === exe.toLowerCase());
  const checked = sigs.data?.checked_ms != null;
  return (
    <Card title="Programmi che partono con Windows" hint="startup" subtitle="Disattivare non elimina: si riattiva dalla Cronologia."
      actions={<Btn small busy={busy === "sig"} onClick={() => setAskSig(true)} title="Controlla se i programmi all'avvio hanno una firma digitale">{checked ? "Ricontrolla le firme" : "Controlla le firme"}</Btn>} flush>
      {checked && <div style={{ padding: "0 16px 8px" }}><p className="faint sm">Firme controllate il {dateTime(sigs.data!.checked_ms)}. «Non firmato» non vuol dire pericoloso: molti programmi piccoli e legittimi non sono firmati. Vuol solo dire che Windows non può dirti chi li ha fatti.</p></div>}
      <div className="scroll-x"><table className="t"><thead><tr><th>Programma</th><th>Tipo</th><th>Stato</th><th>Editore</th><th /></tr></thead>
        <tbody>{list.data.map((e) => {
          const a = matchAction(actions, "startup_disable", `${e.id}::`);
          return (
            <tr key={e.id}>
              <td><strong>{e.name}</strong><div className="faint sm mono" title={e.command}>{e.exe || e.command}</div>{e.note && <div className="faint sm">{e.note}</div>}</td>
              <td><Badge kind={e.class === "system" || e.class === "security" || e.class === "driver" ? "info" : "na"}>{e.class_label || e.class}</Badge></td>
              <td>{e.enabled == null ? <Na /> : e.enabled ? <Badge kind="warn">attivo</Badge> : <Badge kind="ok">disattivato</Badge>}{e.exists === false && <Badge kind="crit" title="Il file indicato non esiste più">file mancante</Badge>}</td>
              <td className="sm">{e.publisher || <Na />}{(() => { const g = e.exe ? sigOf(e.exe) : undefined; if (!g) return null; return g.status === "valid" ? <div><Badge kind="ok" title={g.detail}>Firmato{g.signer ? ` da ${g.signer}` : ""}</Badge></div> : g.status === "unsigned" ? <div><Badge kind="na" title="Il file non ha una firma digitale: non significa che sia pericoloso">Non firmato</Badge></div> : g.status === "invalid" ? <div><Badge kind="warn" title={g.detail}>Firma non valida</Badge></div> : g.status === "missing" ? null : <div><Badge kind="na" title={g.detail}>Firma non verificabile</Badge></div>; })()}</td>
              <td className="num">{a ? <Btn small onClick={() => setSel(a)}>Disattiva…</Btn> : e.candidate ? <span className="faint sm">{e.candidate_reason}</span> : <span className="faint sm">non proponibile</span>}</td>
            </tr>
          );
        })}</tbody></table></div>
      {sel && <Modal title="Disattivare la voce di avvio" wide onClose={() => setSel(null)}><ActionCard a={sel} onDone={() => { setSel(null); onDone(); void list.reload(); }} /></Modal>}
      {askSig && (
        <Modal title="Controllare le firme dei programmi?" onClose={() => setAskSig(false)} footer={<>
          <Btn onClick={() => setAskSig(false)}>Annulla</Btn>
          <Btn variant="primary" busy={busy === "sig"} onClick={() => void run("sig", async () => { await call("startup_signatures_run", { confirmed: true }); setAskSig(false); await sigs.reload(); }, "Firme controllate.")}>Controlla</Btn>
        </>}>
          <p>Per verificare una firma digitale, Windows può collegarsi a internet e contattare i server dei certificati. Cobalto non invia nulla di suo e non carica i tuoi file da nessuna parte.</p>
          <p className="dim sm">Il controllo legge soltanto i programmi che partono con Windows. Non modifica nulla e può richiedere qualche decina di secondi.</p>
        </Modal>
      )}
    </Card>
  );
}

function Services({ actions, onDone }: { actions: ActionInfo[]; onDone: () => void }) {
  const list = useCall<ServiceInfo[]>("services_list", {});
  const [sel, setSel] = useState<ActionInfo | null>(null);
  if (list.error && !list.data) return <ErrorBox error={list.error} onRetry={list.reload} />;
  if (!list.data) return <Loading />;
  const third = list.data.filter((s) => s.third_party);
  return (
    <>
      <Notice kind="warn" title="Prudenza con i servizi" >Mai i servizi di Windows: solo quelli di altri programmi, da «automatico» a «manuale», annullabile. <Hint id="services" /></Notice>
      <Card title={`Servizi di terze parti (${third.length})`} flush>
        <div className="scroll-x"><table className="t"><thead><tr><th>Servizio</th><th>Stato</th><th>Avvio</th><th /></tr></thead>
          <tbody>{third.map((s) => {
            const a = actions.find((x) => x.id === "service_manual" && x.target === s.name);
            return (
              <tr key={s.name}><td><strong>{s.display || s.name}</strong><div className="faint sm mono">{s.path}</div></td><td>{s.state}</td><td>{s.start_mode}</td>
                <td className="num">{a ? <Btn small onClick={() => setSel(a)}>Metti in manuale…</Btn> : <span className="faint sm" title={s.reason}>{s.candidate ? "in attesa di verifica" : "non proponibile"}</span>}</td></tr>
            );
          })}</tbody></table></div>
        {sel && <Modal title="Servizio in avvio manuale" wide onClose={() => setSel(null)}><ActionCard a={sel} onDone={() => { setSel(null); onDone(); void list.reload(); }} /></Modal>}
      </Card>
    </>
  );
}

function Apps() {
  const list = useCall<AppEntry[]>("apps_list", {});
  if (list.error && !list.data) return <ErrorBox error={list.error} onRetry={list.reload} />;
  if (!list.data) return <Loading />;
  const sorted = [...list.data].sort((a, b) => (b.size_kb ?? -1) - (a.size_kb ?? -1));
  return (
    <Card title={`Programmi installati (${sorted.length})`} subtitle="Solo elenco: si disinstalla da «App installate»." flush>
      <div className="scroll-x"><table className="t"><thead><tr><th>Nome</th><th>Editore</th><th>Versione</th><th className="num">Dimensione</th></tr></thead>
        <tbody>{sorted.slice(0, 200).map((a, i) => <tr key={i}><td>{a.name}</td><td className="sm">{a.publisher || <Na />}</td><td className="sm">{a.version || <Na />}</td><td className="num">{a.size_kb != null ? bytes(a.size_kb * 1024) : <Na />}</td></tr>)}</tbody></table></div>
    </Card>
  );
}

function History() {
  const hist = useCall<OptHistoryRow[]>("optimizer_history", { limit: 100 });
  const backups = useCall<BackupRecord[]>("backups_list", {});
  const { busy, run } = useAction();
  const [conf, setConf] = useState<BackupRecord | null>(null);
  const list = backups.data ?? [];
  return (
    <>
      <Card title="Ripristini disponibili" subtitle="Ogni modifica reversibile salva lo stato precedente." hint="tiers">
        {!backups.data ? <Loading /> : list.length === 0 ? <p className="dim">Nessuna modifica effettuata finora: niente da ripristinare.</p> : (
          <table className="t"><thead><tr><th>Quando</th><th>Intervento</th><th>Stato</th><th /></tr></thead>
            <tbody>{list.map((b) => <tr key={b.id}><td>{dateTime(b.ts)}</td><td>{b.title}</td><td>{b.restored_ms ? <Badge kind="ok">ripristinato {dateTime(b.restored_ms)}</Badge> : <Badge kind="info">modifica attiva</Badge>}</td><td className="num">{!b.restored_ms && <Btn small onClick={() => setConf(b)}>Ripristina…</Btn>}</td></tr>)}</tbody></table>
        )}
      </Card>
      <Card title="Cronologia delle operazioni" flush>
        {!hist.data ? <Loading /> : hist.data.length === 0 ? <div className="card-body"><p className="dim">Ancora nessuna operazione.</p></div> : (
          <table className="t"><thead><tr><th>Quando</th><th>Operazione</th><th>Esito</th></tr></thead>
            <tbody>{hist.data.map((h) => <tr key={h.id}><td>{dateTime(h.ts)}</td><td>{h.title}</td><td><Badge kind={h.status === "fallita" ? "crit" : h.status.includes("ripristin") ? "info" : "ok"}>{h.status}</Badge></td></tr>)}</tbody></table>
        )}
      </Card>
      {conf && (
        <Modal title="Ripristinare lo stato precedente?" onClose={() => setConf(null)} footer={<><Btn onClick={() => setConf(null)}>Annulla</Btn><Btn variant="primary" busy={busy === "restore"} onClick={() => run("restore", async () => { const r = await call<{ message?: string }>("optimizer_restore", { backup_id: conf.id }); setConf(null); void backups.reload(); void hist.reload(); return r; }, "Stato precedente ripristinato.")}>Ripristina</Btn></>}>
          <p>«{conf.title}» verrà riportato com'era prima della modifica del {dateTime(conf.ts)}.</p>
          <p className="dim sm">Il ripristino rilegge lo stato attuale, lo confronta e riscrive solo ciò che l'app aveva modificato. Resta registrato nel registro operazioni.</p>
        </Modal>
      )}
    </>
  );
}
