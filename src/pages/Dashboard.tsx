import { useMemo, useState } from "react";
import { Badge, Bar, Btn, Card, Empty, ErrorBox, Hint, Loading, Modal, Notice, PageHeader, Stat, StatusBadge, CLASS_LABEL, type Kind } from "../components/ui";
import { QuickAction } from "../components/ActionCard";
import { ScoreRing, Sparkline } from "../components/charts";
import { learnEntry } from "../learn/content";
import { ago, bytes, DASH, freePct, mb, num, pct, temp } from "../lib/format";
import { DEFAULT_DASH, useAction, useApp, useCall, useLive } from "../lib/store";
import { call } from "../lib/api";
import type { Check, HealthResponse, InventoryResponse, ProcInfo, ScanOutput } from "../lib/types";

const SECTIONS: { id: string; title: string; text: string; local: boolean }[] = [
  { id: "live", title: "Prestazioni in tempo reale", text: "CPU, RAM, scheda video e temperatura con mini-grafico.", local: true },
  { id: "improve", title: "Miglioramenti rapidi", text: "Le modifiche sicure che puoi applicare con un clic.", local: true },
  { id: "disks", title: "Spazio sui dischi", text: "Quanto spazio libero hanno i dischi.", local: false },
  { id: "procs", title: "Processi più attivi", text: "I programmi che usano più CPU e RAM adesso.", local: true },
  { id: "unavail", title: "Misure non disponibili", text: "Cosa l'app non ha potuto misurare (non sono problemi).", local: false },
];

export default function Dashboard() {
  const { device, deviceId, isLocal, info, toast, refreshDevices, dashSections, setDashSections } = useApp();
  const show = (id: string) => dashSections.includes(id);
  const { live, buf } = useLive();
  const health = useCall<HealthResponse>("health_get", { device_id: deviceId }, { every: isLocal ? 15000 : undefined });
  const inv = useCall<InventoryResponse>("inventory_get", { device_id: deviceId }, { every: isLocal ? 10000 : undefined });
  const procs = useCall<ProcInfo[]>(isLocal && show("procs") ? "top_processes" : null, {}, { every: 4000 });
  const scan = useCall<ScanOutput>(isLocal && show("improve") ? "optimizer_scan" : null, {});
  const { busy, run } = useAction();
  const [open, setOpen] = useState<Check | null>(null);
  const [showWhy, setShowWhy] = useState(false);
  const [openCat, setOpenCat] = useState<string | null>(null);
  const [showCustom, setShowCustom] = useState(false);
  const [showUnavail, setShowUnavail] = useState(false);
  const [allAtt, setAllAtt] = useState(false);

  const report = health.data?.report ?? null;
  const inventory = inv.data?.inventory ?? null;
  const checks = useMemo(() => report?.categories.flatMap((c) => c.checks) ?? [], [report]);
  const problems = checks.filter((c) => (c.status === "warning" || c.status === "critical") && c.class === "real");
  const possible = checks.filter((c) => (c.status === "warning" || c.status === "critical") && c.class === "possible");
  const infos = checks.filter((c) => c.status === "info");
  const unavailable = checks.filter((c) => c.status === "unavailable");
  const hist = (f: (s: (typeof buf)[number]) => number | null) => buf.slice(-90).map(f);
  const gpu = live?.gpus[0];
  const attention = [...problems, ...possible, ...infos];
  const attShown = allAtt ? attention : attention.slice(0, 4);
  const factorOf = (id: string) => report?.factors.find((f) => f.check_id === id);
  const applicable = (scan.data?.actions ?? []).filter((a) => a.state === "applicable");
  const quick = applicable.filter((a) => a.tier === "A" || a.tier === "B").sort((x, y) => x.tier.localeCompare(y.tier));
  const advanced = applicable.length - quick.length;
  const alreadyOk = (scan.data?.actions ?? []).filter((a) => a.state === "already_applied").length;

  const saveAnalysis = () =>
    run("save", async () => {
      await call("health_get", { save: true });
      await refreshDevices();
    }, "Analisi salvata nello storico di questo PC.");
  const refresh = () =>
    run("refresh", async () => {
      await call("inventory_refresh", {});
      await call("health_get", { save: false });
      await Promise.all([inv.reload(), health.reload()]);
    }, "Inventario aggiornato.");

  if (health.error && !report && !health.loading) {
    return (
      <div className="page">
        <PageHeader title="Dashboard" />
        <ErrorBox error={health.error} onRetry={health.reload} />
      </div>
    );
  }

  return (
    <div className="page">
      <PageHeader
        title="Dashboard"
        subtitle={device ? `${device.name}${inventory?.os.caption ? ` · ${inventory.os.caption}` : ""}` : undefined}
        actions={
          <>
            {isLocal && <Btn onClick={refresh} busy={busy === "refresh"}>Aggiorna dati</Btn>}
            <Btn onClick={() => setShowCustom(true)} title="Scegli cosa mostrare in questa pagina">Personalizza</Btn>
            {isLocal && <Btn variant="primary" onClick={saveAnalysis} busy={busy === "save"} disabled={!report || report.total == null} title={report?.total == null ? "Servono più dati per salvare un'analisi" : undefined}>Salva questa analisi</Btn>}
          </>
        }
      />
      {!isLocal && <Notice kind="info" title="PC importato (sola lettura)">Stai vedendo l'ultima analisi salvata nel pacchetto, non dati in tempo reale.</Notice>}

      <div className="grid">
        <Card title="Salute generale" hint="health_score" actions={report && <Badge kind={report.coverage_pct >= 50 ? "ok" : "warn"} title="Quota di controlli realmente misurabili">copertura {report.coverage_pct}%</Badge>}>
          {!report ? (
            health.loading ? <Loading /> : <Empty title="Nessuna analisi disponibile">{isLocal ? "L'inventario del PC è ancora in raccolta." : "Il pacchetto non contiene un'analisi."}</Empty>
          ) : (
            <div className="score-hero">
              <div className="row" style={{ gap: 20, flexWrap: "nowrap" }}>
                <ScoreRing value={report.total} label={report.label.replace(" (dati parziali)", "")} size={150} />
                <div style={{ display: "grid", gap: 6, minWidth: 0 }}>
                  {report.total == null ? <p className="dim">Servono più misure per calcolare un punteggio.</p> : <p className="dim sm" style={{ margin: 0 }}>Calcolato su {report.coverage_pct}% dei controlli: quelli non misurabili non tolgono punti.</p>}
                  {report.coverage_pct < 50 && <span><Badge kind="warn" title="Meno della metà dei controlli era misurabile">dati parziali</Badge></span>}
                  <button className="chip" style={{ justifySelf: "start" }} onClick={() => setShowWhy(true)}>Come viene calcolato</button>
                </div>
              </div>
              <div>
                {report.categories.map((c) => (
                  <div key={c.id} className="cat-row" onClick={() => setOpenCat(openCat === c.id ? null : c.id)} role="button" tabIndex={0} onKeyDown={(e) => e.key === "Enter" && setOpenCat(openCat === c.id ? null : c.id)}>
                    <span>{c.name}</span>
                    <Bar value={c.score} kind={c.score == null ? "na" : c.score >= 90 ? "ok" : c.score >= 75 ? "accent" : c.score >= 55 ? "warn" : "crit"} />
                    <span className="n" title={c.score == null ? c.note ?? "Nessun controllo misurabile" : `${c.checks_available} controlli su ${c.checks_total}`}>{c.score ?? "—"}</span>
                  </div>
                ))}
              </div>
            </div>
          )}
          {report && openCat && (
            <div style={{ display: "grid", gap: 6, marginTop: 14 }}>
              {report.categories.find((c) => c.id === openCat)?.checks.map((c) => (
                <button key={c.id} className="check" onClick={() => setOpen(c)}>
                  <div className="top"><strong>{c.title}</strong><StatusBadge status={c.status} cls={c.class} /></div>
                  <span className="dim sm">{c.summary}</span>
                </button>
              ))}
              {report.categories.find((c) => c.id === openCat)?.note && <p className="dim sm">{report.categories.find((c) => c.id === openCat)?.note}</p>}
            </div>
          )}
        </Card>

        <Card title="Cosa richiede attenzione" subtitle="Prima i problemi misurati, poi gli indizi e i consigli.">
          {!report ? <Loading /> : attention.length === 0 ? (
            <Empty title="Tutto nella norma">{report.coverage_pct < 100 ? `Alcune misure non erano disponibili (${100 - report.coverage_pct}%): non contano come problemi.` : "Nessun problema e nessun consiglio da segnalare."}</Empty>
          ) : (
            <div className={`grid ${attShown.length > 1 ? "g2" : ""}`} style={{ gap: 8 }}>
              {attShown.map((c) => {
                const f = factorOf(c.id);
                return (
                  <button key={c.id} className="check" onClick={() => setOpen(c)}>
                    <div className="top"><strong>{c.title}</strong><span className="row" style={{ gap: 6 }}><StatusBadge status={c.status} cls={c.class} />{f && <Badge kind={f.status === "critical" ? "crit" : "warn"} title="Punti tolti al punteggio">−{num(f.points_lost, 1)} pt</Badge>}</span></div>
                    <span className="dim sm">{c.summary}</span>
                  </button>
                );
              })}
              {attention.length > 4 && <button className="chip" style={{ justifySelf: "start", gridColumn: "1 / -1" }} onClick={() => setAllAtt(!allAtt)}>{allAtt ? "Mostra meno" : `Mostra altri ${attention.length - 4}`}</button>}
            </div>
          )}
        </Card>
      </div>

      {isLocal && show("live") && (
        <div className="grid g4">
          <Card><Stat label="CPU" hint="cpu_usage" extra={learnEntry("cpu_usage")?.ctx?.({ inv: inventory, live })} value={pct(live?.cpu_pct, 0)} sub={`core più carico ${pct(live?.cpu_max_core_pct, 0)}`}><Sparkline values={hist((s) => s.cpu_pct)} max={100} /></Stat></Card>
          <Card><Stat label="RAM" hint="ram_usage" value={live ? pct((live.mem_used_mb / live.mem_total_mb) * 100, 0) : DASH} sub={live ? `${mb(live.mem_used_mb)} / ${mb(live.mem_total_mb)}` : undefined}><Sparkline values={hist((s) => (s.mem_used_mb / s.mem_total_mb) * 100)} max={100} /></Stat></Card>
          <Card><Stat label="Scheda video" hint="gpu_usage" value={gpu?.util_pct != null ? pct(gpu.util_pct, 0) : DASH} sub={gpu ? `${gpu.name}${gpu.temp_c != null ? ` · ${temp(gpu.temp_c)}` : ""}` : "Nessun dato dalla GPU"}><Sparkline values={hist((s) => s.gpus[0]?.util_pct ?? null)} max={100} color="var(--accent-2)" /></Stat></Card>
          <Card><Stat label="Temperatura CPU" hint="cpu_temp" extra={learnEntry("cpu_temp")?.ctx?.({ inv: inventory, live })} value={live?.cpu_temp_c.value != null ? temp(live.cpu_temp_c.value) : <span className="na-big">Non disponibile</span>} sub={live?.cpu_temp_c.value == null ? "Sensore non rilevato: non è un guasto" : live.cpu_temp_c.confidence === "low" ? "Stima a bassa affidabilità" : `Fonte: ${live.cpu_temp_c.source ?? "?"}`}><Sparkline values={hist((s) => s.cpu_temp_c.value)} max={100} color="var(--warn)" /></Stat></Card>
        </div>
      )}

      {isLocal && show("improve") && (
        <Card title="Miglioramenti rapidi" subtitle="Solo modifiche sicure e annullabili: prima vedi cosa cambia e l'app salva lo stato attuale." actions={<a className="chip" href="#/optimizer">Tutti in PC Optimizer</a>}>
          {!scan.data ? (
            scan.error ? <p className="dim sm">Non disponibili: {scan.error}</p> : <Loading />
          ) : quick.length === 0 ? (
            <div style={{ display: "grid", gap: 4 }}>
              <p className="dim" style={{ margin: 0 }}>Nessun miglioramento sicuro da applicare ora{alreadyOk > 0 ? `: ${alreadyOk} impostazioni ottimali sono già a posto` : ""}.</p>
              {alreadyOk === 0 && scan.data.notes[0] && <p className="faint sm" style={{ margin: 0 }}>{scan.data.notes[0]}</p>}
            </div>
          ) : (
            <div className="quick-list">
              {quick.slice(0, 4).map((a) => <QuickAction key={`${a.id}:${a.target ?? ""}`} a={a} onDone={() => { void scan.reload(); void health.reload(); }} />)}
            </div>
          )}
          {scan.data && (quick.length > 4 || advanced > 0) && (
            <p className="faint sm" style={{ marginBottom: 0 }}>
              {quick.length > 4 ? `Altri ${quick.length - 4} miglioramenti sicuri` : ""}{quick.length > 4 && advanced > 0 ? " e " : ""}{advanced > 0 ? `${advanced} ${advanced === 1 ? "azione avanzata" : "azioni avanzate"} (livello C/D)` : ""} in PC Optimizer.
            </p>
          )}
        </Card>
      )}

      {(show("disks") || (isLocal && show("procs"))) && (
        <div className={`grid ${show("disks") && isLocal && show("procs") ? "g2" : ""}`}>
          {show("disks") && (
            <Card title="Spazio sui dischi" hint="disk_space">
              {!inventory ? <Loading /> : inventory.volumes.filter((v) => !v.removable && v.total_bytes >= 1073741824).length === 0 ? <p className="dim">Nessun volume rilevato.</p> : (
                <div style={{ display: "grid", gap: 12 }}>
                  {inventory.volumes.filter((v) => !v.removable && v.total_bytes >= 1073741824).map((v) => {
                    const f = freePct(v.total_bytes, v.free_bytes);
                    const used = f == null ? null : 100 - f;
                    return (
                      <div key={v.mount}>
                        <div className="row"><strong>{v.mount}</strong><span className="dim sm">{v.label}</span><span className="spacer" /><span className="sm">{bytes(v.total_bytes - v.free_bytes)} usati di {bytes(v.total_bytes)} · {pct(f, 0)} libero</span></div>
                        <Bar value={used} kind={f != null && f < 10 ? "crit" : f != null && f < 15 ? "warn" : "accent"} />
                      </div>
                    );
                  })}
                </div>
              )}
            </Card>
          )}
          {isLocal && show("procs") && (
            <Card title="Processi più attivi" subtitle="Aggiornati ogni pochi secondi">
              {!procs.data ? <Loading /> : (
                <table className="t">
                  <thead><tr><th>Programma</th><th className="num">CPU</th><th className="num">RAM</th></tr></thead>
                  <tbody>
                    {procs.data.slice(0, 5).map((p) => (
                      <tr key={p.name}><td title={p.note}>{p.name}{p.count > 1 && <span className="faint"> ×{p.count}</span>}</td><td className="num">{pct(p.cpu_pct, 0)}</td><td className="num">{mb(p.mem_mb)}</td></tr>
                    ))}
                  </tbody>
                </table>
              )}
            </Card>
          )}
        </div>
      )}

      {show("unavail") && unavailable.length > 0 && (
        <p className="faint sm">
          {unavailable.length} {unavailable.length === 1 ? "misura non disponibile" : "misure non disponibili"} (non sono problemi e non tolgono punti).{" "}
          <button className="chip" onClick={() => setShowUnavail(true)}>Vedi quali</button>
        </p>
      )}
      {report && <p className="faint sm">Analisi calcolata {ago(report.generated_ms)}.</p>}

      {open && <CheckModal check={open} onClose={() => setOpen(null)} />}
      {showCustom && (
        <Modal title="Personalizza la Dashboard" onClose={() => setShowCustom(false)} footer={<>
          <Btn onClick={() => setDashSections(DEFAULT_DASH)}>Ripristina predefiniti</Btn>
          <Btn variant="primary" onClick={() => setShowCustom(false)}>Fatto</Btn>
        </>}>
          <p className="dim sm" style={{ margin: 0 }}>«Salute generale» e «Cosa richiede attenzione» sono sempre visibili. Scegli cosa mostrare sotto: la scelta viene ricordata su questo PC.</p>
          {SECTIONS.filter((x) => isLocal || !x.local).map((x) => (
            <label key={x.id} className="switch">
              <input type="checkbox" checked={show(x.id)} onChange={(e) => setDashSections(e.target.checked ? [...dashSections, x.id] : dashSections.filter((y) => y !== x.id))} />
              <span><strong>{x.title}</strong><br /><span className="dim sm">{x.text}</span></span>
            </label>
          ))}
        </Modal>
      )}
      {showUnavail && (
        <Modal title={`Misure non disponibili (${unavailable.length})`} onClose={() => setShowUnavail(false)} footer={<Btn variant="primary" onClick={() => setShowUnavail(false)}>Chiudi</Btn>}>
          <p className="dim sm" style={{ margin: 0 }}>Non sono problemi del PC: l'app non ha potuto misurarle e non toglie punti.</p>
          <ul className="mini-list">
            {unavailable.map((c) => <li key={c.id}><strong>{c.title}</strong> <span className="dim sm">{c.summary}</span></li>)}
          </ul>
          {isLocal && info && info.is_windows && !info.is_admin && <p className="dim sm">Alcune misure richiedono l'avvio come amministratore: vedi Impostazioni → Sensori.</p>}
        </Modal>
      )}
      {showWhy && report && (
        <Modal title="Come viene calcolato il punteggio" onClose={() => setShowWhy(false)} wide footer={<Btn onClick={() => { setShowWhy(false); window.location.hash = "#/settings"; toast("Pesi e soglie sono in Impostazioni → Punteggio.", "info"); }}>Modifica pesi e soglie</Btn>}>
          <p>{report.method}</p>
          <table className="t"><thead><tr><th>Categoria</th><th className="num">Peso</th><th className="num">Punteggio</th><th className="num">Controlli misurati</th></tr></thead>
            <tbody>{report.categories.map((c) => <tr key={c.id}><td>{c.name}</td><td className="num">{c.weight}</td><td className="num">{c.score ?? "—"}</td><td className="num">{c.checks_available}/{c.checks_total}</td></tr>)}</tbody></table>
          <p className="dim sm">Una categoria senza controlli misurabili è esclusa dalla media (non vale zero). Penalità: avviso −{report.config.penalty_warning}, critico −{report.config.penalty_critical}; le anomalie «possibili» contano ×{report.config.possible_factor}.</p>
        </Modal>
      )}
    </div>
  );
}

export function CheckModal({ check, onClose }: { check: Check; onClose: () => void }) {
  const e = learnEntry(check.learn_id);
  const kind: Kind = check.status === "critical" ? "crit" : check.status === "warning" ? "warn" : check.status === "ok" ? "ok" : "na";
  return (
    <Modal title={check.title} onClose={onClose} footer={e ? <Btn onClick={() => { window.location.hash = `#/learn/${e.id}`; onClose(); }}>Approfondisci in Learn Mode</Btn> : undefined}>
      <div className="row"><StatusBadge status={check.status} cls={check.class} /><Badge kind={kind === "na" ? "na" : "accent"}>{CLASS_LABEL[check.class]}</Badge>{check.penalty > 0 && <Badge kind="warn">−{num(check.penalty, 1)} punti</Badge>}</div>
      <p>{check.summary}</p>
      {check.evidence.length > 0 && <div><strong>Prove misurate</strong><ul className="mini-list">{check.evidence.map((x, i) => <li key={i}>{x}</li>)}</ul></div>}
      {check.fix_hint && <Notice kind="info" title="Cosa fare">{check.fix_hint}</Notice>}
      {check.class === "unavailable" && <p className="dim sm">Questa voce non è un problema: indica solo che l'app non ha potuto misurare il dato, e non toglie punti.</p>}
      {e && <div><strong>Cosa significa <Hint id={e.id} /></strong><p className="dim">{e.what}</p></div>}
    </Modal>
  );
}
