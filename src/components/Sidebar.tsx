import { useEffect, useState } from "react";
import { NAV, TABS, type NavItem, type TabId, type Tone } from "../nav";
import { CobaltoMark } from "./Logo";
import { SearchIcon } from "./Palette";

const CHEV = (
  <svg viewBox="0 0 24 24" aria-hidden width="14" height="14">
    <path d="m9 6 6 6-6 6" />
  </svg>
);

/** I gruppi apribili della barra laterale: la loro voce principale è la pagina di panoramica (o la sezione stessa). */
const GROUPS: { tab: TabId; overview: string; label: string; icon: string; tone: Tone }[] = [
  { tab: "games", overview: "games", label: "Giochi", icon: "games", tone: "purple" },
  { tab: "pc", overview: "pc", label: "Il mio PC", icon: "hardware", tone: "teal" },
  { tab: "tools", overview: "tools", label: "Strumenti", icon: "optimizer", tone: "cyan" },
];

// I gruppi partono chiusi: si ricordano quelli che hai aperto tu. Quello della pagina in cui sei è sempre aperto.
const STORE_KEY = "cobalto.side.open";
function readOpen(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(STORE_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

function Item({ n, active, child }: { n: NavItem; active: boolean; child?: boolean }) {
  return (
    <a className={`side-item ${child ? "child" : ""} ${active ? "on" : ""}`} data-tour={n.id} href={`#/${n.id}`} aria-current={active ? "page" : undefined} title={n.label}>
      <span className={`tone-ic xs t-${n.tone}`}>{n.icon}</span>
      <span className="side-label">{n.label}</span>
    </a>
  );
}

/** Navigazione laterale flottante: tutte le sezioni sempre visibili, raggruppate come le pagine a riquadri. */
export function Sidebar({ page, busy, isLocal, status, onSearch }: { page: string; busy: boolean; isLocal: boolean; status?: string; onSearch: () => void }) {
  const [opened, setOpened] = useState<string[]>(readOpen);
  useEffect(() => {
    try {
      localStorage.setItem(STORE_KEY, JSON.stringify(opened));
    } catch {
      /* nessuna memoria disponibile: la scelta vale solo per questa sessione */
    }
  }, [opened]);
  const visible = (n: NavItem) => !n.hidden && (isLocal || !n.localOnly);
  const home = NAV.find((n) => n.id === "dashboard")!;
  const settings = NAV.find((n) => n.id === "settings")!;
  const activeGroup = NAV.find((n) => n.id === page)?.tab ?? (page === "more" ? "tools" : page);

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
        <Item n={home} active={page === "dashboard" || page === "diagnosis"} />

        {GROUPS.map((g) => {
          const items = NAV.filter((n) => n.tab === g.tab && n.id !== g.overview && visible(n));
          const open = opened.includes(g.tab) || activeGroup === g.tab;
          const blurb = TABS.find((t) => t.id === g.tab)?.blurb;
          return (
            <div key={g.tab} className={`side-group ${open ? "open" : ""}`}>
              <div className="side-head">
                <a data-tour={g.tab} className={`side-item side-head-link ${page === g.overview ? "on" : ""} ${activeGroup === g.tab && page !== g.overview ? "within" : ""}`} href={`#/${g.overview}`} aria-current={page === g.overview ? "page" : undefined} title={blurb}>
                  <span className={`tone-ic xs t-${g.tone}`}>{NAV.find((n) => n.id === g.icon)?.icon}</span>
                  <span className="side-label">{g.label}</span>
                </a>
                <button
                  className="side-toggle"
                  aria-expanded={open}
                  aria-label={open ? `Chiudi il gruppo ${g.label}` : `Apri il gruppo ${g.label}`}
                  onClick={() => setOpened((o) => (o.includes(g.tab) ? o.filter((x) => x !== g.tab) : [...o, g.tab]))}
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
        <Item n={settings} active={page === "settings" || page === "learn"} />
      </div>
    </aside>
  );
}
