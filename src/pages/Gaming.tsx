import { useRef, useState } from "react";
import { CompareView, SessionView } from "../components/SessionView";
import { PageVoice } from "../components/PageVoice";
import { GameModeCard } from "../components/GameMode";
import { Badge, Btn, Card, Empty, ErrorBox, Hint, Kv, Loading, Modal, Na, Notice, PROC_CLASS, Stat } from "../components/ui";
import { call } from "../lib/api";
import { bytes, dateTime, duration, num, pct, mb } from "../lib/format";
import { useAction, useApp, useCall } from "../lib/store";
import type { Diagnosis, Game, GameSession, ProcInfo, RecorderStatus, Requirements } from "../lib/types";
import { gamingVoice } from "../lib/pageVoice";

interface SessionRow { id: string; game: string; process: string; label: string; started_ms: number; ended_ms: number; summary: GameSession["summary"] }
const NOISY = new Set(["overlay", "peripheral", "sync", "communication", "launcher"]);

export default function Gaming() {
  const { info, steamOptIn, toast } = useApp();
  const games = useCall<Game[]>("games_list", {});
  const sessions = useCall<SessionRow[]>("session_list", { limit: 50 });
  const status = useCall<RecorderStatus>("session_status", {}, { every: 1000 });
  const procs = useCall<ProcInfo[]>("top_processes", {}, { every: 5000 });
  const { busy, run } = useAction();
  const [game, setGame] = useState("");
  const [proc, setProc] = useState("");
  const [label, setLabel] = useState("");
  const [view, setView] = useState<{ s: GameSession; d: Diagnosis | null } | null>(null);
  const [cmp, setCmp] = useState<string[]>([]);
  const [cmpView, setCmpView] = useState<[GameSession, GameSession] | null>(null);
  const [req, setReq] = useState<{ g: Game; r: Requirements } | null>(null);
  const st = status.data;
  const nameRef = useRef<HTMLInputElement>(null);
  const last = (sessions.data ?? []).reduce<SessionRow | null>((a, b) => (!a || b.started_ms > a.started_ms ? b : a), null);
  const voice = gamingVoice({
    windows: !!info?.is_windows,
    recording: st?.active ? { game: st.game, elapsed: duration(st.elapsed_s), fps: st.fps_available ? st.last_fps ?? null : null } : null,
    last: last ? { game: last.game, avgFps: last.summary.fps_available ? last.summary.avg_fps ?? null : null } : null,
  });
  const toForm = () => {
    nameRef.current?.scrollIntoView({ behavior: "smooth", block: "center" });
    nameRef.current?.focus({ preventScroll: true });
  };

  const start = () =>
    run("start", async () => {
      await call("session_start", { game: game.trim(), process: proc.trim(), label: label.trim() });
      await status.reload();
    }, "Registrazione avviata: gioca normalmente, poi torna qui e premi «Termina».");
  const stop = () =>
    run("stop", async () => {
      const r = await call<{ session: GameSession; diagnosis: Diagnosis }>("session_stop", {});
      setView({ s: r.session, d: r.diagnosis });
      await Promise.all([status.reload(), sessions.reload()]);
    });
  const open = (id: string) => run("open", async () => { const r = await call<{ session: GameSession; diagnosis: Diagnosis }>("session_get", { id }); setView({ s: r.session, d: r.diagnosis }); });
  const compare = () => run("cmp", async () => {
    const [a, b] = await Promise.all(cmp.map((id) => call<{ session: GameSession }>("session_get", { id })));
    setCmpView([a.session, b.session]);
  });
  const noisy = (procs.data ?? []).filter((p) => NOISY.has(p.class));

  const fetchReq = (g: Game) => run("req", async () => {
    const r = await call<Requirements>("game_requirements", { app_id: g.app_id, consent: true });
    setReq({ g, r });
  });

  return (
    <div className="page">
      <PageVoice title="Prestazioni di gioco" voice={voice} color="var(--t-purple)"
        extra={<a className="pill-btn" href="#/games" title="Impostazioni, NVIDIA e pulizia di ogni gioco">I miei giochi</a>}
        action={voice.primary === "stop" ? { label: "Termina e analizza", onClick: stop, busy: busy === "stop" }
          : voice.primary === "openLast" && last ? { label: "Apri l'ultima", onClick: () => open(last.id), busy: busy === "open" }
          : voice.primary === "form" ? { label: "Misura una partita", onClick: toForm } : undefined} />
      <GameModeCard />
      {info && !info.presentmon.available && (
        <Notice kind="warn" title="PresentMon non incluso: niente FPS">
          {info.presentmon.note} Le sessioni registreranno comunque carico, temperature e memoria, ma gli FPS e il frame time non saranno misurati. <Hint id="presentmon" />{" "}
          <button className="chip" onClick={() => call("open_url", { url: "https://github.com/GameTechDev/PresentMon/releases" }).catch((e) => toast(String(e), "err"))}>Pagina ufficiale di PresentMon</button>
        </Notice>
      )}

      <Card title={st?.active ? "Registrazione in corso" : "Registra una sessione di gioco"} subtitle="Misura mentre giochi: grafici e diagnosi.">
        {st?.active ? (
          <div style={{ display: "grid", gap: 12 }}>
            <div className="grid g4">
              <Stat label="Gioco" value={st.game} sub={st.process} />
              <Stat label="Tempo" value={duration(st.elapsed_s)} sub={st.game_seen ? "gioco rilevato" : "in attesa che il gioco si avvii…"} />
              <Stat label="FPS (ultimo secondo)" value={st.last_fps != null ? num(st.last_fps, 0) : "—"} sub={st.fps_available ? `${num(st.frames, 0)} fotogrammi` : "FPS non misurati"} />
              <div className="row"><Btn variant="danger" onClick={stop} busy={busy === "stop"}>Termina e analizza</Btn></div>
            </div>
            {!st.fps_available && <p className="dim sm">{st.fps_note}</p>}
          </div>
        ) : (
          <div style={{ display: "grid", gap: 12 }}>
            <div className="grid g3">
              <label className="field">Nome del gioco<input ref={nameRef} type="text" value={game} onChange={(e) => setGame(e.target.value)} list="gamenames" placeholder="es. League of Legends" maxLength={80} /></label>
              <label className="field">Programma da misurare (nome del file .exe)<input type="text" value={proc} onChange={(e) => setProc(e.target.value)} placeholder="es. League of Legends.exe" maxLength={80} className="mono" /></label>
              <label className="field">Etichetta (facoltativa)<input type="text" value={label} onChange={(e) => setLabel(e.target.value)} placeholder="es. prima della pulizia" maxLength={60} /></label>
            </div>
            <datalist id="gamenames">{(games.data ?? []).map((g) => <option key={g.id} value={g.name} />)}</datalist>
            <div className="row"><Btn variant="primary" onClick={start} busy={busy === "start"} disabled={!game.trim() || !proc.trim() || !info?.is_windows} title={!info?.is_windows ? "La registrazione funziona solo su Windows" : undefined}>Avvia registrazione</Btn><span className="dim sm">La registrazione parte subito e attende l'avvio del gioco. Non modifica nulla.</span></div>
          </div>
        )}
      </Card>

      <div className="grid g2">
        <Card title="Giochi rilevati" subtitle="Da Steam, Epic Games e Riot." flush>
          {games.error && !games.data ? <div className="card-body"><ErrorBox error={games.error} onRetry={games.reload} /></div> : !games.data ? <div className="card-body"><Loading /></div> : games.data.length === 0 ? <div className="card-body"><Empty title="Nessun gioco rilevato">Nessuna libreria Steam, Epic o Riot trovata. Puoi comunque registrare una sessione scrivendo a mano il nome del programma.</Empty></div> : (
            <div className="scroll-x"><table className="t"><thead><tr><th>Gioco</th><th>Launcher</th><th className="num">Dimensione</th><th /></tr></thead>
              <tbody>{games.data.map((g) => (
                <tr key={g.id}><td><strong>{g.name}</strong><div className="faint sm mono" title={g.install_dir}>{g.process_names.join(", ") || "nome del programma sconosciuto"}</div></td><td>{g.launcher}</td><td className="num">{g.size_bytes != null ? bytes(g.size_bytes, 0) : <Na />}</td>
                  <td className="num"><div className="row" style={{ justifyContent: "flex-end" }}>
                    <Btn small onClick={() => { setGame(g.name); setProc(g.process_names[0] ?? ""); window.scrollTo({ top: 0, behavior: "smooth" }); }}>Misura</Btn>
                    {g.app_id && g.launcher === "steam" && (steamOptIn ? <Btn small busy={busy === "req"} onClick={() => fetchReq(g)} title="Invia a Steam solo il numero dell'app">Requisiti</Btn> : <span className="faint sm" title="Attivalo in Impostazioni → Privacy">requisiti: disattivato</span>)}
                  </div></td></tr>))}</tbody></table></div>
          )}
        </Card>
        <Card title="Programmi che possono interferire" subtitle="Overlay, registratori, launcher e chat attivi ora." hint="gamedvr">
          {!procs.data ? <Loading /> : noisy.length === 0 ? <p className="dim">Nessun programma di questo tipo in esecuzione.</p> : (
            <table className="t"><thead><tr><th>Programma</th><th>Categoria</th><th className="num">CPU</th><th className="num">RAM</th></tr></thead>
              <tbody>{noisy.map((p) => <tr key={p.name}><td title={p.note}><strong>{p.name}</strong></td><td><Badge kind="info">{PROC_CLASS[p.class] ?? p.class}</Badge></td><td className="num">{pct(p.cpu_pct, 0)}</td><td className="num">{mb(p.mem_mb)}</td></tr>)}</tbody></table>
          )}
          <p className="dim sm" style={{ marginTop: 8 }}>Essere in esecuzione non significa causare cali di FPS: la diagnosi di una sessione dice se ci sono prove. Per chiuderli usa Monitoraggio.</p>
        </Card>
      </div>

      <Card title="Sessioni registrate" subtitle="Seleziona due sessioni per confrontarle." actions={cmp.length === 2 && <Btn variant="primary" small onClick={compare} busy={busy === "cmp"}>Confronta le 2 selezionate</Btn>} flush>
        {!sessions.data ? <div className="card-body"><Loading /></div> : sessions.data.length === 0 ? <div className="card-body"><Empty title="Nessuna sessione">Registra una partita per vedere qui i risultati.</Empty></div> : (
          <div className="scroll-x"><table className="t"><thead><tr><th /><th>Quando</th><th>Gioco</th><th className="num">Durata</th><th className="num">FPS medi</th><th className="num">1% low</th><th className="num">Cali</th><th /></tr></thead>
            <tbody>{sessions.data.map((s) => (
              <tr key={s.id}>
                <td><input type="checkbox" aria-label="Seleziona per il confronto" checked={cmp.includes(s.id)} onChange={(e) => setCmp((c) => e.target.checked ? [...c, s.id].slice(-2) : c.filter((x) => x !== s.id))} /></td>
                <td>{dateTime(s.started_ms)}</td><td><strong>{s.game}</strong>{s.label && <span className="faint"> · {s.label}</span>}</td><td className="num">{duration(s.summary.duration_s)}</td>
                <td className="num">{s.summary.avg_fps != null ? num(s.summary.avg_fps, 0) : "—"}</td><td className="num">{s.summary.low1_fps != null ? num(s.summary.low1_fps, 0) : "—"}</td><td className="num">{s.summary.fps_available ? s.summary.drops.length : "—"}</td>
                <td className="num"><div className="row" style={{ justifyContent: "flex-end" }}><Btn small onClick={() => open(s.id)}>Apri</Btn><Btn small variant="danger" onClick={() => run("del", async () => { await call("session_delete", { id: s.id }); setCmp((c) => c.filter((x) => x !== s.id)); await sessions.reload(); }, "Sessione eliminata.")}>Elimina</Btn></div></td>
              </tr>))}</tbody></table></div>
        )}
      </Card>

      {view && <Modal title="Sessione di gioco" wide onClose={() => setView(null)}><SessionView s={view.s} d={view.d} /></Modal>}
      {cmpView && <Modal title="Confronto" wide onClose={() => setCmpView(null)}><CompareView a={cmpView[0]} b={cmpView[1]} /></Modal>}
      {req && (
        <Modal title={`Requisiti di ${req.g.name}`} onClose={() => setReq(null)}>
          <Kv k="Minimi">{req.r.minimum || <Na />}</Kv>
          <Kv k="Consigliati">{req.r.recommended || <Na />}</Kv>
          <p className="faint sm">Fonte: {req.r.source}. Sono i requisiti dichiarati dal produttore, non una valutazione del tuo PC.</p>
        </Modal>
      )}
    </div>
  );
}
