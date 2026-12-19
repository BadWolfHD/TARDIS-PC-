import { useState } from "react";
import { DiagnosisView, SessionView } from "../components/SessionView";
import { Badge, Btn, Card, Empty, ErrorBox, Hint, Kv, Loading, Modal, Na, Notice, PageHeader } from "../components/ui";
import { call } from "../lib/api";
import { bytes, dateTime, duration, num } from "../lib/format";
import { useAction, useApp, useCall } from "../lib/store";
import type { Diagnosis, GameSession, LolAnalysis, RecorderStatus, RepairStep } from "../lib/types";

interface SessionRow { id: string; game: string; process: string; label: string; started_ms: number; summary: GameSession["summary"] }
const STEP: Record<string, { label: string; kind: "ok" | "warn" | "na" | "info" }> = { ok: { label: "A posto", kind: "ok" }, attention: { label: "Da controllare", kind: "warn" }, manual: { label: "Azione tua", kind: "info" }, unknown: { label: "Non verificabile", kind: "na" } };

export default function Lol() {
  const { info } = useApp();
  const an = useCall<LolAnalysis>("lol_analyze", {});
  const sessions = useCall<SessionRow[]>("session_list", { limit: 50 });
  const status = useCall<RecorderStatus>("session_status", {}, { every: 1500 });
  const { busy, run } = useAction();
  const [view, setView] = useState<{ s: GameSession; d: Diagnosis | null } | null>(null);
  const [confirmLogs, setConfirmLogs] = useState(false);
  const r = an.data?.report;
  const lolSessions = (sessions.data ?? []).filter((s) => /league of legends/i.test(s.process) || /league of legends/i.test(s.game));
  const st = status.data;

  if (an.error && !an.data) return <div className="page"><PageHeader title="League of Legends" /><ErrorBox error={an.error} onRetry={an.reload} /></div>;
  if (!an.data || !r) return <div className="page"><PageHeader title="League of Legends" /><Loading label="Analisi dell'installazione…" /></div>;

  const doStep = (s: RepairStep) => {
    if (s.in_app_action === "open_riot_client") return run("open", () => call("lol_open_client", {}), "Riot Client aperto.");
    if (s.in_app_action === "clean_logs") setConfirmLogs(true);
  };
  const startSession = () => run("start", async () => { await call("session_start", { game: "League of Legends", process: "League of Legends.exe", label: "" }); await status.reload(); }, "Registrazione avviata: gioca una partita, poi torna qui e premi «Termina».");
  const stopSession = () => run("stop", async () => { const x = await call<{ session: GameSession; diagnosis: Diagnosis }>("session_stop", {}); setView({ s: x.session, d: x.diagnosis }); await Promise.all([status.reload(), sessions.reload()]); });
  const openSession = (id: string) => run("o", async () => { const x = await call<{ session: GameSession; diagnosis: Diagnosis }>("session_get", { id }); setView({ s: x.session, d: x.diagnosis }); });

  return (
    <div className="page">
      <PageHeader title="League of Legends" subtitle="Analizzatore dei cali improvvisi di FPS. Trova la causa con prove misurate e guida la riparazione dal passo meno invasivo al più invasivo: la reinstallazione non è mai automatica." actions={<Btn onClick={an.reload} busy={an.loading}>Rianalizza</Btn>} />
      {!r.found && <Notice kind="warn" title="Installazione non trovata">L'app cerca League of Legends nei file del Riot Client e in <span className="mono">C:\Riot Games</span>. {info && !info.is_windows ? "Questo non è un PC Windows." : "Apri il Riot Client almeno una volta, oppure verifica l'installazione."}</Notice>}

      <Card title="Come si trova il problema" subtitle="I cali a metà partita che ti costringono a reinstallare hanno cause diverse: l'app le distingue invece di indovinare.">
        <ol className="mini-list" style={{ listStyle: "none" }}>
          <li><b>1.</b> Registra una partita: l'app misura FPS, frame time, carico, temperature e memoria secondo per secondo.</li>
          <li><b>2.</b> Al termine valuta 10 ipotesi (temperature, limiti di CPU o GPU, RAM, driver, programmi in background, disco, piano energetico, impostazioni, Riot Client) e indica solo quelle con prove.</li>
          <li><b>3.</b> Se il problema riguarda i file del gioco, il percorso di riparazione sotto procede dal passo più leggero al più pesante.</li>
        </ol>
        <div className="row" style={{ marginTop: 10 }}>
          {st?.active ? <><Badge kind="accent">Registrazione in corso: {st.game} · {duration(st.elapsed_s)} {st.last_fps != null && `· ${num(st.last_fps, 0)} FPS`}</Badge><Btn variant="danger" onClick={stopSession} busy={busy === "stop"}>Termina e analizza</Btn></> : <Btn variant="primary" onClick={startSession} busy={busy === "start"} disabled={!info?.is_windows}>Registra una partita</Btn>}
          {r.found && <Btn onClick={() => run("open", () => call("lol_open_client", {}), "Riot Client aperto.")} busy={busy === "open"}>Apri il Riot Client</Btn>}
        </div>
        {info && !info.presentmon.available && <p className="dim sm" style={{ marginTop: 8 }}>PresentMon non è incluso: la sessione non conterà gli FPS, ma registrerà comunque carico e temperature. <Hint id="presentmon" /></p>}
      </Card>

      {r.found && (
        <>
          <Card title="Percorso di riparazione" subtitle="Dal meno invasivo al più invasivo. Il passo consigliato è evidenziato.">
            <div className="steps">
              {an.data.plan.map((s) => (
                <div key={s.id} className={`step ${s.next ? "next" : ""}`}>
                  <span className="no">{s.title.match(/^(\d)/)?.[1] ?? "•"}</span>
                  <div><strong>{s.title.replace(/^\d\.\s*/, "")}</strong> <Badge kind={STEP[s.status]?.kind ?? "na"}>{STEP[s.status]?.label ?? s.status}</Badge>{s.next && <Badge kind="accent">consigliato ora</Badge>}<div className="dim sm" style={{ marginTop: 3 }}>{s.detail}</div></div>
                  <div>{s.in_app_action && <Btn small onClick={() => doStep(s)}>{s.in_app_action === "open_riot_client" ? "Apri Riot Client" : "Pulisci log vecchi…"}</Btn>}</div>
                </div>
              ))}
            </div>
            <p className="faint sm" style={{ marginTop: 10 }}>TARDIS PC non cancella mai configurazioni, account, dati personali o impostazioni di gioco, e non disinstalla il gioco.</p>
          </Card>

          <div className="grid g2">
            <Card title="Installazione">
              <Kv k="Cartella"><span className="mono">{r.install_dir}</span></Kv>
              <Kv k="Gioco">{r.game_exe ? <Badge kind="ok">trovato</Badge> : <Badge kind="warn">non trovato</Badge>}</Kv>
              <Kv k="Riot Client">{r.client_exe ? <Badge kind="ok">trovato</Badge> : <Badge kind="na">non trovato</Badge>}</Kv>
              <Kv k="In esecuzione ora">{an.data.running ? <Badge kind="info">sì</Badge> : "No"}</Kv>
              <Kv k="Processi Riot">{an.data.processes.running.length ? an.data.processes.running.map(([n, c]) => `${n}${c > 1 ? ` ×${c}` : ""}`).join(", ") : "nessuno"}</Kv>
              {an.data.processes.notes.map((n, i) => <p key={i} className="dim sm">{n}</p>)}
            </Card>
            <Card title="Impostazioni grafiche rilevate" subtitle="Sola lettura: non vengono mai modificate.">
              <Kv k="Risoluzione">{r.settings.width && r.settings.height ? `${r.settings.width}×${r.settings.height}` : <Na />}</Kv>
              <Kv k="Modalità finestra">{r.settings.window_mode_label ?? <Na />}</Kv>
              <Kv k="Sincronizzazione verticale">{r.settings.vsync == null ? <Na /> : r.settings.vsync ? "Attiva" : "Disattiva"}</Kv>
              <Kv k="Limite FPS (valore grezzo)">{r.settings.frame_cap_raw ?? <Na />}</Kv>
              <Kv k="File letti">{r.settings.sources_found.length ? r.settings.sources_found.join(", ") : <Na why="nessun file di impostazioni trovato" />}</Kv>
              {r.settings.parse_errors.length > 0 && <Notice kind="warn" title="Problemi di lettura">{r.settings.parse_errors.join("; ")}</Notice>}
            </Card>
            <Card title="Verifica dei file" subtitle={`${r.integrity.checked} file controllati`}>
              {r.integrity.problems.length === 0 && r.integrity.missing_key_files.length === 0 ? <p><Badge kind="ok">Nessun problema evidente</Badge></p> : <Notice kind="warn" title="Possibili file danneggiati"><ul className="mini-list">{[...r.integrity.missing_key_files.map((x) => `Mancante: ${x}`), ...r.integrity.problems].slice(0, 8).map((p, i) => <li key={i} className="mono">{p}</li>)}</ul></Notice>}
              <p className="dim sm">{r.integrity.note}</p>
            </Card>
            <Card title="Log del gioco" subtitle={`${r.log_files_scanned} file analizzati · ${bytes(r.logs_size_bytes)} totali, ${bytes(r.old_logs_bytes)} più vecchi di 14 giorni`}>
              {r.log_findings.length === 0 ? <p className="dim">Nessuno dei segnali noti è presente nei log.</p> : <table className="t"><thead><tr><th>Segnale</th><th className="num">Volte</th></tr></thead><tbody>{r.log_findings.map((f) => <tr key={f.id}><td>{f.meaning}<div className="faint sm mono" title={f.file}>{f.sample}</div></td><td className="num">{f.count}</td></tr>)}</tbody></table>}
              <p className="dim sm" style={{ marginTop: 6 }}>I log sono indizi, non prove: un messaggio può comparire anche in installazioni sane.</p>
            </Card>
          </div>
        </>
      )}

      <Card title="Partite registrate" flush>
        {lolSessions.length === 0 ? <div className="card-body"><Empty title="Nessuna partita registrata">Registra una partita per ottenere una diagnosi basata su misure.</Empty></div> : (
          <table className="t"><thead><tr><th>Quando</th><th className="num">Durata</th><th className="num">FPS medi</th><th className="num">1% low</th><th className="num">Cali</th><th /></tr></thead>
            <tbody>{lolSessions.map((s) => <tr key={s.id}><td>{dateTime(s.started_ms)}</td><td className="num">{duration(s.summary.duration_s)}</td><td className="num">{s.summary.avg_fps != null ? num(s.summary.avg_fps, 0) : "—"}</td><td className="num">{s.summary.low1_fps != null ? num(s.summary.low1_fps, 0) : "—"}</td><td className="num">{s.summary.fps_available ? s.summary.drops.length : "—"}</td><td className="num"><Btn small onClick={() => openSession(s.id)}>Apri diagnosi</Btn></td></tr>)}</tbody></table>
        )}
      </Card>

      {view && <Modal title="Partita di League of Legends" wide onClose={() => setView(null)}><SessionView s={view.s} d={null} />{view.d && <div style={{ marginTop: 14 }}><DiagnosisView d={view.d} /></div>}</Modal>}
      {confirmLogs && (
        <Modal title="Eliminare i log più vecchi di 14 giorni?" onClose={() => setConfirmLogs(false)} footer={<><Btn onClick={() => setConfirmLogs(false)}>Annulla</Btn><Btn variant="danger" busy={busy === "logs"} onClick={() => run("logs", async () => { const x = await call<{ deleted_files: number; freed_bytes: number }>("lol_clean_logs", { confirmed: true }); setConfirmLogs(false); await an.reload(); return x; }, (x) => `Eliminati ${x.deleted_files} log (${bytes(x.freed_bytes)}).`)}>Elimina i log vecchi</Btn></>}>
          <p>Verranno eliminati solo i file di log di League of Legends più vecchi di 14 giorni ({bytes(r.old_logs_bytes)}). Non si possono recuperare, ma sono solo registrazioni diagnostiche.</p>
          <p className="dim sm">Non vengono toccati configurazioni, account, impostazioni di gioco o file personali. Il gioco non deve essere in esecuzione.</p>
        </Modal>
      )}
    </div>
  );
}
