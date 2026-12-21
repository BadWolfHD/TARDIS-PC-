import { useEffect, useRef, useState, type CSSProperties } from "react";
import { FilesCard, GOALS, GpuPrefCard, HistoryCard, LEVEL, ManualCard, NvidiaCard } from "../components/GameTune";
import { OptimizeSheet, RestoreSheet } from "../components/GameSheets";
import { NvSourcesNote, NvTechList } from "../components/NvTech";
import { Poster, PosterAction, ShelfHead, gameColor, gameLauncher } from "../components/Shelf";
import { Btn, Card, Empty, ErrorBox, Loading, Modal, Notice, PageHeader, Segmented, Tabs, Tile } from "../components/ui";
import { NAV } from "../nav";
import { call } from "../lib/api";
import { dateTime } from "../lib/format";
import { useAction, useCall } from "../lib/store";
import type { CleanGame, TunePlan } from "../lib/types";
import { GameCleanFor } from "./Cleaner";

const goGame = (id: string) => { window.location.hash = `#/games/${encodeURIComponent(id)}`; };

export default function Games({ param }: { param: string }) {
  // «<id>/ottimizza»: apre subito la finestra «Ottimizza» (dal pulsante della Home). Non applica nulla da sola.
  const auto = param.endsWith("/ottimizza");
  const id = auto ? param.slice(0, -"/ottimizza".length) : param;
  return id ? <GamePage id={id} autoOpen={auto} /> : <GameList />;
}

function GameList() {
  const games = useCall<CleanGame[]>("clean_games_list", {});
  const { busy, run } = useAction();
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState("");
  const [folder, setFolder] = useState("");
  const list = games.data ?? [];
  const add = () =>
    run("gadd", async () => {
      const r = await call<{ id: string }>("user_game_add", { name, folder });
      setAdding(false);
      setName("");
      setFolder("");
      goGame(r.id);
    }, "Gioco aggiunto.");
  return (
    <div className="page">
      <PageHeader title="Giochi" subtitle="Ottimizza un gioco per questo PC e, se non ti piace, torna com'era prima." />
      {!games.data ? (games.error ? <ErrorBox error={games.error} onRetry={games.reload} /> : <Loading label="Cerco i tuoi giochi…" />) : list.length === 0 ? (
        <Empty icon={NAV.find((n) => n.id === "games")!.icon} title="Nessun gioco trovato" action={<Btn variant="primary" onClick={() => setAdding(true)}>Aggiungi un gioco</Btn>}>Cobalto cerca in Steam, Epic Games e Riot. GOG, EA e Ubisoft non sono ancora supportati: se il tuo gioco non c'è, aggiungi la sua cartella.</Empty>
      ) : (
        <div className="posters">
          {list.map((g) => <Poster key={g.id} g={g} />)}
          <PosterAction onClick={() => setAdding(true)} label="Aggiungi gioco" icon="plus" />
        </div>
      )}
      <section aria-label="Strumenti per giocare">
        <ShelfHead title="Per giocare meglio" />
        <div className="tile-grid">
          {NAV.filter((n) => ["nvidia", "gaming", "lol"].includes(n.id)).map((n) => (
            <Tile key={n.id} href={`#/${n.id}`} icon={n.icon} tone={n.tone} title={n.label} text={n.blurb} />
          ))}
        </div>
      </section>
      {adding && (
        <Modal title="Aggiungi un gioco" onClose={() => setAdding(false)} footer={<><Btn onClick={() => setAdding(false)}>Annulla</Btn><Btn variant="primary" busy={busy === "gadd"} disabled={!name.trim() || !folder.trim()} onClick={add}>Aggiungi</Btn></>}>
          <label className="field">Nome<input type="text" value={name} onChange={(e) => setName(e.target.value)} placeholder="Per esempio Valorant" maxLength={60} /></label>
          <label className="field">Cartella del gioco<input type="text" value={folder} onChange={(e) => setFolder(e.target.value)} placeholder="D:\Giochi\NomeGioco" className="mono" /></label>
          <p className="faint sm" style={{ margin: 0 }}>In Esplora file clicca sulla barra dell'indirizzo della cartella, copia il percorso e incollalo qui. Le cartelle di Windows, di sistema o personali (Documenti, Immagini…) vengono rifiutate.</p>
        </Modal>
      )}
    </div>
  );
}

function GamePage({ id, autoOpen }: { id: string; autoOpen: boolean }) {
  const games = useCall<CleanGame[]>("clean_games_list", {});
  const game = games.data?.find((g) => g.id === id) ?? null;
  if (!games.data) return <div className="page">{games.error ? <ErrorBox error={games.error} onRetry={games.reload} /> : <Loading />}</div>;
  if (!game) return <div className="page"><a className="crumb" href="#/games">‹ Giochi</a><Empty title="Gioco non trovato" action={<a className="btn primary" href="#/games">Torna ai giochi</a>}>Non risulta più tra i giochi di questo PC.</Empty></div>;
  return <GameView key={game.id} game={game} autoOpen={autoOpen} />;
}

type Tab = "settings" | "nvidia" | "clean";

function GameView({ game, autoOpen }: { game: CleanGame; autoOpen: boolean }) {
  const [goal, setGoal] = useState("balanced");
  const [display, setDisplay] = useState("");
  const [tab, setTab] = useState<Tab>("settings");
  const [sheet, setSheet] = useState<null | "opt" | "restore">(null);
  const planQ = useCall<TunePlan>("gametune_plan", { game_id: game.id, goal, display: display || undefined });
  // Tiene l'ultimo piano letto: cambiando obiettivo i pulsanti non spariscono.
  const [p, setP] = useState<TunePlan | null>(null);
  useEffect(() => { if (planQ.data) setP(planQ.data); }, [planQ.data]);
  const { run } = useAction();
  const autoDone = useRef(false);
  const last = p && p.history.filter((h) => !h.rescue).reduce((m, h) => Math.max(m, h.ts), 0);
  const fileChanges = p ? p.plan.files.flatMap((f) => f.changes.filter((c) => c.selected)).length : 0;
  const gpOpen = p && p.gpu_pref.eligible ? p.gpu_pref.items.filter((i) => i.current !== 2).length : 0;
  const canOptimize = !!p && !p.running && (fileChanges > 0 || gpOpen > 0);
  // Arrivati dalla Home con «Ottimizza per questo PC»: apre la finestra (una sola volta), dove scegli cosa applicare.
  useEffect(() => {
    if (autoOpen && p && canOptimize && !autoDone.current) { autoDone.current = true; setSheet("opt"); }
  }, [autoOpen, p, canOptimize]);
  const why = !p ? "Leggo il tuo PC e i file del gioco…" : p.running ? `${game.name} è aperto (${p.running}): chiudilo per applicare o ripristinare.` : last ? `Cobalto ha modificato questo gioco il ${dateTime(last)}.` : fileChanges === 0 && gpOpen === 0 ? (p.nvidia.is_nvidia ? "Per questo gioco non c'è nulla da cambiare in automatico: guarda i valori da impostare a mano e, nella scheda NVIDIA, cosa cambiare nell'app NVIDIA." : "Per questo gioco non c'è nulla da cambiare in automatico: guarda i valori da impostare a mano.") : "Cobalto non ha ancora modificato questo gioco: è com'era.";
  const remove = () => run("grem", async () => { await call("user_game_remove", { id: game.id }); window.location.hash = "#/games"; }, "Gioco tolto dall'elenco (i suoi file non sono stati toccati).");

  return (
    <div className="page">
      <a className="crumb" href="#/games">‹ Giochi</a>
      <section className="game-hero" aria-label={game.name} style={{ "--hc": gameColor(game.name) } as CSSProperties}>
        <div>
          <h1>{game.name}</h1>
          <div className="chips-info" style={{ marginTop: 10 }}>
            <span>{gameLauncher(game)}</span>
            {p?.pc.gpu_name && <span>{p.pc.gpu_name}</span>}
            {p?.pc.width ? <span>{p.pc.width}×{p.pc.height} · {p.pc.hz_current || "?"} Hz</span> : null}
            {p?.pc.ram_gb ? <span>RAM {Math.round(p.pc.ram_gb)} GB</span> : null}
          </div>
        </div>
        <div className="hero-actions">
          <button className="hero-btn primary" disabled={!canOptimize} onClick={() => setSheet("opt")}>
            <strong>Ottimizza per questo PC</strong>
            <span>Impostazioni video, scheda video e, se vuoi, il driver NVIDIA</span>
          </button>
          <button className="hero-btn" disabled={!p || !p.can_restore_all || !!p.running} onClick={() => setSheet("restore")} title={p && !p.can_restore_all ? "Cobalto non ha ancora modificato questo gioco" : undefined}>
            <strong>Ripristina com'era prima</strong>
            <span>Rimette i tuoi preset di prima di Cobalto</span>
          </button>
        </div>
        <p className="hero-note" role="status">{why}</p>
        <div className="row" style={{ gap: 14 }}>
          <Segmented options={GOALS.map((g) => ({ id: g.id, label: g.label }))} value={goal} onChange={setGoal} label="Obiettivo" />
          <span className="dim sm" style={{ flex: 1, minWidth: 220 }}>{GOALS.find((g) => g.id === goal)?.text}</span>
          {p && p.displays.length > 1 && (
            <label className="sm dim">Schermo{" "}
              <select value={display || p.pc.display_device} onChange={(e) => setDisplay(e.target.value)} aria-label="Schermo da usare">
                {p.displays.map((d) => <option key={d.device} value={d.device}>{d.name || d.device} · {d.w}×{d.h} {d.hz} Hz</option>)}
              </select>
            </label>
          )}
        </div>
      </section>

      <Tabs<Tab> value={tab} onChange={setTab} tabs={[{ id: "settings", label: "Impostazioni" }, { id: "nvidia", label: "NVIDIA" }, { id: "clean", label: "Pulizia" }]} />

      {tab !== "clean" && !p && (planQ.error ? <ErrorBox error={planQ.error} onRetry={planQ.reload} /> : <Loading label="Leggo il tuo PC e i file del gioco…" />)}
      {tab === "settings" && p && (
        <>
          {p.running && <Notice kind="warn" title="Il gioco è aperto">Chiudilo prima di applicare: lo riscriverebbe all'uscita e le modifiche andrebbero perse.</Notice>}
          <Notice kind="info" fold title="Come sono calcolati questi valori">
            Cobalto parte dal tuo PC (memoria video, thread della CPU, schermo) con regole semplici e le scrive nei file del gioco solo dove riconosce il formato. Non promette FPS: sono impostazioni prudenti e reversibili; prima di scrivere salva l'originale.
            <ul className="mini-list" style={{ marginTop: 8 }}>
              <li><strong>Livelli scelti:</strong> texture {LEVEL[p.targets.tex_level]}, ombre/effetti {LEVEL[p.targets.gpu_level]}, voci CPU {LEVEL[p.targets.cpu_level]}{p.targets.fps_cap ? `, limite ${p.targets.fps_cap} FPS` : ""}</li>
              {p.targets.reasons.map((r) => <li key={r.topic}><strong>{r.topic}:</strong> {r.text}</li>)}
            </ul>
          </Notice>
          <FilesCard p={p} onDone={planQ.reload} />
          <GpuPrefCard p={p} onDone={planQ.reload} />
          <ManualCard p={p} />
          <HistoryCard p={p} onDone={planQ.reload} />
        </>
      )}
      {tab === "nvidia" && p && (
        <>
          {!p.nv_tech.caps.is_nvidia ? (
            <Empty title="Nessuna scheda NVIDIA rilevata">DLSS, Frame Generation e Reflex richiedono una scheda NVIDIA GeForce. Scheda trovata: {p.pc.gpu_name || "non rilevata"}.</Empty>
          ) : (
            <>
              <Card title="Tecnologie NVIDIA in questo gioco" subtitle={`${p.pc.gpu_name}${p.nv_tech.caps.generation ? ` · architettura ${p.nv_tech.caps.generation}` : ""}`}>
                <NvTechList cards={p.nv_tech.cards} />
                {p.nv_tech.scan.truncated && <p className="faint sm">La cartella del gioco è molto grande: la ricerca si è fermata al limite ({p.nv_tech.scan.visited.toLocaleString("it-IT")} voci).</p>}
                {!p.nv_tech.scan.done && <p className="faint sm">La cartella del gioco non è stata letta: i risultati vengono solo dalla scheda e dagli elenchi ufficiali.</p>}
                <div style={{ marginTop: 12 }}><NvSourcesNote s={p.nv_tech.sources} /></div>
              </Card>
              <details>
                <summary className="dim" style={{ cursor: "pointer", padding: "4px 2px" }}>Driver NVIDIA: cosa cambiare nell'app NVIDIA</summary>
                <div style={{ marginTop: 10 }}><NvidiaCard p={p} /></div>
              </details>
            </>
          )}
        </>
      )}
      {tab === "clean" && <GameCleanFor game={game} />}

      {game.custom && <div><Btn small onClick={remove} title="Toglie il gioco dall'elenco di Cobalto: i suoi file non vengono toccati">Togli dall'elenco</Btn></div>}

      {sheet === "opt" && p && <OptimizeSheet p={p} onClose={() => setSheet(null)} onDone={planQ.reload} />}
      {sheet === "restore" && p && <RestoreSheet p={p} onClose={() => setSheet(null)} onDone={planQ.reload} />}
    </div>
  );
}
