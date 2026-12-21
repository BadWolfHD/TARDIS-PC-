import { useEffect, useState } from "react";
import { NAV, TABS, type NavItem, type TabId } from "../nav";
import { CobaltoMark } from "./Logo";
import { SearchIcon } from "./Palette";

const CHEV = (
  <svg viewBox="0 0 24 24" aria-hidden width="14" height="14">
    <path d="m9 6 6 6-6 6" />
  </svg>
);

/** I gruppi apribili della barra laterale: la loro voce principale è la pagina di panoramica (o la sezione stessa). */
const GROUPS: { tab: TabId; overview: string; label: string }[] = [
  { tab: "games", overview: "games", label: "Giochi" },
  { tab: "pc", overview: "pc", label: "Il mio PC" },
  { tab: "more", overview: "more", label: "Altro" },
];

const STORE_KEY = "cobalto.side.closed";
function readClosed(): string[] {
  try {
    return JSON.parse(localStorage.getItem(STORE_KEY) ?? "[]") as string[];
  } catch {
    return [];
  }
}

function Item({ n, active, child }: { n: NavItem; active: boolean; child?: boolean }) {
  return (
    <a className={`side-item ${child ? "child" : ""} ${active ? "on" : ""}`} href={`#/${n.id}`} aria-current={active ? "page" : undefined} title={n.label}>
      <span className={`tone-ic xs t-${n.tone}`}>{n.icon}</span>
      <span className="side-label">{n.label}</span>
    </a>
  );
}

/** Navigazione laterale flottante: tutte le sezioni sempre visibili, raggruppate come le pagine a riquadri. */
export function Sidebar({ page, busy, isLocal, status, onSearch }: { page: string; busy: boolean; isLocal: boolean; status?: string; onSearch: () => void }) {
  const [closed, setClosed] = useState<string[]>(readClosed);
  useEffect(() => {
    try {
      localStorage.setItem(STORE_KEY, JSON.stringify(closed));
    } catch {
      /* nessuna memoria disponibile: la scelta vale solo per questa sessione */
    }
  }, [closed]);
  const visible = (n: NavItem) => !n.hidden && (isLocal || !n.localOnly);
  const home = NAV.find((n) => n.id === "dashboard")!;
  const diag = NAV.find((n) => n.id === "diagnosis")!;
  const settings = NAV.find((n) => n.id === "settings")!;
  const activeGroup = page === "gaming" ? "games" : NAV.find((n) => n.id === page)?.tab ?? page;

  return (
    <aside className="side" aria-label="Navigazione">
      <a className={`brand ${busy ? "busy" : ""}`} href="#/dashboard" aria-label="Cobalto, vai alla Home">
        <CobaltoMark mode="beat" />
        <b>Cobalto</b>
      </a>

      <button className="side-search" onClick={onSearch} aria-label="Cerca in Cobalto (Ctrl+K)" title="Cerca una sezione o una spiegazione (Ctrl+K)">
        <SearchIcon />
        <span className="side-label">Cerca</span>
        <kbd className="side-label">Ctrl K</kbd>
      </button>

      <nav className="side-nav" aria-label="Sezioni">
        <Item n={home} active={page === "dashboard"} />
        {visible(diag) && <Item n={diag} active={page === "diagnosis"} />}

        {GROUPS.map((g) => {
          const items = NAV.filter((n) => (n.tab === g.tab || (g.tab === "games" && n.id === "gaming")) && n.id !== g.overview && n.id !== "settings" && visible(n));
          const open = !closed.includes(g.tab) || activeGroup === g.tab;
          const blurb = TABS.find((t) => t.id === g.tab)?.blurb;
          return (
            <div key={g.tab} className={`side-group ${open ? "open" : ""}`}>
              <div className="side-head">
                <a className={`side-head-link ${page === g.overview ? "on" : ""}`} href={`#/${g.overview}`} aria-current={page === g.overview ? "page" : undefined} title={blurb}>
                  {g.label}
                </a>
                <button
                  className="side-toggle"
                  aria-expanded={open}
                  aria-label={open ? `Chiudi il gruppo ${g.label}` : `Apri il gruppo ${g.label}`}
                  onClick={() => setClosed((c) => (c.includes(g.tab) ? c.filter((x) => x !== g.tab) : [...c, g.tab]))}
                >
                  {CHEV}
                </button>
              </div>
              <div className="side-children" hidden={!open}>
                {items.map((n) => (
                  <Item key={n.id} n={n} active={page === n.id} child />
                ))}
              </div>
            </div>
          );
        })}
      </nav>

      <div className="side-foot">
        {status && <p className="side-status side-label">{status}</p>}
        <Item n={settings} active={page === "settings"} />
      </div>
    </aside>
  );
}
