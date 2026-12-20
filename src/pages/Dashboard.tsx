import { useMemo, useState, type ReactNode } from "react";
import { Badge, Bar, Btn, Card, Empty, ErrorBox, Hint, Loading, Modal, Notice, PageHeader, Stat, StatusBadge, Tile, CLASS_LABEL, type Kind } from "../components/ui";
import { BOLT, Hero, Poster, PosterAction, ShelfHead, gameColor } from "../components/Shelf";
import { NAV } from "../nav";
import { ApplyButton } from "../components/ActionCard";
import { SolutionList } from "../components/Solutions";
import { CrashModal } from "../components/CrashModal";
import { TuningModal } from "../components/TuningCard";
import { ScoreRing, Sparkline } from "../components/charts";
import { learnEntry } from "../learn/content";
import { ago, bytes, DASH, freePct, mb, num, pct, temp } from "../lib/format";
import { DEFAULT_DASH, useAction, useApp, useCall, useLive } from "../lib/store";
import { causeKind, CAUSE_STATUS_LABEL, VERDICT_COLOR } from "../lib/verdict";
import { call } from "../lib/api";
import type { Check, CleanGame, CleanScan, HealthResponse, InventoryResponse, MaintItem, ProcInfo, ScanOutput, TuneItem, Verdict } from "../lib/types";

const PC_TILES = ["hardware", "monitor", "storage", "optimizer", "updates", "maintenance"];

const SECTIONS: { id: string; title: string; text: string; local: boolean }[] = [
  { id: "live", title: "Prestazioni in tempo reale", text: "CPU, RAM, scheda video e temperatura con mini-grafico.", local: true },
  { id: "improve", title: "Consigli e pulizia in «Cosa fare ora»", text: "Miglioramenti sicuri, spazio recuperabile e impostazioni da controllare, insieme ai problemi.", local: true },
  { id: "disks", title: "Spazio sui dischi", text: "Quanto spazio libero hanno i dischi.", local: false },
  { id: "procs", title: "Processi più attivi", text: "I programmi che usano più CPU e RAM adesso.", local: true },
  { id: "unavail", title: "Misure non disponibili", text: "Cosa l'app non ha potuto misurare (non sono problemi).", local: false },
];

export default function Dashboard() {
  const { deviceId, isLocal, info, toast, refreshDevices, dashSections, setDashSections } = useApp();
  const show = (id: string) => dashSections.includes(id);
  const { live, buf } = useLive();
  const health = useCall<HealthResponse>("health_get", { device_id: deviceId }, { every: isLocal ? 15000 : undefined });
  const inv = useCall<InventoryResponse>("inventory_get", { device_id: deviceId }, { every: isLocal ? 10000 : undefined });
  const verdictQ = useCall<Verdict>(isLocal ? "verdict_get" : null, {}, { every: 30000 });
  const maintQ = useCall<MaintItem[]>(isLocal ? "maintenance_get" : null, {});
  const procs = useCall<ProcInfo[]>(isLocal && show("procs") ? "top_processes" : null, {}, { every: 4000 });
  const scan = useCall<ScanOutput>(isLocal && show("improve") ? "optimizer_scan" : null, {});
  const clean = useCall<CleanScan>(isLocal && show("improve") && info?.is_windows ? "clean_scan" : null, { cached: true });
  const tune = useCall<TuneItem[]>(isLocal && show("improve") && info?.is_windows ? "tuning_scan" : null, {});
  const { busy, run } = useAction();
  const [open, setOpen] = useState<Check | null>(null);
  const [showWhy, setShowWhy] = useState(false);
  const [openCat, setOpenCat] = useState<string | null>(null);
  const [showCustom, setShowCustom] = useState(false);
  const [showUnavail, setShowUnavail] = useState(false);
  const [allAtt, setAllAtt] = useState(false);
  const [showCats, setShowCats] = useState(false);
  const [crash, setCrash] = useState(false);
  const [tuneOpen, setTune] = useState<TuneItem | null>(null);

  const report = health.data?.report ?? null;
  const inventory = inv.data?.inventory ?? null;
  const checks = useMemo(() => report?.categories.flatMap((c) => c.checks) ?? [], [report]);
  const solutions = verdictQ.data?.solutions ?? [];
  // Un controllo già spiegato da una soluzione («Pulisci la polvere»…) non si ripete come avviso a parte.
  const covered = new Set(solutions.flatMap((x) => x.basis));
  const problems = checks.filter((c) => (c.status === "warning" || c.status === "critical") && c.class === "real" && !covered.has(c.id));
  const possible = checks.filter((c) => (c.status === "warning" || c.status === "critical") && c.class === "possible" && !covered.has(c.id));
  const infos = checks.filter((c) => c.status === "info" && !covered.has(c.id));
  const unavailable = checks.filter((c) => c.status === "unavailable");
  const hist = (f: (s: (typeof buf)[number]) => number | null) => buf.slice(-90).map(f);
  const gpu = live?.gpus[0];
  const applicable = (scan.data?.actions ?? []).filter((a) => a.state === "applicable");
  const quick = applicable.filter((a) => a.tier === "A" || a.tier === "B").sort((x, y) => x.tier.localeCompare(y.tier));
  const sugg = (tune.data ?? []).filter((t) => t.state === "suggest");
  const cleanBytes = (clean.data?.entries ?? []).filter((e) => e.selected && e.available && !(e.needs_admin && !clean.data?.is_admin)).reduce((n, e) => n + (e.bytes ?? 0), 0);
  const GB = 1073741824;

  // Un'unica lista, in ordine di importanza. Ogni riga dice cosa succede e ha UN solo pulsante.
  type Todo = { key: string; tone: "crit" | "warn" | "info"; title: string; text: ReactNode; action: ReactNode };
  const todos: Todo[] = [];
  for (const c of problems) todos.push({ key: c.id, tone: c.status === "critical" ? "crit" : "warn", title: c.title, text: c.summary, action: <Btn small onClick={() => setOpen(c)}>Dettagli</Btn> });
  if (isLocal && show("improve")) {
    if (cleanBytes >= 0.5 * GB) todos.push({ key: "clean", tone: "info", title: `Puoi liberare circa ${bytes(cleanBytes)}`, text: "File temporanei, rapporti di errore e cache che Windows può rigenerare.", action: <a className="btn primary sm" href="#/storage/clean">Pulisci…</a> });
    for (const t of sugg) todos.push({ key: t.id, tone: "info", title: t.title, text: t.summary, action: <Btn small onClick={() => setTune(t)}>Come fare</Btn> });
    for (const a of quick.slice(0, 2)) todos.push({ key: `q:${a.id}:${a.target ?? ""}`, tone: "info", title: a.title, text: a.problem, action: <ApplyButton a={a} onDone={() => { void scan.reload(); void health.reload(); }} /> });
  }
  for (const c of possible) todos.push({ key: c.id, tone: "warn", title: c.title, text: c.summary, action: <Btn small onClick={() => setOpen(c)}>Dettagli</Btn> });
  for (const c of infos) todos.push({ key: c.id, tone: "info", title: c.title, text: c.summary, action: <Btn small onClick={() => setOpen(c)}>Dettagli</Btn> });
  // Promemoria di manutenzione: solo per le voci che hai segnato tu e che sono scadute.
  for (const m of (maintQ.data ?? []).filter((x) => x.state === "due")) todos.unshift({ key: `maint:${m.id}`, tone: "info", title: `${m.title}: da rifare`, text: `Passati ${Math.round(m.months_ago ?? 0)} mesi dall'ultima volta.`, action: <a className="btn ghost sm" href="#/maintenance">Apri</a> });
  const todoShown = allAtt ? todos : todos.slice(0, 3);
  const verdict = !report ? "" : report.total == null ? "Servono più misure per dare un voto." : problems.length === 0 && possible.length === 0 ? "Nessun problema misurato." : `${problems.length > 0 ? `${problems.length} ${problems.length === 1 ? "problema misurato" : "problemi misurati"}` : "Nessun problema misurato"}${possible.length > 0 ? `, ${possible.length} ${possible.length === 1 ? "cosa da tenere d'occhio" : "cose da tenere d'occhio"}` : ""}.`;

  const gamesQ = useCall<CleanGame[]>(isLocal ? "clean_games_list" : null, {});
  const gameList = gamesQ.data ?? [];
  // La scheda in evidenza: il primo gioco usabile che Cobalto non ha ancora toccato; altrimenti la salute del PC.
  const featured = gameList.find((g) => g.usable && !g.tuned && !g.running) ?? null;
  const heroTitle = !report ? "Un momento…" : report.total == null ? "Servono più misure" : problems.length === 0 && possible.length === 0 ? "Il tuo PC sta bene" : "Ci sono cose da guardare";
  const scrollTodo = () => document.getElementById("shelf-todo")?.scrollIntoView({ behavior: "smooth", block: "start" });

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
        <PageHeader title="Home" />
        <ErrorBox error={health.error} onRetry={health.reload} />
      </div>
    );
  }

  return (
    <div className="page">
      {!isLocal && <Notice kind="info" title="PC importato (sola lettura)">Stai vedendo l'ultima analisi salvata nel pacchetto, non dati in tempo reale.</Notice>}

      <Hero
        color={featured ? gameColor(featured.name) : undefined}
        eyebrow={featured ? "Consigliato per il tuo PC" : "Salute del PC"}
        title={featured ? featured.name : heroTitle}
        sub={featured ? "Impostazioni video su misura per questo PC. Se non ti trovi bene, torni com'era prima con un tocco." : verdict || (health.loading ? "Sto leggendo il tuo PC…" : undefined)}
        chip={report && (
          <button className="score-chip" onClick={() => setShowCats(true)} aria-label={`Salute del PC: ${report.total ?? "non calcolabile"}. Apri i dettagli`}>
            <b>{report.total ?? "—"}</b>
            <span>Salute del PC</span>
          </button>
        )}
        actions={featured ? (
          <>
            <a className="pill-btn solid" href={`#/games/${encodeURIComponent(featured.id)}/ottimizza`}>{BOLT}Ottimizza per questo PC</a>
            <a className="pill-btn" href="#/games">Tutti i giochi</a>
          </>
        ) : (
          <>
            {todos.length > 0 && <button className="pill-btn solid" onClick={scrollTodo}>Cosa fare ora</button>}
            {isLocal && <button className="pill-btn" onClick={refresh} disabled={busy === "refresh"}>Aggiorna dati</button>}
          </>
        )}
      />

      {isLocal && verdictQ.data && (
        <a className="verdict-strip" href="#/diagnosis" style={{ "--vc": VERDICT_COLOR[verdictQ.data.kind] } as React.CSSProperties} aria-label="Apri la diagnosi: perché il PC laggia">
          <span className="verdict-main">
            <span className="verdict-eyebrow">Perché il PC laggia?</span>
            <strong>{verdictQ.data.headline}</strong>
          </span>
          <span className="verdict-causes">
            {verdictQ.data.causes.map((c) => (
              <span key={c.id} className="verdict-cause">
                <span className="dim sm">{c.label}</span>
                <Badge kind={causeKind(c)}>{CAUSE_STATUS_LABEL[c.id][c.status]}</Badge>
              </span>
            ))}
          </span>
        </a>
      )}

      {isLocal && gamesQ.data && (
        <section aria-label="I tuoi giochi">
          <ShelfHead title="I tuoi giochi" />
          <div className="posters">
            {gameList.slice(0, 4).map((g) => <Poster key={g.id} g={g} />)}
            {gameList.length === 0 ? <PosterAction href="#/games" label="Aggiungi un gioco" icon="plus" /> : <PosterAction href="#/games" label={gameList.length > 4 ? `Tutti i giochi (${gameList.length})` : "Tutti i giochi"} icon="arrow" />}
          </div>
        </section>
      )}

      <section id="shelf-todo" aria-label="Cosa fare ora">
        <ShelfHead title="Cosa fare ora" actions={isLocal && <a className="chip" href="#/optimizer">Tutti gli interventi</a>} />
        <Card>
          {!report ? <Loading /> : todos.length === 0 && solutions.length === 0 ? (
            <Empty title="Niente da fare">{report.coverage_pct < 100 ? `Alcune misure non erano disponibili (${100 - report.coverage_pct}%): non contano come problemi.` : "Nessun problema e nessun consiglio da segnalare."}</Empty>
          ) : (
            <div className="todo-list">
              {solutions.length > 0 && <SolutionList items={solutions} limit={3} />}
              {todoShown.map((t) => (
                <div key={t.key} className={`todo ${t.tone}`}>
                  <span className="dot" aria-hidden />
                  <div className="todo-text"><strong>{t.title}</strong><span className="dim sm">{t.text}</span></div>
                  <div className="todo-act">{t.action}</div>
                </div>
              ))}
              {todos.length > 3 && <button className="chip" style={{ justifySelf: "start" }} onClick={() => setAllAtt(!allAtt)}>{allAtt ? "Mostra meno" : `Mostra altri ${todos.length - 3}`}</button>}
            </div>
          )}
        </Card>
      </section>

      <section aria-label="Il mio PC">
        <ShelfHead title="Il mio PC" actions={<a className="chip" href="#/pc">Tutto</a>} />
        <div className="tile-grid">
          {NAV.filter((n) => PC_TILES.includes(n.id) && (isLocal || !n.localOnly)).sort((x, y) => PC_TILES.indexOf(x.id) - PC_TILES.indexOf(y.id)).map((n) => (
            <Tile key={n.id} href={`#/${n.id}`} icon={n.icon} title={n.label} text={n.blurb} />
          ))}
        </div>
      </section>

      {isLocal && show("live") && (
        <div className="grid g4">
          <Card><Stat label="CPU" hint="cpu_usage" value={pct(live?.cpu_pct, 0)} sub={`core più carico ${pct(live?.cpu_max_core_pct, 0)}`}><Sparkline values={hist((s) => s.cpu_pct)} max={100} /></Stat></Card>
          <Card><Stat label="RAM" hint="ram_usage" value={live ? pct((live.mem_used_mb / live.mem_total_mb) * 100, 0) : DASH} sub={live ? `${mb(live.mem_used_mb)} / ${mb(live.mem_total_mb)}` : undefined}><Sparkline values={hist((s) => (s.mem_used_mb / s.mem_total_mb) * 100)} max={100} /></Stat></Card>
          <Card><Stat label="Scheda video" hint="gpu_usage" value={gpu?.util_pct != null ? pct(gpu.util_pct, 0) : DASH} sub={gpu ? `${gpu.name}${gpu.temp_c != null ? ` · ${temp(gpu.temp_c)}` : ""}` : "Nessun dato dalla GPU"}><Sparkline values={hist((s) => s.gpus[0]?.util_pct ?? null)} max={100} color="var(--accent-2)" /></Stat></Card>
          <Card><Stat label="Temperatura CPU" hint="cpu_temp" value={live?.cpu_temp_c.value != null ? temp(live.cpu_temp_c.value) : <span className="na-big">Non disponibile</span>} sub={live?.cpu_temp_c.value == null ? "Sensore non rilevato: non è un guasto" : live.cpu_temp_c.confidence === "low" ? "Stima a bassa affidabilità" : `Fonte: ${live.cpu_temp_c.source ?? "?"}`}><Sparkline values={hist((s) => s.cpu_temp_c.value)} max={100} color="var(--warn)" /></Stat></Card>
        </div>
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
      {report && (
        <div className="row" style={{ gap: 10 }}>
          <span className="faint sm">Analisi calcolata {ago(report.generated_ms)}.</span>
          {isLocal && <button className="chip" onClick={refresh} disabled={busy === "refresh"}>Aggiorna dati</button>}
          {isLocal && <button className="chip" onClick={saveAnalysis} disabled={report.total == null || busy === "save"} title={report.total == null ? "Servono più dati per salvare un'analisi" : "Salva questa analisi nello storico del PC"}>Salva questa analisi</button>}
          <button className="chip" onClick={() => setShowCustom(true)} title="Scegli cosa mostrare in questa pagina">Personalizza</button>
        </div>
      )}

      {showCats && report && (
        <Modal title="Salute del PC" onClose={() => setShowCats(false)} footer={<Btn onClick={() => { setShowCats(false); setShowWhy(true); }}>Come viene calcolato</Btn>}>
          <div className="hero-score">
            <ScoreRing value={report.total} label={report.label.replace(" (dati parziali)", "")} size={150} />
            <p className="verdict">{verdict}</p>
          </div>
          {report.coverage_pct < 50 && <Notice kind="warn" title="Dati parziali">Meno della metà dei controlli era misurabile.</Notice>}
          <div>
            {report.categories.map((c) => (
              <div key={c.id} className="cat-row" onClick={() => setOpenCat(openCat === c.id ? null : c.id)} role="button" tabIndex={0} onKeyDown={(e) => e.key === "Enter" && setOpenCat(openCat === c.id ? null : c.id)}>
                <span>{c.name}</span>
                <Bar value={c.score} kind={c.score == null ? "na" : c.score >= 90 ? "ok" : c.score >= 75 ? "accent" : c.score >= 55 ? "warn" : "crit"} />
                <span className="n" title={c.score == null ? c.note ?? "Nessun controllo misurabile" : `${c.checks_available} controlli su ${c.checks_total}`}>{c.score ?? "—"}</span>
              </div>
            ))}
            {openCat && (
              <div style={{ display: "grid", gap: 6, marginTop: 10 }}>
                {report.categories.find((c) => c.id === openCat)?.checks.map((c) => (
                  <button key={c.id} className="check" onClick={() => { setShowCats(false); setOpen(c); }}>
                    <div className="top"><strong>{c.title}</strong><StatusBadge status={c.status} cls={c.class} /></div>
                    <span className="dim sm">{c.summary}</span>
                  </button>
                ))}
                {report.categories.find((c) => c.id === openCat)?.note && <p className="dim sm">{report.categories.find((c) => c.id === openCat)?.note}</p>}
              </div>
            )}
          </div>
        </Modal>
      )}
      {open && <CheckModal check={open} onClose={() => setOpen(null)} onCrash={isLocal && info?.is_windows && open.id === "hw_crashes" ? () => { setOpen(null); setCrash(true); } : undefined} />}
      {crash && <CrashModal onClose={() => setCrash(false)} />}
      {tuneOpen && <TuningModal item={tuneOpen} onClose={() => setTune(null)} />}
      {showCustom && (
        <Modal title="Personalizza la Home" onClose={() => setShowCustom(false)} footer={<>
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

export function CheckModal({ check, onClose, onCrash }: { check: Check; onClose: () => void; onCrash?: () => void }) {
  const e = learnEntry(check.learn_id);
  const kind: Kind = check.status === "critical" ? "crit" : check.status === "warning" ? "warn" : check.status === "ok" ? "ok" : "na";
  return (
    <Modal title={check.title} onClose={onClose} footer={<>{onCrash && <Btn variant="primary" onClick={onCrash}>Vedi cosa è successo</Btn>}{e && <Btn onClick={() => { window.location.hash = `#/learn/${e.id}`; onClose(); }}>Approfondisci in Learn Mode</Btn>}</>}>
      <div className="row"><StatusBadge status={check.status} cls={check.class} /><Badge kind={kind === "na" ? "na" : "accent"}>{CLASS_LABEL[check.class]}</Badge>{check.penalty > 0 && <Badge kind="warn">−{num(check.penalty, 1)} punti</Badge>}</div>
      <p>{check.summary}</p>
      {check.evidence.length > 0 && <div><strong>Prove misurate</strong><ul className="mini-list">{check.evidence.map((x, i) => <li key={i}>{x}</li>)}</ul></div>}
      {check.fix_hint && <Notice kind="info" title="Cosa fare">{check.fix_hint}</Notice>}
      {check.class === "unavailable" && <p className="dim sm">Questa voce non è un problema: indica solo che l'app non ha potuto misurare il dato, e non toglie punti.</p>}
      {e && <div><strong>Cosa significa <Hint id={e.id} /></strong><p className="dim">{e.what}</p></div>}
    </Modal>
  );
}
