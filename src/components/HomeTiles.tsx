// Home: riquadri con dati veri sotto il riquadro principale. Ognuno porta alla pagina dove si approfondisce.
import type { CSSProperties, ReactNode } from "react";
import { Bar } from "./ui";
import { autoCheckSummary } from "../lib/background";
import { ago, bytes } from "../lib/format";
import { diskTile, gameTile, pcTile, routineTile } from "../lib/homeTiles";
import { useCall } from "../lib/store";
import type { AutoCheckInfo, Game, GameSession, Inventory } from "../lib/types";

type SessionRow = Pick<GameSession, "game" | "started_ms" | "summary">;

const ICON: Record<"pc" | "disk" | "game" | "week", ReactNode> = {
  pc: <svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M8 20h8M12 16v4" /></svg>,
  disk: <svg viewBox="0 0 24 24"><path d="M4 7c0-1.7 3.6-3 8-3s8 1.3 8 3v10c0 1.7-3.6 3-8 3s-8-1.3-8-3zM4 7c0 1.7 3.6 3 8 3s8-1.3 8-3" /></svg>,
  game: <svg viewBox="0 0 24 24"><path d="M7 8h10a4 4 0 0 1 3.9 4.9l-.8 3.5a2.3 2.3 0 0 1-4 1L14.5 16h-5l-1.6 1.4a2.3 2.3 0 0 1-4-1l-.8-3.5A4 4 0 0 1 7 8zM8 11v3M6.5 12.5h3M15.5 12h.01M17.5 13.5h.01" /></svg>,
  week: <svg viewBox="0 0 24 24"><rect x="3.5" y="5" width="17" height="15" rx="2" /><path d="M3.5 10h17M8 3v4M16 3v4M9 15l2 2 4-4" /></svg>,
};

function Tile({ href, icon, title, children, foot, label }: { href: string; icon: keyof typeof ICON; title: string; children: ReactNode; foot?: ReactNode; label: string }) {
  return (
    <a className={`tile t-${icon}`} href={href} aria-label={label}>
      <span className="tile-k">
        <span className="tile-ic" aria-hidden>{ICON[icon]}</span>
        {title}
      </span>
      <span className="tile-body">{children}</span>
      {foot && <span className="tile-foot">{foot}</span>}
    </a>
  );
}

export function HomeTiles({ inventory, isLocal, showDisks }: { inventory: Inventory | null; isLocal: boolean; showDisks: boolean }) {
  const games = useCall<Game[]>(isLocal ? "games_list" : null, {});
  const sessions = useCall<SessionRow[]>(isLocal ? "session_list" : null, { limit: 20 });
  const week = useCall<AutoCheckInfo>(isLocal ? "auto_check_get" : null, {});
  const now = Date.now();

  const pc = inventory ? pcTile(inventory, now) : null;
  const disks = inventory && showDisks ? diskTile(inventory.volumes ?? [], (n) => bytes(n, 0)) : null;
  const gameLoaded = sessions.data != null || sessions.error != null;
  const g = gameLoaded ? gameTile(sessions.data ?? [], games.data ?? [], now) : null;
  const r = routineTile(week.data);

  return (
    <div className="tiles" style={{ "--n": 1 + (disks ? 1 : 0) + (isLocal ? 1 : 0) + (isLocal && r ? 1 : 0) } as CSSProperties}>
      <Tile href="#/hardware" icon="pc" title="Il tuo PC" label="Il tuo PC: apri l'Hardware" foot={pc?.foot || undefined}>
        {!pc ? <strong className="tile-big wait">…</strong> : (
          <>
            <strong className="tile-big">{pc.gpu ?? "Scheda video non letta"}</strong>
            {pc.cpu && <span className="tile-line">{pc.cpu}</span>}
            {pc.ram && <span className="tile-line">{pc.ram}</span>}
          </>
        )}
      </Tile>

      {disks && (
        <Tile href="#/storage" icon="disk" title="Dischi" label="Dischi: apri l'Archiviazione" foot={disks.foot + (disks.more ? ` · altri ${disks.more}` : "")}>
          <span className="tile-disks">
            {disks.rows.map((d) => (
              <span key={d.mount} className="tile-disk">
                <span className="row"><b>{d.mount}</b><span className="dim sm">{d.label}</span><span className="spacer" /><span className="sm">{d.usedPct}% pieno</span></span>
                <Bar value={d.usedPct} kind={d.tone} />
              </span>
            ))}
          </span>
        </Tile>
      )}

      {isLocal && (
        <Tile href="#/gaming" icon="game" title="Giochi" label="Giochi: apri FPS e partite"
          foot={g?.kind === "last" ? `Ultima partita ${g.when}` : g?.kind === "found" ? "Registra una partita per misurare gli FPS" : undefined}>
          {!g ? <strong className="tile-big wait">…</strong>
            : g.kind === "last" ? (
              g.fps != null ? (
                <>
                  <strong className="tile-big">{g.fps} <small>FPS medi</small></strong>
                  <span className="tile-line">{g.game}</span>
                </>
              ) : (
                <>
                  <strong className="tile-big">{g.game}</strong>
                  <span className="tile-line">FPS non misurati in questa partita</span>
                </>
              ))
            : g.kind === "found" ? (
              <>
                <strong className="tile-big">{g.count} <small>{g.count === 1 ? "gioco trovato" : "giochi trovati"}</small></strong>
                {g.from && <span className="tile-line">{g.from}</span>}
              </>
            ) : (
              <>
                <strong className="tile-big">Nessuna partita</strong>
                <span className="tile-line">Avvia un gioco e registra la partita: ti dico gli FPS</span>
              </>
            )}
        </Tile>
      )}

      {isLocal && r && (
        <Tile href="#/settings/background" icon="week" title="Controllo settimanale" label="Controllo settimanale: apri le impostazioni"
          foot={r.on ? "Funziona quando Cobalto è aperto" : <span className="tile-cta">Attivalo</span>}>
          <strong className="tile-big">{r.big}</strong>
          <span className="tile-line">{r.on ? autoCheckSummary(week.data?.last ?? null, (n) => bytes(n), (ts) => ago(ts, now)) : "Ogni settimana guardo il PC da solo e ti avviso"}</span>
        </Tile>
      )}
    </div>
  );
}
