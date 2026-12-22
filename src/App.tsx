import { Suspense, lazy, useEffect, useState, type ComponentType, type LazyExoticComponent } from "react";
import { NAV, type TabId } from "./nav";
import { Btn, Loading, LocalOnly, Notice, PageHeader, Toasts } from "./components/ui";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { HelpIcon, HelpPanel, Tutorial } from "./components/Help";
import { Palette } from "./components/Palette";
import { Sidebar } from "./components/Sidebar";
import { CobaltoMark, Wordmark } from "./components/Logo";
import { useApp, useRoute } from "./lib/store";
import { useTvNav } from "./lib/tvnav";
import { onNavigate } from "./lib/api";
import { ago, dateTime } from "./lib/format";

const pages: Record<string, LazyExoticComponent<ComponentType<{ param: string }>>> = {
  dashboard: lazy(() => import("./pages/Dashboard")),
  diagnosis: lazy(() => import("./pages/Diagnosis")),
  hardware: lazy(() => import("./pages/Hardware")),
  monitor: lazy(() => import("./pages/Monitor")),
  optimizer: lazy(() => import("./pages/Optimizer")),
  games: lazy(() => import("./pages/Games")),
  nvidia: lazy(() => import("./pages/Nvidia")),
  gaming: lazy(() => import("./pages/Gaming")),
  lol: lazy(() => import("./pages/Lol")),
  drivers: lazy(() => import("./pages/Drivers")),
  updates: lazy(() => import("./pages/Updates")),
  maintenance: lazy(() => import("./pages/Maintenance")),
  trends: lazy(() => import("./pages/Trends")),
  integrity: lazy(() => import("./pages/Integrity")),
  tidy: lazy(() => import("./pages/Tidy")),
  storage: lazy(() => import("./pages/Storage")),
  report: lazy(() => import("./pages/Report")),
  learn: lazy(() => import("./pages/Learn")),
  settings: lazy(() => import("./pages/Settings")),
  pc: lazy(() => import("./pages/Hub").then((m) => ({ default: m.PcHub }))),
  tools: lazy(() => import("./pages/Hub").then((m) => ({ default: m.ToolsHub }))),
};

// Dove torna la freccia «‹» in alto nelle sezioni che stanno dentro una pagina a riquadri.
const PARENT: Record<TabId, string> = { dashboard: "Home", games: "Giochi", pc: "Il mio PC", tools: "Strumenti", settings: "Impostazioni" };

export function App() {
  const { info, infoError, devices, deviceId, setDeviceId, device, isLocal, refreshInfo, tutorialOpen } = useApp();
  const { page, param } = useRoute();
  const [helpOpen, setHelpOpen] = useState(false);
  const [palOpen, setPalOpen] = useState(false);
  useTvNav({ page, param, onHelp: () => setHelpOpen(true) });
  // Ricerca rapida: Ctrl+K (⌘K sul Mac) ovunque; «/» quando non si sta scrivendo in un campo.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      const typing = !!el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName));
      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalOpen((o) => !o);
      } else if (e.key === "/" && !typing && !e.ctrlKey && !e.metaKey && !document.querySelector('[role="dialog"]')) {
        e.preventDefault();
        setPalOpen(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  // L'icona vicino all'orologio e gli avvisi chiedono di aprire una pagina.
  useEffect(() => onNavigate((h) => { window.location.hash = h; }), []);
  // Cambiando pagina il pannello di aiuto si chiude: il testo è quello della pagina in cui è stato aperto.
  useEffect(() => setHelpOpen(false), [page, param]);
  // «Altro» non esiste più: i vecchi collegamenti #/more aprono Strumenti.
  const hub = page === "pc" || page === "tools" ? page : page === "more" ? "tools" : null;
  const nav = hub ? null : NAV.find((n) => n.id === page) ?? NAV[0];
  const pageId = hub ?? nav!.id;
  const Page = pages[pageId];
  const backTab: TabId | undefined = nav && nav.id !== nav.tab ? nav.tab : undefined;
  const parent = backTab ? PARENT[backTab] : undefined;

  if (!info) {
    return (
      <div className="boot">
        <div>
          <CobaltoMark className="boot-mark" mode="assemble" />
          <h2>
            <Wordmark />
          </h2>
          {infoError ? (
            <>
              <Notice kind="crit" title="Impossibile avviare il nucleo">
                {infoError}
              </Notice>
              <p>
                <Btn onClick={refreshInfo}>Riprova</Btn>
              </p>
            </>
          ) : (
            <Loading label="Avvio in corso…" />
          )}
        </div>
      </div>
    );
  }
  const scanning = Object.entries(info.scan_state).filter(([, v]) => v === "running").map(([k]) => k);

  const status = scanning.length > 0
    ? "Raccolta dati in corso…"
    : device && (device.is_local ? device.last_check_ms : device.imported_ms)
      ? `${device.is_local ? "Analisi" : "Importato"} ${ago(device.is_local ? device.last_check_ms : device.imported_ms)}${device.last_health != null ? `, salute ${device.last_health}` : ""}`
      : undefined;

  return (
    <div className="app">
      <Sidebar page={page} busy={scanning.length > 0} isLocal={isLocal} status={status} onSearch={() => setPalOpen(true)} />
      <main className="main">
        <div className="toolbar">
          {parent ? <a className="crumb" href={`#/${backTab}`}><span aria-hidden>‹</span> {parent}</a> : <span />}
          <div className="toolbar-right">
            {devices.length > 1 ? (
              <select className="devsel" aria-label="PC selezionato" value={deviceId} onChange={(e) => setDeviceId(e.target.value)}>
                {devices.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.name}
                    {d.is_local ? " (questo PC)" : " (importato)"}
                  </option>
                ))}
              </select>
            ) : device && <span className="devname" title="PC che stai guardando">{device.name}</span>}
            <button className="round-btn" onClick={() => setHelpOpen(true)} aria-label="Come funziona questa pagina" title="Come funziona questa pagina (tasto ?)">
              <HelpIcon />
            </button>
          </div>
        </div>
        {!info.is_windows && (
          <div className="page page-note">
            <Notice kind="warn" title="Questo non è un computer Windows">
              Le misure di Windows (hardware dettagliato, driver, sicurezza, ottimizzazioni) non sono disponibili qui e l'app lo dichiara invece di mostrare valori inventati. Sono reali solo CPU, RAM, processi e volumi letti dal sistema in uso.
            </Notice>
          </div>
        )}
        <Suspense fallback={<Loading />}>
          {nav?.localOnly && !isLocal ? (
            <div className="page">
              <PageHeader title={nav.label} subtitle={device ? `PC: ${device.name} · importato ${dateTime(device.imported_ms)}` : undefined} />
              <LocalOnly />
            </div>
          ) : (
            <ErrorBoundary key={`${pageId}:${deviceId}`}>
              <Page param={param} />
            </ErrorBoundary>
          )}
        </Suspense>
        <footer className="app-foot">
          <span>Dati solo su questo PC: nulla viene inviato</span>
          <span>{info.is_windows ? (info.is_admin ? "Amministratore" : "Modalità standard") : "Ambiente non Windows"} · v{info.version}</span>
        </footer>
      </main>
      <Toasts />
      {helpOpen && <HelpPanel page={page} param={param} onClose={() => setHelpOpen(false)} />}
      {tutorialOpen && <Tutorial />}
      {palOpen && <Palette onClose={() => setPalOpen(false)} onHelp={() => setHelpOpen(true)} />}
    </div>
  );
}
