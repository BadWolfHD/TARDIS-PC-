import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Badge, Bar, Btn, Card, Empty, ErrorBox, Hint, Loading, Modal, Notice, PageHeader, StatusBadge, CLASS_LABEL, type Kind } from "../components/ui";
import { ShelfHead } from "../components/Shelf";
import { FIRST_CHECK_KEY, runPlan, SCANNED_EVENT, scanPlanSteps, type ScanStep, type StepId } from "../lib/scanPlan";
import { Assistant } from "../components/Assistant";
import { greeting } from "../lib/greeting";
import { assistantState, nextThing, ringsFrom, type NextIcon } from "../lib/assistant";
import { doneTimeline, monthStats } from "../lib/savings";
import { DoneTimeline } from "../components/DoneTimeline";
import { HomeTiles } from "../components/HomeTiles";
import { FixAllModal } from "../components/FixAll";
import { bulkEligible } from "../lib/bulk";
import { ApplyButton } from "../components/ActionCard";
import { SolutionList } from "../components/Solutions";
import { CrashModal } from "../components/CrashModal";
import { TuningModal } from "../components/TuningCard";
import { ScoreRing, Sparkline } from "../components/charts";
import { learnEntry } from "../learn/content";
import { ago, bytes, DASH, freePct, mb, num, pct, temp } from "../lib/format";
import { DEFAULT_DASH, lsGet, lsSet, useAction, useApp, useCall, useLive, useRoute } from "../lib/store";
import { causeKind, CAUSE_STATUS_LABEL, VERDICT_COLOR } from "../lib/verdict";
import { call } from "../lib/api";
import type { Check, CleanScan, HealthResponse, InventoryResponse, MaintItem, OptHistoryRow, ProcInfo, ScanOutput, TuneItem, Verdict } from "../lib/types";

/** Icone della scheda «Prossima cosa». */
const NEXT_ICON: Record<NextIcon, ReactNode> = {
  maint: <svg viewBox="0 0 24 24"><path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L4 17l3 3 5.3-5.3a4 4 0 0 0 5.4-5.4l-2.5 2.5-2.4-.6-.6-2.4z" /></svg>,
  disk: <svg viewBox="0 0 24 24"><path d="M4 7c0-1.7 3.6-3 8-3s8 1.3 8 3v10c0 1.7-3.6 3-8 3s-8-1.3-8-3zM4 7c0 1.7 3.6 3 8 3s8-1.3 8-3" /></svg>,
  update: <svg viewBox="0 0 24 24"><path d="M12 4v11m-4.5-4.5L12 15l4.5-4.5M5 20h14" /></svg>,
  reboot: <svg viewBox="0 0 24 24"><path d="M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5" /></svg>,
};

const SECTIONS: { id: string; title: string; text: string; local: boolean }[] = [
  { id: "live", title: "Prestazioni in tempo reale", text: "CPU, RAM, scheda video e temperatura con mini-grafico.", local: true },
  { id: "improve", title: "Consigli e pulizia in «Cosa non va»", text: "Miglioramenti sicuri, spazio recuperabile e impostazioni da controllare, insieme ai problemi.", local: true },
  { id: "disks", title: "Spazio sui dischi", text: "Quanto spazio libero hanno i dischi.", local: false },
  { id: "procs", title: "Processi più attivi", text: "I programmi che usano più CPU e RAM adesso.", local: true },
  { id: "unavail", title: "Misure non disponibili", text: "Cosa l'app non ha potuto misurare (non sono problemi).", local: false },
];

export default function Dashboard() {
  const { deviceId, isLocal, info, device, toast, refreshDevices, dashSections, setDashSections } = useApp();
  const route = useRoute();
  const show = (id: string) => dashSections.includes(id);
  const { live, buf } = useLive();
  // Il primo controllo lo chiede la persona: finché non preme «Controlla il PC» la Home non calcola né mostra voto, diagnosi e consigli.
  // Vale come già fatto anche un'analisi salvata in passato (chi aggiorna l'app non lo rivede).
  const [checkedNow, setCheckedNow] = useState(() => lsGet(FIRST_CHECK_KEY) === "1");
  const checked = !isLocal || checkedNow || !!device?.last_check_ms;
  const health = useCall<HealthResponse>(checked ? "health_get" : null, { device_id: deviceId }, { every: isLocal ? 15000 : undefined });
  const inv = useCall<InventoryResponse>("inventory_get", { device_id: deviceId }, { every: isLocal ? 10000 : undefined });
  const histQ = useCall<OptHistoryRow[]>(isLocal && checked ? "optimizer_history" : null, { limit: 200 });
  const verdictQ = useCall<Verdict>(isLocal && checked ? "verdict_get" : null, {}, { every: 30000 });
  const maintQ = useCall<MaintItem[]>(isLocal ? "maintenance_get" : null, {});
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
  const [details, setDetails] = useState(false);
  const [doneOpen, setDoneOpen] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [scanDone, setScanDone] = useState(false);
  const [steps, setSteps] = useState<ScanStep[]>([]);
  const [delta, setDelta] = useState<number | null>(null);
  const deltaTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => () => { if (deltaTimer.current) clearTimeout(deltaTimer.current); }, []);
  // Il tutorial fa il primo controllo per conto suo: quando finisce, la Home rilegge i dati.
  useEffect(() => {
    const on = () => {
      setCheckedNow(true);
      void inv.reload();
      void maintQ.reload();
    };
    window.addEventListener(SCANNED_EVENT, on);
    return () => window.removeEventListener(SCANNED_EVENT, on);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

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
    const before = report?.total ?? null;
    let after: number | null = before;
    const fns: Record<StepId, () => Promise<unknown>> = {
      inv: async () => { await call("inventory_refresh", {}); await inv.reload(); },
      health: async () => { const h = await call<HealthResponse>("health_get", { save: false }); health.setData(h); after = h.report?.total ?? null; },
      verdict: async () => verdictQ.setData(await call<Verdict>("verdict_get", {})),
      opt: async () => scan.setData(await call<ScanOutput>("optimizer_scan", {})),
      clean: async () => clean.setData(await call<CleanScan>("clean_scan", {})),
      tune: async () => tune.setData(await call<TuneItem[]>("tuning_scan", {})),
      maint: () => maintQ.reload(),
    };
    const plan = scanPlanSteps({ win: !!info?.is_windows, improve: show("improve") }).map((p) => ({ ...p, fn: fns[p.id] }));
    setScanDone(false);
    setScanning(true);
    await runPlan(plan, setSteps);
    setScanning(false);
    setScanDone(true);
    showDelta(before, after);
  };
  // «Controlla il PC» dall'icona vicino all'orologio arriva come «#/dashboard?scan=1»: parte una volta sola, poi la richiesta sparisce dall'indirizzo.
  const scanAsked = route.query.get("scan") === "1";
  const scanAskedRef = useRef(false);
  useEffect(() => {
    if (!scanAsked) {
      scanAskedRef.current = false;
      return;
    }
    if (scanAskedRef.current) return;
    scanAskedRef.current = true;
    window.location.replace("#/dashboard");
    void runScan();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scanAsked]);
  const stepsFailed = steps.filter((x) => x.state === "fail").length;

  if (health.error && !report && !health.loading) {
    return (
      <div className="page">
        <PageHeader title="Home" />
        <ErrorBox error={health.error} onRetry={health.reload} />
      </div>
    );
  }

  const nowStrip = isLocal && show("live") && (
    <a className="now-strip" href="#/monitor" aria-label="Adesso: apri il Monitoraggio">
      <span className="now-k">Adesso</span>
      <span><b>{pct(live?.cpu_pct, 0)}</b> CPU</span>
      <span><b>{live ? pct((live.mem_used_mb / live.mem_total_mb) * 100, 0) : DASH}</b> RAM</span>
      <span><b>{gpu?.util_pct != null ? pct(gpu.util_pct, 0) : DASH}</b> Scheda video</span>
      <span><b>{live?.cpu_temp_c.value != null ? temp(live.cpu_temp_c.value) : DASH}</b> Temperatura CPU</span>
      <Sparkline values={hist((x) => x.cpu_pct)} max={100} />
    </a>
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
  const todoTitles = [...solutions.map((x) => x.title), ...todos.map((t) => t.title)];
  const st = assistantState({ local: isLocal, checked, scanning, report, todoTitles, bulkCount: bulk.length });
  const rings = ringsFrom(report);
  const next = isLocal && checked ? nextThing({ maint: maintQ.data ?? [], report, now: Date.now() }) : null;
  const month = monthStats(histQ.data ?? []);
  const done = histQ.data ? doneTimeline(histQ.data) : [];
  const lastDone = done[0]?.items[0];
  const note = scanning || !report || report.total == null
    ? undefined
    : [`Voto complessivo ${report.total} su 100${delta ? ` (+${delta})` : ""}`, scanDone && stepsFailed > 0 ? `${stepsFailed} ${stepsFailed === 1 ? "passo non è riuscito" : "passi non sono riusciti"}: qualche dato può mancare` : ""].filter(Boolean).join(" · ");
  const onPrimary = () => {
    if (st.primary === "fixall") setFixAll(true);
    else if (st.primary === "showFirst") setDetails(true);
    else void runScan();
  };

  return (
    <div className="page home">
      {!isLocal && <Notice kind="info" title="PC importato (sola lettura)">Stai vedendo l'ultima analisi salvata, non dati dal vivo.</Notice>}

      <Assistant
        state={st}
        rings={rings}
        greet={isLocal ? greeting(new Date().getHours()) : undefined}
        steps={steps}
        note={note}
        onPrimary={onPrimary}
        onDetails={report ? () => setDetails(true) : undefined}
      />

      {(next || month.applied > 0 || month.freed > 0 || lastDone) && (
        <div className="home-cards">
          {next && (
            <a className="card ahead" href={next.href}>
              <span className={`ahead-ic i-${next.icon}`} aria-hidden>{NEXT_ICON[next.icon]}</span>
              <span><span className="faint sm">Prossima cosa</span><strong>{next.title}</strong></span>
            </a>
          )}
          {(month.applied > 0 || month.freed > 0 || lastDone) && (
            <button className="card month" onClick={() => setDoneOpen(true)} aria-haspopup="dialog">
              <span className="faint sm">Cosa ho fatto per te{month.applied > 0 || month.freed > 0 ? ` · ${month.since ? `da ${new Date(month.since).toLocaleDateString("it-IT", { day: "numeric", month: "long" })}` : "questo mese"}` : ""}</span>
              {month.applied > 0 || month.freed > 0 ? (
                <span className="month-row">
                  {month.freed > 0 && <span><b>{bytes(month.freed)}</b> liberati</span>}
                  {month.applied > 0 && <span><b>{month.applied}</b> {month.applied === 1 ? "intervento" : "interventi"}</span>}
                </span>
              ) : lastDone && <strong>Ultima volta: {lastDone.title}</strong>}
            </button>
          )}
        </div>
      )}

      <HomeTiles inventory={inventory} isLocal={isLocal} showDisks={show("disks")} />

      {nowStrip}

      {report && (
        <div className="row home-foot">
          <span className="faint sm">Analisi {ago(report.generated_ms)}.</span>
          {isLocal && <button className="chip" onClick={refresh} disabled={busy === "refresh"}>Aggiorna dati</button>}
          {isLocal && <button className="chip" onClick={saveAnalysis} disabled={report.total == null || busy === "save"} title={report.total == null ? "Servono più dati per salvare un'analisi" : "Salva questa analisi nello storico del PC"}>Salva analisi</button>}
          <button className="chip" onClick={() => setShowCustom(true)} title="Scegli cosa mostrare">Personalizza</button>
        </div>
      )}

      {doneOpen && (
        <Modal sheet title="Cosa ho fatto per te" onClose={() => setDoneOpen(false)}>
          <DoneTimeline days={done} />
        </Modal>
      )}

      {details && report && (
        <Modal sheet title="Tutto quello che ho visto" onClose={() => setDetails(false)}>
          {isLocal && verdictQ.data && (
            <a className="verdict-strip" href="#/diagnosis" style={{ "--vc": VERDICT_COLOR[verdictQ.data.kind] } as CSSProperties} aria-label="Apri la diagnosi: perché il PC laggia">
              <span className="verdict-main">
                <span className="verdict-eyebrow">Perché il PC laggia?</span>
                <strong>{verdictQ.data.headline}</strong>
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

          <section aria-label="Cosa non va">
            <ShelfHead title="Cosa non va" actions={<>
              {bulk.length >= 2 && <Btn variant="primary" small onClick={() => setFixAll(true)}>Sistema {bulk.length} cose</Btn>}
              {isLocal && <a className="chip" href="#/optimizer">Tutti gli interventi</a>}
            </>} />
            {todos.length === 0 && solutions.length === 0 ? (
              <Empty title="Niente da sistemare">{report.coverage_pct < 100 ? `Alcune misure non erano disponibili (${100 - report.coverage_pct}%): non contano come problemi.` : "Nessun problema e nessun consiglio."}</Empty>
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
          </section>

          {goods.length > 0 && (
            <section aria-label="Cosa va bene">
              <ShelfHead title="Cosa va bene" />
              <div className="good-chips">
                {goods.map((c) => (
                  <button key={c.id} className="good-chip" onClick={() => setOpen(c)} title={c.summary}>
                    <svg viewBox="0 0 24 24" aria-hidden width="13" height="13" fill="none" stroke="currentColor" strokeWidth="3.2" strokeLinecap="round" strokeLinejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5" /></svg>
                    {c.title}
                  </button>
                ))}
              </div>
            </section>
          )}

          <div className="row">
            <button className="chip" onClick={() => setShowCats(true)}>Voto per categoria</button>
            {show("unavail") && unavailable.length > 0 && <button className="chip" onClick={() => setShowUnavail(true)}>{unavailable.length} {unavailable.length === 1 ? "misura non disponibile" : "misure non disponibili"}</button>}
          </div>

          {(disksCard || procsCard) && <div className="grid g2">{disksCard}{procsCard}</div>}
        </Modal>
      )}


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
