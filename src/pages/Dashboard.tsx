import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Badge, Bar, Btn, Card, Empty, ErrorBox, Hint, Loading, Modal, Notice, PageHeader, Stat, StatusBadge, Tile, CLASS_LABEL, type Kind } from "../components/ui";
import { Poster, PosterAction, ShelfHead } from "../components/Shelf";
import { StatusHero, type ScanStep } from "../components/StatusHero";
import { BrandSignature } from "../components/Logo";
import { HomeIntro } from "../components/HomeIntro";
import { greeting, scoreWords } from "../lib/greeting";
import { FixAllModal } from "../components/FixAll";
import { bulkEligible } from "../lib/bulk";
import { NAV } from "../nav";
import { ApplyButton } from "../components/ActionCard";
import { SolutionList } from "../components/Solutions";
import { CrashModal } from "../components/CrashModal";
import { TuningModal } from "../components/TuningCard";
import { ScoreRing, Sparkline } from "../components/charts";
import { learnEntry } from "../learn/content";
import { ago, bytes, DASH, freePct, mb, num, pct, temp } from "../lib/format";
import { DEFAULT_DASH, errText, lsGet, lsSet, useAction, useApp, useCall, useLive } from "../lib/store";
import { causeKind, CAUSE_STATUS_LABEL, VERDICT_COLOR } from "../lib/verdict";
import { call } from "../lib/api";
import type { Check, CleanGame, CleanScan, HealthResponse, InventoryResponse, MaintItem, ProcInfo, ScanOutput, TrendMetric, Trends, TuneItem, Verdict } from "../lib/types";

/** Riquadri compatti della Home: cosa c'è dentro, cura nel tempo e interventi. La Diagnosi si apre dalla striscia «Perché il PC laggia?». */
const PC_TILES = ["hardware", "storage", "optimizer", "updates", "trends", "integrity", "tidy", "maintenance"];

const SECTIONS: { id: string; title: string; text: string; local: boolean }[] = [
  { id: "live", title: "Prestazioni in tempo reale", text: "CPU, RAM, scheda video e temperatura con mini-grafico.", local: true },
  { id: "improve", title: "Consigli e pulizia in «Cosa non va»", text: "Miglioramenti sicuri, spazio recuperabile e impostazioni da controllare, insieme ai problemi.", local: true },
  { id: "disks", title: "Spazio sui dischi", text: "Quanto spazio libero hanno i dischi.", local: false },
  { id: "procs", title: "Processi più attivi", text: "I programmi che usano più CPU e RAM adesso.", local: true },
  { id: "unavail", title: "Misure non disponibili", text: "Cosa l'app non ha potuto misurare (non sono problemi).", local: false },
];

const FIRST_CHECK_KEY = "cobalto.home.checked";

export default function Dashboard() {
  const { deviceId, isLocal, info, device, toast, refreshDevices, dashSections, setDashSections } = useApp();
  const show = (id: string) => dashSections.includes(id);
  const { live, buf } = useLive();
  const settingsQ = useCall<Record<string, string>>("settings_get", {});
  // Il primo controllo lo chiede la persona: finché non preme «Controlla il PC» la Home non calcola né mostra voto, diagnosi e consigli.
  // Vale come già fatto anche un'analisi salvata in passato (chi aggiorna l'app non lo rivede).
  const [checkedNow, setCheckedNow] = useState(() => lsGet(FIRST_CHECK_KEY) === "1");
  const checked = !isLocal || checkedNow || !!device?.last_check_ms;
  const firstRun = isLocal && !checked;
  const health = useCall<HealthResponse>(checked ? "health_get" : null, { device_id: deviceId }, { every: isLocal ? 15000 : undefined });
  const inv = useCall<InventoryResponse>("inventory_get", { device_id: deviceId }, { every: isLocal ? 10000 : undefined });
  const verdictQ = useCall<Verdict>(isLocal && checked ? "verdict_get" : null, {}, { every: 30000 });
  const maintQ = useCall<MaintItem[]>(isLocal ? "maintenance_get" : null, {});
  const trendsQ = useCall<Trends>(isLocal ? "history_get" : null, {}, { every: 120000 });
  const [introGone, setIntroGone] = useState(false);
  const procs = useCall<ProcInfo[]>(isLocal && show("procs") ? "top_processes" : null, {}, { every: 4000 });
  const scan = useCall<ScanOutput>(isLocal && checked && show("improve") ? "optimizer_scan" : null, {});
  const clean = useCall<CleanScan>(isLocal && checked && show("improve") && info?.is_windows ? "clean_scan" : null, { cached: true });
  const tune = useCall<TuneItem[]>(isLocal && checked && show("improve") && info?.is_windows ? "tuning_scan" : null, {});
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
  const [fixAll, setFixAll] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [scanDone, setScanDone] = useState(false);
  const [steps, setSteps] = useState<ScanStep[]>([]);
  const [delta, setDelta] = useState<number | null>(null);
  const deltaTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => () => { if (deltaTimer.current) clearTimeout(deltaTimer.current); }, []);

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
    for (const a of quick) todos.push({ key: `q:${a.id}:${a.target ?? ""}`, tone: "info", title: a.title, text: a.problem, action: <ApplyButton a={a} label="Sistema" onDone={() => void afterFix()} /> });
  }
  for (const c of possible) todos.push({ key: c.id, tone: "warn", title: c.title, text: c.summary, action: <Btn small onClick={() => setOpen(c)}>Dettagli</Btn> });
  for (const c of infos) todos.push({ key: c.id, tone: "info", title: c.title, text: c.summary, action: <Btn small onClick={() => setOpen(c)}>Dettagli</Btn> });
  // Promemoria di manutenzione: solo per le voci che hai segnato tu e che sono scadute.
  for (const m of (maintQ.data ?? []).filter((x) => x.state === "due")) todos.unshift({ key: `maint:${m.id}`, tone: "info", title: `${m.title}: da rifare`, text: `Passati ${Math.round(m.months_ago ?? 0)} mesi dall'ultima volta.`, action: <a className="btn ghost sm" href="#/maintenance">Apri</a> });
  const todoShown = allAtt ? todos : todos.slice(0, 5);
  const bulk = isLocal && info?.is_windows ? bulkEligible(quick, !!info.is_admin) : [];
  const verdict = !report ? "" : report.total == null ? "Servono più misure per dare un voto." : problems.length === 0 && possible.length === 0 ? "Nessun problema misurato." : `${problems.length > 0 ? `${problems.length} ${problems.length === 1 ? "problema misurato" : "problemi misurati"}` : "Nessun problema misurato"}${possible.length > 0 ? `, ${possible.length} ${possible.length === 1 ? "cosa da tenere d'occhio" : "cose da tenere d'occhio"}` : ""}.`;

  const gamesQ = useCall<CleanGame[]>(isLocal ? "clean_games_list" : null, {});
  const gameList = gamesQ.data ?? [];
  const heroTitle = firstRun ? "Pronto per il primo controllo" : !report ? "Un momento…" : report.total == null ? "Servono più misure" : problems.length === 0 && possible.length === 0 ? "Il tuo PC sta bene" : "Ci sono cose da guardare";
  const scrollTodo = () => document.getElementById("shelf-todo")?.scrollIntoView({ behavior: "smooth", block: "start" });
  const goods = checks.filter((c) => c.status === "ok");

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

  // Dopo un intervento: si rilegge la salute e si rifanno i controlli che lo riguardano. Se il voto è salito, lo si dice.
  const showDelta = (before: number | null, after: number | null) => {
    if (before != null && after != null && after > before) {
      setDelta(after - before);
      if (deltaTimer.current) clearTimeout(deltaTimer.current);
      deltaTimer.current = setTimeout(() => setDelta(null), 8000);
    }
  };
  const afterFix = async () => {
    const before = report?.total ?? null;
    try {
      const [h] = await Promise.all([call<HealthResponse>("health_get", { save: false }), scan.reload(), clean.reload()]);
      health.setData(h);
      showDelta(before, h.report?.total ?? null);
    } catch {
      void health.reload();
    }
  };

  // Il controllo: ogni passo è una chiamata vera, e passa a «fatto» solo quando la chiamata è finita.
  const runScan = async () => {
    if (scanning || !isLocal) return;
    if (!checked) {
      setCheckedNow(true);
      lsSet(FIRST_CHECK_KEY, "1");
    }
    const win = !!info?.is_windows;
    const before = report?.total ?? null;
    let after: number | null = before;
    const plan: { id: string; label: string; fn: () => Promise<unknown> }[] = [
      { id: "inv", label: "Leggo hardware, dischi e programmi", fn: async () => { await call("inventory_refresh", {}); await inv.reload(); } },
      { id: "health", label: "Calcolo la salute del PC", fn: async () => { const h = await call<HealthResponse>("health_get", { save: false }); health.setData(h); after = h.report?.total ?? null; } },
      { id: "verdict", label: "Cerco cosa rallenta il PC", fn: async () => verdictQ.setData(await call<Verdict>("verdict_get", {})) },
    ];
    if (show("improve")) {
      plan.push({ id: "opt", label: "Cerco impostazioni da sistemare", fn: async () => scan.setData(await call<ScanOutput>("optimizer_scan", {})) });
      if (win) {
        plan.push({ id: "clean", label: "Misuro lo spazio che puoi liberare", fn: async () => clean.setData(await call<CleanScan>("clean_scan", {})) });
        plan.push({ id: "tune", label: "Controllo RAM e monitor", fn: async () => tune.setData(await call<TuneItem[]>("tuning_scan", {})) });
      }
    }
    plan.push({ id: "maint", label: "Controllo i promemoria di manutenzione", fn: () => maintQ.reload() });
    setScanDone(false);
    setSteps(plan.map((p) => ({ id: p.id, label: p.label, state: "wait" })));
    setScanning(true);
    for (let i = 0; i < plan.length; i++) {
      setSteps((st) => st.map((x, j) => (j === i ? { ...x, state: "run" } : x)));
      try {
        await plan[i].fn();
        setSteps((st) => st.map((x, j) => (j === i ? { ...x, state: "ok" } : x)));
      } catch (e) {
        setSteps((st) => st.map((x, j) => (j === i ? { ...x, state: "fail", note: errText(e).slice(0, 90) } : x)));
      }
    }
    setScanning(false);
    setScanDone(true);
    showDelta(before, after);
  };
  const stepsFailed = steps.filter((x) => x.state === "fail").length;
  const stepNow = steps.findIndex((x) => x.state === "run");

  if (health.error && !report && !health.loading) {
    return (
      <div className="page">
        <PageHeader title="Home" />
        <ErrorBox error={health.error} onRetry={health.reload} />
      </div>
    );
  }

  // Consigli che non sono problemi misurati (pulizia, impostazioni, manutenzione…): non cambiano il voto, ma vanno detti.
  const tips = todos.length - problems.length - possible.length + solutions.length;
  const heroSub = scanning
    ? `Passo ${Math.max(stepNow, 0) + 1} di ${steps.length}: ${steps[Math.max(stepNow, 0)]?.label ?? ""}.`
    : firstRun
    ? "Premi «Controlla il PC»: Cobalto legge hardware, dischi e impostazioni e ti dice cosa va e cosa no. Non cambia nulla sul PC."
    : (verdict || (health.loading ? "Sto leggendo il tuo PC…" : undefined)) && (
        <>
          {verdict || "Sto leggendo il tuo PC…"}
          {report && problems.length === 0 && possible.length === 0 && tips > 0 && ` ${tips === 1 ? "C'è 1 consiglio" : `Ci sono ${tips} consigli`} in «Cosa non va».`}
          {scanDone && stepsFailed > 0 && ` ${stepsFailed} ${stepsFailed === 1 ? "passo del controllo non è riuscito" : "passi del controllo non sono riusciti"}: qualche dato può mancare.`}
        </>
      );

  const liveCards = isLocal && show("live") && (
    <div className="grid g2 home-live">
      <Card><Stat label="CPU" hint="cpu_usage" value={pct(live?.cpu_pct, 0)} sub={`core più carico ${pct(live?.cpu_max_core_pct, 0)}`}><Sparkline values={hist((s) => s.cpu_pct)} max={100} /></Stat></Card>
      <Card><Stat label="RAM" hint="ram_usage" value={live ? pct((live.mem_used_mb / live.mem_total_mb) * 100, 0) : DASH} sub={live ? `${mb(live.mem_used_mb)} / ${mb(live.mem_total_mb)}` : undefined}><Sparkline values={hist((s) => (s.mem_used_mb / s.mem_total_mb) * 100)} max={100} /></Stat></Card>
      <Card><Stat label="Scheda video" hint="gpu_usage" value={gpu?.util_pct != null ? pct(gpu.util_pct, 0) : DASH} sub={gpu ? `${gpu.name}${gpu.temp_c != null ? ` · ${temp(gpu.temp_c)}` : ""}` : "Nessun dato dalla GPU"}><Sparkline values={hist((s) => s.gpus[0]?.util_pct ?? null)} max={100} color="var(--accent-2)" /></Stat></Card>
      <Card><Stat label="Temperatura CPU" hint="cpu_temp" value={live?.cpu_temp_c.value != null ? temp(live.cpu_temp_c.value) : <span className="na-big">Non disponibile</span>} sub={live?.cpu_temp_c.value == null ? "Sensore non rilevato: non è un guasto" : live.cpu_temp_c.confidence === "low" ? "Stima a bassa affidabilità" : `Fonte: ${live.cpu_temp_c.source ?? "?"}`}><Sparkline values={hist((s) => s.cpu_temp_c.value)} max={100} color="var(--warn)" /></Stat></Card>
    </div>
  );
  const disksCard = show("disks") && (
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
  );
  const procsCard = isLocal && show("procs") && (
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
  );
  const hasSide = !!(liveCards || disksCard || procsCard);

  return (
    <div className="page home">
      {!isLocal && <Notice kind="info" title="PC importato (sola lettura)">Stai vedendo l'ultima analisi salvata nel pacchetto, non dati in tempo reale.</Notice>}

      <StatusHero
        score={report?.total ?? null}
        title={scanning ? "Cobalto sta controllando il PC…" : heroTitle}
        idle={firstRun && !scanning}
        sub={heroSub || undefined}
        scanning={scanning}
        done={scanDone}
        steps={steps}
        delta={delta}
        onRing={report ? () => setShowCats(true) : undefined}
        greet={isLocal ? greeting(new Date().getHours()) : undefined}
        explain={report ? scoreWords(report.total) : undefined}
        actions={isLocal && (
          <>
            <button className="pill-btn solid" onClick={runScan}>{scanDone ? "Controlla di nuovo" : "Controlla il PC"}</button>
            {todos.length + solutions.length > 0 && <button className="pill-btn" onClick={scrollTodo}>Cosa non va</button>}
          </>
        )}
      />

      {isLocal && settingsQ.data && settingsQ.data.home_intro_dismissed !== "1" && !introGone && (
        <HomeIntro onClose={() => { setIntroGone(true); void call("settings_set", { key: "home_intro_dismissed", value: "1" }).catch(() => undefined); }} />
      )}

      {isLocal && verdictQ.data && (
        <a className="verdict-strip" href="#/diagnosis" style={{ "--vc": VERDICT_COLOR[verdictQ.data.kind] } as CSSProperties} aria-label="Apri la diagnosi: perché il PC laggia">
          <span className="verdict-main">
            <span className="verdict-eyebrow">Perché il PC laggia?</span>
            <strong>{verdictQ.data.headline}</strong>
            {verdictQ.data.kind === "unknown" && verdictQ.data.detail && <span className="dim sm">{verdictQ.data.detail}</span>}
          </span>
          {verdictQ.data.kind !== "unknown" && (
            <span className="verdict-causes">
              {verdictQ.data.causes.map((c) => (
                <span key={c.id} className="verdict-cause">
                  <span className="dim sm">{c.label}</span>
                  <Badge kind={causeKind(c)}>{CAUSE_STATUS_LABEL[c.id][c.status]}</Badge>
                </span>
              ))}
            </span>
          )}
        </a>
      )}

      <div className={`home-cols ${hasSide ? "" : "single"}`}>
        <div className="home-col">
          <section id="shelf-todo" aria-label="Cosa non va">
            <ShelfHead title="Cosa non va" sub="I problemi misurati e i consigli, dal più importante. Ogni intervento ti mostra cosa cambia e aspetta il tuo sì." actions={<>
              {bulk.length >= 2 && <Btn variant="primary" small onClick={() => setFixAll(true)}>Sistema {bulk.length} cose</Btn>}
              {isLocal && <a className="chip" href="#/optimizer">Tutti gli interventi</a>}
            </>} />
            <Card>
              {firstRun ? (
                <Empty title="Ancora nessun controllo">Problemi e consigli compaiono qui dopo il primo «Controlla il PC».</Empty>
              ) : !report ? <Loading /> : todos.length === 0 && solutions.length === 0 ? (
                <Empty title="Non c'è niente che non vada">{report.coverage_pct < 100 ? `Alcune misure non erano disponibili (${100 - report.coverage_pct}%): non contano come problemi.` : "Nessun problema e nessun consiglio da segnalare."}</Empty>
              ) : (
                <div className="todo-list">
                  {solutions.length > 0 && <SolutionList items={solutions} limit={3} />}
                  {todoShown.map((t, i) => (
                    <div key={t.key} className={`todo ${t.tone}`} style={{ "--i": i } as CSSProperties}>
                      <span className="dot" aria-hidden />
                      <div className="todo-text"><strong>{t.title}</strong><span className="dim sm">{t.text}</span></div>
                      <div className="todo-act">{t.action}</div>
                    </div>
                  ))}
                  {todos.length > 5 && <button className="chip" style={{ justifySelf: "start" }} onClick={() => setAllAtt(!allAtt)}>{allAtt ? "Mostra meno" : `Mostra altri ${todos.length - 5}`}</button>}
                </div>
              )}
            </Card>
          </section>

          {goods.length > 0 && (
            <section aria-label="Cosa va bene">
              <ShelfHead title="Cosa va bene" sub="Controlli misurati e a posto: toccane uno per vedere le prove." />
              <div className="good-chips">
                {goods.slice(0, 9).map((c) => (
                  <button key={c.id} className="good-chip" onClick={() => setOpen(c)} title={c.summary}>
                    <svg viewBox="0 0 24 24" aria-hidden width="13" height="13" fill="none" stroke="currentColor" strokeWidth="3.2" strokeLinecap="round" strokeLinejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5" /></svg>
                    {c.title}
                  </button>
                ))}
                {goods.length > 9 && <button className="good-chip more" onClick={() => setShowCats(true)}>+{goods.length - 9} altre</button>}
              </div>
            </section>
          )}
        </div>

        {hasSide && (
          <div className="home-col">
            {liveCards}
            {disksCard}
            {procsCard}
          </div>
        )}
      </div>

      <section aria-label="Il mio PC">
        <ShelfHead title="Il mio PC" sub="Cosa c'è dentro, come sta nel tempo e cosa si può sistemare." actions={<a className="chip" href="#/pc">Tutto</a>} />
        <div className="tile-grid tile-grid-4 compact">
          {NAV.filter((n) => PC_TILES.includes(n.id) && (isLocal || !n.localOnly)).sort((x, y) => PC_TILES.indexOf(x.id) - PC_TILES.indexOf(y.id)).map((n) => {
            const watch = n.id === "trends" ? (trendsQ.data?.metrics ?? []).filter((m: TrendMetric) => m.state === "watch").length : 0;
            const due = n.id === "maintenance" ? (maintQ.data ?? []).filter((m) => m.state === "due").length : 0;
            const badge = watch > 0 ? <Badge kind="warn">{watch} da guardare</Badge> : due > 0 ? <Badge kind="warn">{due} da rifare</Badge> : undefined;
            return <Tile key={n.id} compact href={`#/${n.id}`} icon={n.icon} tone={n.tone} title={n.label} text={n.blurb} badge={badge} />;
          })}
        </div>
      </section>

      {isLocal && gamesQ.data && (
        <section aria-label="I tuoi giochi">
          <ShelfHead title="I tuoi giochi" sub="Ottimizza un gioco per questo PC, o torna a com'era prima." />
          <div className="posters">
            {gameList.slice(0, 4).map((g) => <Poster key={g.id} g={g} />)}
            {gameList.length === 0 ? <PosterAction href="#/games" label="Aggiungi un gioco" icon="plus" /> : <PosterAction href="#/games" label={gameList.length > 4 ? `Tutti i giochi (${gameList.length})` : "Tutti i giochi"} icon="arrow" />}
          </div>
        </section>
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

      <BrandSignature />

      {fixAll && <FixAllModal actions={bulk} onClose={() => setFixAll(false)} onDone={() => void afterFix()} />}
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
    <Modal title={check.title} onClose={onClose} footer={<>{onCrash && <Btn variant="primary" onClick={onCrash}>Come risolvere</Btn>}{e && <Btn onClick={() => { window.location.hash = `#/learn/${e.id}`; onClose(); }}>Approfondisci in «Spiegazioni»</Btn>}</>}>
      <div className="row"><StatusBadge status={check.status} cls={check.class} /><Badge kind={kind === "na" ? "na" : "accent"}>{CLASS_LABEL[check.class]}</Badge>{check.penalty > 0 && <Badge kind="warn">−{num(check.penalty, 1)} punti</Badge>}</div>
      <p>{check.summary}</p>
      {check.evidence.length > 0 && <div><strong>Prove misurate</strong><ul className="mini-list">{check.evidence.map((x, i) => <li key={i}>{x}</li>)}</ul></div>}
      {check.fix_hint && <Notice kind="info" title="Cosa fare">{check.fix_hint}</Notice>}
      {check.class === "unavailable" && <p className="dim sm">Questa voce non è un problema: indica solo che l'app non ha potuto misurare il dato, e non toglie punti.</p>}
      {e && <div><strong>Cosa significa <Hint id={e.id} /></strong><p className="dim">{e.what}</p></div>}
    </Modal>
  );
}
