import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { NAV, TABS, type Tone } from "../nav";
import { LEARN } from "../learn/content";
import { search, type PaletteItem } from "../lib/palette";
import { useApp } from "../lib/store";

interface Entry extends PaletteItem {
  icon: ReactNode;
  tone: Tone;
  run: () => void;
}

const svg = (d: string): ReactNode => (
  <svg viewBox="0 0 24 24" aria-hidden>
    <path d={d} />
  </svg>
);
export const SearchIcon = () => svg("M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13Zm4.6 11.1L20 20");
const ICON_THEME = svg("M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5Z");
const ICON_PLAY = svg("M8 5.5v13l10-6.5-10-6.5Z");
const ICON_HELP = svg("M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm-2.5 6.2a2.6 2.6 0 1 1 3.7 2.3c-.8.4-1.2 1-1.2 1.8M12 16.8h.01");
const navIcon = (id: string) => NAV.find((n) => n.id === id)!.icon;

const go = (hash: string) => {
  window.location.hash = hash;
};
const tabLabel = (id: string) => TABS.find((t) => t.id === id)?.label ?? NAV.find((n) => n.id === id)?.label ?? "";

/** Ricerca rapida: Ctrl+K (o «/») da qualsiasi pagina, poi frecce e Invio. Trova sezioni, spiegazioni e qualche comando. */
export function Palette({ onClose, onHelp }: { onClose: () => void; onHelp: () => void }) {
  const { isLocal, theme, setTheme, openTutorial } = useApp();
  const [q, setQ] = useState("");
  const [sel, setSel] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);

  const all = useMemo<Entry[]>(() => {
    const pages: Entry[] = NAV.filter((n) => isLocal || !n.localOnly).map((n) => ({
      id: `p:${n.id}`, label: n.label, sub: n.blurb, group: n.id === n.tab ? "Sezione" : tabLabel(n.tab), keys: n.keys, icon: n.icon, tone: n.tone, run: () => go(`#/${n.id}`),
    }));
    const hubs: Entry[] = [
      { id: "h:pc", label: "Il mio PC", sub: TABS.find((t) => t.id === "pc")!.blurb, group: "Sezione", keys: "tutto elenco", icon: navIcon("hardware"), tone: "teal", run: () => go("#/pc") },
      { id: "h:tools", label: "Strumenti", sub: TABS.find((t) => t.id === "tools")!.blurb, group: "Sezione", keys: "altro attrezzi sistema pulisci", icon: navIcon("optimizer"), tone: "cyan", run: () => go("#/tools") },
    ];
    const cmds: Entry[] = [
      { id: "c:theme", label: theme === "dark" ? "Passa al tema chiaro" : "Passa al tema scuro", sub: "Cambia l'aspetto dell'app", group: "Comando", keys: "tema aspetto colori scuro chiaro dark light", icon: ICON_THEME, tone: "gray", run: () => setTheme(theme === "dark" ? "light" : "dark") },
      { id: "c:help", label: "Come funziona questa pagina", sub: "Cosa fa ogni pulsante della pagina aperta", group: "Comando", keys: "aiuto help guida", icon: ICON_HELP, tone: "gray", run: onHelp },
      { id: "c:overlay", label: "Indicatore in gioco", sub: "FPS, CPU e scheda video sopra il gioco", group: "Comando", keys: "overlay fps sopra gioco angolo scorciatoia", icon: ICON_PLAY, tone: "gray", run: () => go("#/settings/background") },
      { id: "c:tray", label: "Icona e avvisi", sub: "Icona vicino all'orologio, avvisi e controllo settimanale", group: "Comando", keys: "tray notifiche avvisi settimanale automatico icona orologio", icon: ICON_HELP, tone: "gray", run: () => go("#/settings/background") },
      { id: "c:tut", label: "Rivedi il tutorial", sub: "La presentazione iniziale di Cobalto", group: "Comando", keys: "benvenuto introduzione", icon: ICON_PLAY, tone: "gray", run: openTutorial },
    ];
    const learn: Entry[] = LEARN.map((e) => ({ id: `l:${e.id}`, label: e.title, sub: e.short, group: "Spiegazioni", icon: navIcon("learn"), tone: "gold", run: () => go(`#/learn/${e.id}`) }));
    return [...pages, ...hubs, ...cmds, ...learn];
  }, [isLocal, theme, setTheme, openTutorial, onHelp]);

  const results = useMemo(() => search(all, q, q.trim() ? 9 : 8), [all, q]);
  useEffect(() => setSel(0), [q]);
  useEffect(() => input.current?.focus(), []);
  useEffect(() => {
    list.current?.querySelector<HTMLElement>(`[data-i="${sel}"]`)?.scrollIntoView({ block: "nearest" });
  }, [sel]);

  const pick = (e: Entry | undefined) => {
    if (!e) return;
    onClose();
    e.run();
  };
  const onKey = (ev: React.KeyboardEvent) => {
    if (ev.key === "ArrowDown") {
      ev.preventDefault();
      setSel((s) => (results.length ? (s + 1) % results.length : 0));
    } else if (ev.key === "ArrowUp") {
      ev.preventDefault();
      setSel((s) => (results.length ? (s - 1 + results.length) % results.length : 0));
    } else if (ev.key === "Enter") {
      ev.preventDefault();
      pick(results[sel]);
    } else if (ev.key === "Escape") {
      ev.preventDefault();
      onClose();
    }
  };

  return createPortal(
    <div className="palette-back" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="palette" role="dialog" aria-modal="true" aria-label="Ricerca rapida" onKeyDown={onKey}>
        <label className="palette-in">
          <SearchIcon />
          <input
            ref={input}
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="Cerca una sezione, una spiegazione o un comando…"
            aria-label="Cerca"
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-list"
            aria-activedescendant={results[sel] ? `pal-${sel}` : undefined}
            spellCheck={false}
          />
          <kbd>Esc</kbd>
        </label>
        {!q.trim() && <div className="palette-eyebrow">Vai a</div>}
        <ul className="palette-list" id="palette-list" role="listbox" ref={list}>
          {results.map((r, i) => (
            <li
              key={r.id}
              id={`pal-${i}`}
              data-i={i}
              role="option"
              aria-selected={i === sel}
              className={i === sel ? "on" : ""}
              onMouseMove={() => i !== sel && setSel(i)}
              onClick={() => pick(r)}
            >
              <span className={`tone-ic sm t-${r.tone}`}>{r.icon}</span>
              <span className="palette-t">
                <strong>{r.label}</strong>
                <span>{r.sub}</span>
              </span>
              <span className="palette-g">{r.group}</span>
            </li>
          ))}
          {results.length === 0 && <li className="palette-none">Nessun risultato per «{q}». Prova con un'altra parola, per esempio «dischi» o «temperature».</li>}
        </ul>
        <div className="palette-foot" aria-hidden>
          <span><kbd>↑</kbd><kbd>↓</kbd> scegli</span>
          <span><kbd>Invio</kbd> apri</span>
          <span><kbd>Ctrl</kbd><kbd>K</kbd> da qualsiasi pagina</span>
        </div>
      </div>
    </div>,
    document.body,
  );
}
