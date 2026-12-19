import { useMemo, useState } from "react";
import { Badge, Bar, Btn, Card, Empty, ErrorBox, Hint, Loading, Modal, Notice, PageHeader, Stat, StatusBadge, CLASS_LABEL, type Kind } from "../components/ui";
import { ScoreRing, Sparkline } from "../components/charts";
import { learnEntry } from "../learn/content";
import { ago, bytes, DASH, freePct, mb, num, pct, rate, temp } from "../lib/format";
import { useAction, useApp, useCall, useLive } from "../lib/store";
import { call } from "../lib/api";
import type { Check, HealthResponse, InventoryResponse, ProcInfo } from "../lib/types";

export default function Dashboard() {
  const { device, deviceId, isLocal, info, toast, refreshDevices } = useApp();
  const { live, buf } = useLive();
  const health = useCall<HealthResponse>("health_get", { device_id: deviceId }, { every: isLocal ? 15000 : undefined });
  const inv = useCall<InventoryResponse>("inventory_get", { device_id: deviceId }, { every: isLocal ? 10000 : undefined });
  const procs = useCall<ProcInfo[]>(isLocal ? "top_processes" : null, {}, { every: 4000 });
  const { busy, run } = useAction();
  const [open, setOpen] = useState<Check | null>(null);
  const [showWhy, setShowWhy] = useState(false);
  const [openCat, setOpenCat] = useState<string | null>(null);

  const report = health.data?.report ?? null;
  const inventory = inv.data?.inventory ?? null;
  const checks = useMemo(() => report?.categories.flatMap((c) => c.checks) ?? [], [report]);
  const problems = checks.filter((c) => (c.status === "warning" || c.status === "critical") && c.class === "real");
  const possible = checks.filter((c) => (c.status === "warning" || c.status === "critical") && c.class === "possible");
  const infos = checks.filter((c) => c.status === "info");
  const unavailable = checks.filter((c) => c.status === "unavailable");
  const hist = (f: (s: (typeof buf)[number]) => number | null) => buf.slice(-90).map(f);
  const gpu = live?.gpus[0];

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
          isLocal ? (
            <>
              <Btn onClick={refresh} busy={busy === "refresh"}>Aggiorna dati</Btn>
              <Btn variant="primary" onClick={saveAnalysis} busy={busy === "save"} disabled={!report || report.total == null} title={report?.total == null ? "Servono più dati per salvare un'analisi" : undefined}>Salva questa analisi</Btn>
            </>
          ) : undefined
        }
      />
      {!isLocal && <Notice kind="info" title="PC importato (sola lettura)">Stai vedendo l'ultima analisi salvata nel pacchetto, non dati in tempo reale.</Notice>}

      <div className="grid g-main">
        <Card title="Salute generale" hint="health_score" actions={report && <Badge kind={report.coverage_pct >= 50 ? "ok" : "warn"} title="Quota di controlli realmente misurabili">copertura {report.coverage_pct}%</Badge>}>
          {!report ? (
            health.loading ? <Loading /> : <Empty title="Nessuna analisi disponibile">{isLocal ? "L'inventario del PC è ancora in raccolta." : "Il pacchetto non contiene un'analisi."}</Empty>
          ) : (
            <div style={{ display: "grid", gap: 14 }}>
              <div className="row" style={{ gap: 20, flexWrap: "nowrap" }}>
                <ScoreRing value={report.total} label={report.label.replace(" (dati parziali)", "")} size={150} />
                <div style={{ display: "grid", gap: 6, minWidth: 0 }}>
                  {report.total == null ? <p className="dim">Servono più misure per calcolare un punteggio.</p> : <p className="dim sm" style={{ margin: 0 }}>Calcolato su {report.coverage_pct}% dei controlli: quelli non misurabili non tolgono punti.</p>}
                  {report.coverage_pct < 50 && <Badge kind="warn" title="Meno della metà dei controlli era misurabile">dati parziali</Badge>}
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

        <Card title="Cosa pesa sul punteggio" subtitle="Solo i controlli che hanno tolto punti, dal più influente.">
          {!report ? <Loading /> : report.factors.length === 0 ? (
            <Empty title="Nessun controllo ha tolto punti">{report.coverage_pct < 100 ? `Alcune misure non erano disponibili (${100 - report.coverage_pct}%): non contano come problemi.` : "Tutti i controlli sono nella norma."}</Empty>
          ) : (
            <div style={{ display: "grid", gap: 8 }}>
              {report.factors.slice(0, 7).map((f) => {
                const c = checks.find((x) => x.id === f.check_id);
                return (
                  <button key={f.check_id} className="check" onClick={() => c && setOpen(c)}>
                    <div className="top"><strong>{f.title}</strong><span><Badge kind={f.class === "possible" ? "info" : "na"}>{CLASS_LABEL[f.class]}</Badge> <Badge kind={f.status === "critical" ? "crit" : "warn"}>−{num(f.points_lost, 1)} pt</Badge></span></div>
                    <span className="dim sm">{f.summary}</span>
                  </button>
                );
              })}
            </div>
          )}
        </Card>
      </div>

      {isLocal && (
        <div className="grid g4">
          <Card><Stat label="CPU" hint="cpu_usage" extra={learnEntry("cpu_usage")?.ctx?.({ inv: inventory, live })} value={pct(live?.cpu_pct, 0)} sub={`core più carico ${pct(live?.cpu_max_core_pct, 0)}`}><Sparkline values={hist((s) => s.cpu_pct)} max={100} /></Stat></Card>
          <Card><Stat label="RAM" hint="ram_usage" value={live ? pct((live.mem_used_mb / live.mem_total_mb) * 100, 0) : DASH} sub={live ? `${mb(live.mem_used_mb)} / ${mb(live.mem_total_mb)}` : undefined}><Sparkline values={hist((s) => (s.mem_used_mb / s.mem_total_mb) * 100)} max={100} /></Stat></Card>
          <Card><Stat label="Scheda video" hint="gpu_usage" value={gpu?.util_pct != null ? pct(gpu.util_pct, 0) : DASH} sub={gpu ? `${gpu.name}${gpu.temp_c != null ? ` · ${temp(gpu.temp_c)}` : ""}` : "Nessun dato dalla GPU"}><Sparkline values={hist((s) => s.gpus[0]?.util_pct ?? null)} max={100} color="var(--accent-2)" /></Stat></Card>
          <Card><Stat label="Temperatura CPU" hint="cpu_temp" extra={learnEntry("cpu_temp")?.ctx?.({ inv: inventory, live })} value={live?.cpu_temp_c.value != null ? temp(live.cpu_temp_c.value) : <span className="na-big">Non disponibile</span>} sub={live?.cpu_temp_c.value == null ? "Sensore non rilevato: non è un guasto" : live.cpu_temp_c.confidence === "low" ? "Stima a bassa affidabilità" : `Fonte: ${live.cpu_temp_c.source ?? "?"}`}><Sparkline values={hist((s) => s.cpu_temp_c.value)} max={100} color="var(--warn)" /></Stat></Card>
        </div>
      )}

      <div className="grid g3">
        <Card title="Da sistemare" subtitle="Problemi misurati realmente">
          {problems.length === 0 ? <p className="dim">Nessun problema reale rilevato{report && report.coverage_pct < 100 ? ", tra i controlli disponibili" : ""}.</p> : <CheckList items={problems} onOpen={setOpen} />}
        </Card>
        <Card title="Possibili anomalie" subtitle="Indizi, non prove: contano la metà">
          {possible.length === 0 ? <p className="dim">Nessuna anomalia sospetta.</p> : <CheckList items={possible} onOpen={setOpen} />}
        </Card>
        <Card title="Da sapere" subtitle="Informazioni e consigli senza urgenza">
          {infos.length === 0 ? <p className="dim">Niente da segnalare.</p> : <CheckList items={infos} onOpen={setOpen} />}
        </Card>
      </div>

      <div className="grid g2">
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
        <Card title="Processi più attivi" subtitle={isLocal ? "Aggiornati ogni pochi secondi" : undefined}>
          {!isLocal ? <p className="dim">Non disponibile per un PC importato.</p> : !procs.data ? <Loading /> : (
            <table className="t">
              <thead><tr><th>Programma</th><th className="num">CPU</th><th className="num">RAM</th></tr></thead>
              <tbody>
                {procs.data.slice(0, 6).map((p) => (
                  <tr key={p.name}><td title={p.note}>{p.name}{p.count > 1 && <span className="faint"> ×{p.count}</span>}</td><td className="num">{pct(p.cpu_pct, 0)}</td><td className="num">{mb(p.mem_mb)}</td></tr>
                ))}
              </tbody>
            </table>
          )}
        </Card>
      </div>

      {isLocal && (
        <Card title="Rete e disco" subtitle="Velocità attuali">
          <div className="grid g4">
            <Stat label="Download" value={rate(live?.net_rx_bps)} />
            <Stat label="Upload" value={rate(live?.net_tx_bps)} />
            <Stat label="Lettura disco" value={rate(live?.disk_read_bps)} />
            <Stat label="Scrittura disco" value={rate(live?.disk_write_bps)} />
          </div>
        </Card>
      )}

      {unavailable.length > 0 && (
        <Card title={`Misure non disponibili (${unavailable.length})`} subtitle="Non sono problemi del PC: l'app non ha potuto misurarle e non toglie punti.">
          <ul className="mini-list">
            {unavailable.map((c) => (
              <li key={c.id}><button className="chip" onClick={() => setOpen(c)}>{c.title}</button> <span className="dim sm">{c.summary}</span></li>
            ))}
          </ul>
          {isLocal && info && info.is_windows && !info.is_admin && <p className="dim sm" style={{ marginTop: 10 }}>Alcune misure richiedono l'avvio come amministratore: vedi Impostazioni → Sensori.</p>}
        </Card>
      )}
      {report && <p className="faint sm">Analisi calcolata {ago(report.generated_ms)}.</p>}

      {open && <CheckModal check={open} onClose={() => setOpen(null)} />}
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

function CheckList({ items, onOpen }: { items: Check[]; onOpen: (c: Check) => void }) {
  return (
    <div style={{ display: "grid", gap: 8 }}>
      {items.map((c) => (
        <button key={c.id} className="check" onClick={() => onOpen(c)}>
          <div className="top"><strong>{c.title}</strong><StatusBadge status={c.status} cls={c.class} /></div>
          <span className="dim sm">{c.summary}</span>
        </button>
      ))}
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
