import { Suspense, lazy, type ComponentType, type LazyExoticComponent } from "react";
import { GROUPS, NAV } from "./nav";
import { Btn, Loading, LocalOnly, Notice, PageHeader, Toasts } from "./components/ui";
import { useApp, useRoute } from "./lib/store";
import { ago, dateTime } from "./lib/format";

const pages: Record<string, LazyExoticComponent<ComponentType<{ param: string }>>> = {
  dashboard: lazy(() => import("./pages/Dashboard")),
  hardware: lazy(() => import("./pages/Hardware")),
  monitor: lazy(() => import("./pages/Monitor")),
  optimizer: lazy(() => import("./pages/Optimizer")),
  games: lazy(() => import("./pages/Games")),
  nvidia: lazy(() => import("./pages/Nvidia")),
  gaming: lazy(() => import("./pages/Gaming")),
  lol: lazy(() => import("./pages/Lol")),
  drivers: lazy(() => import("./pages/Drivers")),
  storage: lazy(() => import("./pages/Storage")),
  report: lazy(() => import("./pages/Report")),
  learn: lazy(() => import("./pages/Learn")),
  settings: lazy(() => import("./pages/Settings")),
};

export function App() {
  const { info, infoError, devices, deviceId, setDeviceId, device, isLocal, refreshInfo } = useApp();
  const { page, param } = useRoute();
  const nav = NAV.find((n) => n.id === page) ?? NAV[0];
  const Page = pages[nav.id];

  if (!info) {
    return (
      <div className="boot">
        <div>
          <img src="/logo.svg" alt="" />
          <h2>Cobalto</h2>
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

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          <img src="/logo.svg" alt="" />
          <div>
            <b>Cobalto</b>
            <span>Intelligenza di sistema</span>
          </div>
        </div>
        <div className="devsel">
          <label htmlFor="dev">PC selezionato</label>
          <select id="dev" value={deviceId} onChange={(e) => setDeviceId(e.target.value)}>
            {devices.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
                {d.is_local ? " (questo PC)" : " (importato)"}
              </option>
            ))}
          </select>
          <div className="meta">
            {device?.is_local ? "Ultima analisi: " : "Importato: "}
            {device ? ago(device.is_local ? device.last_check_ms : device.imported_ms) : "—"}
            {device?.last_health != null && ` · salute ${device.last_health}`}
          </div>
        </div>
        <nav className="nav" aria-label="Sezioni">
          {GROUPS.map((g) => (
            <div key={g.id} role="group" aria-label={g.title || "Home"}>
              {g.title && <div className="nav-title">{g.title}</div>}
              {NAV.filter((n) => n.group === g.id).map((n) => (
                <a key={n.id} href={`#/${n.id}`} className={n.id === nav.id ? "active" : ""} aria-current={n.id === nav.id ? "page" : undefined}>
                  {n.icon}
                  {n.label}
                </a>
              ))}
            </div>
          ))}
        </nav>
        <div className="side-foot">
          {scanning.length > 0 && <span>Raccolta dati in corso…</span>}
          <span>{info.is_windows ? (info.is_admin ? "Amministratore" : "Modalità standard") : "Ambiente non Windows"} · v{info.version}</span>
          <span>Dati solo su questo PC: nulla viene inviato</span>
        </div>
      </aside>
      <main className="main">
        {!info.is_windows && (
          <div style={{ maxWidth: 1240, margin: "0 auto 14px" }}>
            <Notice kind="warn" title="Questo non è un computer Windows">
              Le misure di Windows (hardware dettagliato, driver, sicurezza, ottimizzazioni) non sono disponibili qui e l'app lo dichiara invece di mostrare valori inventati. Sono reali solo CPU, RAM, processi e volumi letti dal sistema in uso.
            </Notice>
          </div>
        )}
        <Suspense fallback={<Loading />}>
          {nav.localOnly && !isLocal ? (
            <div className="page">
              <PageHeader title={nav.label} subtitle={device ? `PC: ${device.name} · importato ${dateTime(device.imported_ms)}` : undefined} />
              <LocalOnly />
            </div>
          ) : (
            <Page key={`${nav.id}:${deviceId}`} param={param} />
          )}
        </Suspense>
      </main>
      <Toasts />
    </div>
  );
}
