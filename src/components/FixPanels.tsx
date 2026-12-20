import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../lib/api";
import { ago, dateTime } from "../lib/format";
import { useAction, useApp } from "../lib/store";
import type { ApplyOutcome, InstallOutcome, InstallState, IntegrityState, ScanOutput, UpdateScan } from "../lib/types";
import { isFirmware } from "../lib/updates";
import { RestoreOption } from "./RestorePoint";
import { Badge, Btn, Notice } from "./ui";

/** Interventi che la guida «Come risolvere» esegue da sé. Ogni pannello legge e basta finché non premi un pulsante, e ogni modifica chiede prima conferma. */

const mins = (since: number) => { const m = Math.max(0, Math.floor((Date.now() - since) / 60000)); return m < 1 ? "meno di un minuto" : m === 1 ? "1 minuto" : `${m} minuti`; };

function NeedAdmin() {
  const { busy, run } = useAction();
  return (
    <Notice kind="warn" title="Serve l'avvio come amministratore">
      Windows permette questo intervento solo agli amministratori.{" "}
      <Btn small busy={busy === "elev"} onClick={() => void run("elev", () => call("restart_elevated", {}), "Conferma la richiesta di Windows, poi riapri qui la guida.")}>Riavvia come amministratore</Btn>
    </Notice>
  );
}

/** Rilegge `fn` ogni 4 secondi finché `active` è vero: nessuna percentuale inventata, solo «in corso» o «finito». */
function usePoll(active: boolean, fn: () => void) {
  useEffect(() => {
    if (!active) return;
    const t = setInterval(fn, 4000);
    return () => clearInterval(t);
  }, [active, fn]);
}

const ITEM_LABEL = { ok: "Installato", partial: "Installato con errori", failed: "Non riuscito", aborted: "Interrotto", unknown: "Esito non chiaro" } as const;
const ITEM_KIND = { ok: "ok", partial: "warn", failed: "crit", aborted: "warn", unknown: "na" } as const;

function Confirm({ title, children, confirmLabel, busy, onConfirm, onCancel }: { title: string; children: React.ReactNode; confirmLabel: string; busy: boolean; onConfirm: () => void; onCancel: () => void }) {
  return (
    <div className="cfix-confirm" role="group" aria-label={title}>
      <strong>{title}</strong>
      {children}
      <div className="row" style={{ gap: 8 }}>
        <Btn small variant="primary" busy={busy} onClick={onConfirm}>{confirmLabel}</Btn>
        <Btn small onClick={onCancel}>Annulla</Btn>
      </div>
    </div>
  );
}

/** Aggiornamenti di Windows Update: cerca (su clic), mostra l'elenco, installa solo quelli spuntati. */
export function WinUpdatePanel({ onDone }: { onDone: () => void }) {
  const { info } = useApp();
  const { busy, run } = useAction();
  const [scan, setScan] = useState<UpdateScan | null>(null);
  const [sel, setSel] = useState<Record<string, boolean>>({});
  const [st, setSt] = useState<InstallState | null>(null);
  const [ask, setAsk] = useState(false);
  const [rp, setRp] = useState(false);
  const startedHere = useRef(false);
  const readState = useCallback(() => { call<InstallState>("updates_install_get", {}).then(setSt).catch(() => undefined); }, []);
  const pick = (s: UpdateScan | null) => {
    setScan(s);
    // Si preselezionano solo gli aggiornamenti di Windows; i driver li spunta chi vuole provarli.
    setSel(Object.fromEntries((s?.items ?? []).filter((i) => i.id).map((i) => [i.id, i.kind !== "driver" && !isFirmware(i.title, i.categories)])));
  };
  useEffect(() => { call<UpdateScan | null>("updates_get", {}).then(pick).catch(() => undefined); readState(); }, [readState]);
  const running = st?.running_since_ms != null;
  usePoll(running, readState);
  useEffect(() => {
    if (startedHere.current && st && st.running_since_ms == null && st.last) {
      startedHere.current = false;
      const installed = st.last.items.filter((i) => i.state === "ok").map((i) => i.id);
      // Quelli appena installati non sono più «in sospeso»: tolti dall'elenco (la ricerca successiva dirà com'è davvero).
      if (installed.length > 0) setScan((cur) => (cur ? { ...cur, items: cur.items.filter((i) => !installed.includes(i.id.toLowerCase())) } : cur));
      if (installed.length > 0) onDone();
    }
  }, [st, onDone]);
  const items = (scan?.items ?? []).filter((i) => i.id);
  const chosen = items.filter((i) => sel[i.id] && !isFirmware(i.title, i.categories));
  const search = () => run("search", async () => { pick(await call<UpdateScan>("updates_check", {})); }, "Ricerca completata.");
  const install = () => run("install", async () => {
    await call("updates_install", { ids: chosen.map((i) => i.id), confirmed: true, restore_point: rp });
    startedHere.current = true;
    setAsk(false);
    readState();
  }, "Installazione avviata: puoi usare il PC, il risultato resta qui.");
  if (!info?.is_windows) return <p className="faint sm">Disponibile solo su Windows.</p>;
  const last = st?.last;
  return (
    <div className="cfix-panel">
      {!info.is_admin && <NeedAdmin />}
      {running ? (
        <p className="chk-run" role="status"><span className="spinner" aria-hidden /> Windows sta scaricando e installando da {mins(st!.running_since_ms!)}. Non spegnere il PC; puoi usarlo o chiudere questa finestra.</p>
      ) : (
        <>
          <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
            <Btn small variant="primary" busy={busy === "search"} onClick={() => void search()} title="Contatta Windows Update (Microsoft) adesso. Non scarica nulla.">{scan ? "Cerca di nuovo" : "Cerca aggiornamenti"}</Btn>
            {scan && <span className="faint sm">Ultima ricerca {ago(scan.scanned_ms)}</span>}
            <a className="btn ghost sm" href="#/updates">Pagina Aggiornamenti</a>
          </div>
          {scan?.error && <Notice kind="warn" title="La ricerca non è riuscita">{scan.error}</Notice>}
          {scan && !scan.error && items.length === 0 && <p className="dim sm">Windows Update non segnala aggiornamenti in sospeso.</p>}
          {items.length > 0 && (
            <>
              <ul className="plain cfix-upd">
                {items.map((i) => (
                  <li key={i.id}>
                    <label className="switch" style={isFirmware(i.title, i.categories) ? { opacity: 0.7 } : undefined}>
                      <input type="checkbox" checked={!!sel[i.id] && !isFirmware(i.title, i.categories)} disabled={isFirmware(i.title, i.categories)} onChange={(e) => setSel({ ...sel, [i.id]: e.target.checked })} />
                      <span>
                        <strong>{i.title}</strong>
                        <br /><span className="dim sm">{isFirmware(i.title, i.categories) ? "Firmware o BIOS: Cobalto non lo installa mai, si fa a mano dal sito del produttore" : i.kind === "driver" ? `Driver${i.driver_manufacturer ? ` · ${i.driver_manufacturer}` : ""}` : "Aggiornamento di Windows"}{i.kb ? ` · ${i.kb}` : ""}{i.reboot ? " · serve un riavvio" : ""}</span>
                      </span>
                    </label>
                  </li>
                ))}
              </ul>
              {!ask && <div><Btn small variant="primary" disabled={chosen.length === 0 || !info.is_admin || st?.busy_with_other} onClick={() => setAsk(true)} title={st?.busy_with_other ? "C'è già un altro lavoro in corso" : undefined}>{`Installa ${chosen.length === 1 ? "1 aggiornamento" : `${chosen.length} aggiornamenti`}…`}</Btn></div>}
              {ask && (
                <Confirm title={`Installare ${chosen.length === 1 ? "1 aggiornamento" : `${chosen.length} aggiornamenti`}?`} confirmLabel="Installa" busy={busy === "install"} onConfirm={() => void install()} onCancel={() => setAsk(false)}>
                  <ul className="plain sm" style={{ listStyle: "disc", paddingLeft: 18 }}>
                    <li>Cobalto chiede a Windows Update (Microsoft) di scaricare e installare solo quelli spuntati. Non usa nessun altro sito.</li>
                    <li>Non riavvia il PC: se serve, te lo dice e scegli tu quando.</li>
                    <li>Può durare da pochi minuti a mezz'ora. Non spegnere il PC.</li>
                    <li>Un driver aggiornato può cambiare il comportamento di una periferica: se ci sono problemi puoi tornare indietro da Gestione dispositivi.</li>
                  </ul>
                  <RestoreOption checked={rp} onChange={setRp} />
                </Confirm>
              )}
            </>
          )}
        </>
      )}
      {last && !running && <InstallResult o={last} />}
    </div>
  );
}

function InstallResult({ o }: { o: InstallOutcome }) {
  return (
    <div className="chk-res">
      <strong>{o.headline}</strong>
      {o.advice && <p className="sm">{o.advice}</p>}
      {o.items.length > 0 && <ul className="plain sm cfix-upd">{o.items.map((i) => <li key={i.id}><Badge kind={ITEM_KIND[i.state]}>{ITEM_LABEL[i.state]}</Badge> {i.title}</li>)}</ul>}
      {o.windows_text && <details className="chk-text"><summary>Messaggio di Windows</summary><pre>{o.windows_text}</pre></details>}
      {o.finished_ms && <span className="faint sm">Finito {ago(o.finished_ms)} ({dateTime(o.finished_ms)})</span>}
    </div>
  );
}

/** File di sistema: controllo SFC (sola lettura) e, solo se Windows trova qualcosa, riparazione con conferma. */
export function SfcPanel({ onDone }: { onDone: () => void }) {
  const { info } = useApp();
  const { busy, run } = useAction();
  const [st, setSt] = useState<IntegrityState | null>(null);
  const [ask, setAsk] = useState(false);
  const [rp, setRp] = useState(false);
  const repairStarted = useRef(false);
  const read = useCallback(() => { call<IntegrityState>("integrity_get", {}).then(setSt).catch(() => undefined); }, []);
  useEffect(read, [read]);
  const anyRunning = st?.ops.some((o) => o.running_since_ms != null) ?? false;
  usePoll(anyRunning, read);
  const sfc = st?.ops.find((o) => o.id === "sfc");
  const fix = st?.ops.find((o) => o.id === "sfc_repair");
  useEffect(() => {
    if (repairStarted.current && fix && fix.running_since_ms == null && fix.last && fix.last.state !== "error" && fix.last.state !== "need_admin") { repairStarted.current = false; onDone(); }
  }, [fix, onDone]);
  if (!info?.is_windows) return <p className="faint sm">Disponibile solo su Windows.</p>;
  if (!st) return <p className="faint sm">Leggo lo stato…</p>;
  const canStart = st.available && st.is_admin && !anyRunning;
  const runningOp = st.ops.find((o) => o.running_since_ms != null);
  return (
    <div className="cfix-panel">
      {!st.is_admin && <NeedAdmin />}
      {runningOp ? (
        <p className="chk-run" role="status"><span className="spinner" aria-hidden /> «{runningOp.title}» in corso da {mins(runningOp.running_since_ms!)}. Dura {runningOp.how_long}: puoi usare il PC o chiudere questa finestra, il risultato resta qui.</p>
      ) : (
        <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
          <Btn small variant="primary" disabled={!canStart} busy={busy === "sfc"} onClick={() => void run("sfc", async () => { await call("integrity_start", { op: "sfc" }); read(); })}>{sfc?.last ? "Ripeti il controllo" : "Controlla i file di sistema"}</Btn>
          {sfc?.last?.repair && !ask && <Btn small disabled={!canStart} onClick={() => setAsk(true)}>Ripara…</Btn>}
          <a className="btn ghost sm" href="#/integrity">Altri controlli</a>
        </div>
      )}
      {!runningOp && sfc?.last && (
        <div className="chk-res">
          <strong>{sfc.last.headline}</strong>
          {sfc.last.advice && <p className="sm">{sfc.last.advice}</p>}
          {sfc.last.windows_text && <details className="chk-text"><summary>Messaggio di Windows</summary><pre>{sfc.last.windows_text}</pre></details>}
          <span className="faint sm">Controllato {ago(sfc.last.finished_ms)}</span>
        </div>
      )}
      {ask && fix && (
        <Confirm title="Riparare i file di sistema?" confirmLabel="Avvia la riparazione" busy={busy === "fix"} onCancel={() => setAsk(false)}
          onConfirm={() => void run("fix", async () => { await call("integrity_start", { op: "sfc_repair", confirmed: true, restore_point: rp }); repairStarted.current = true; setAsk(false); read(); }, "Riparazione avviata.")}>
          <p className="sm">{fix.blurb} Dura {fix.how_long}.</p>
          <ul className="plain sm" style={{ listStyle: "disc", paddingLeft: 18 }}>
            <li>È un'operazione di Windows: Cobalto la avvia e ti mostra il suo messaggio.</li>
            <li>Non spegnere il PC e non chiudere Cobalto finché non finisce.</li>
            <li>Se puoi, prima fai una copia dei dati importanti.</li>
          </ul>
          <RestoreOption checked={rp} onChange={setRp} />
        </Confirm>
      )}
      {!runningOp && fix?.last && (
        <div className="chk-res">
          <strong>Riparazione: {fix.last.headline}</strong>
          {fix.last.advice && <p className="sm">{fix.last.advice}</p>}
          {fix.last.windows_text && <details className="chk-text"><summary>Messaggio di Windows</summary><pre>{fix.last.windows_text}</pre></details>}
        </div>
      )}
    </div>
  );
}

/** Piano «Prestazioni elevate»: lo propone solo se l'Ottimizzazione lo proporrebbe, e tiene il ritorno al piano di prima. */
export function PowerPlanPanel({ target, onDone }: { target: string; onDone: () => void }) {
  const { info } = useApp();
  const { busy, run } = useAction();
  const [scan, setScan] = useState<ScanOutput | null>(null);
  const [ask, setAsk] = useState(false);
  const [out, setOut] = useState<ApplyOutcome | null>(null);
  const [back, setBack] = useState<string | null>(null);
  useEffect(() => { call<ScanOutput>("optimizer_scan", {}).then(setScan).catch(() => undefined); }, []);
  if (!info?.is_windows) return <p className="faint sm">Disponibile solo su Windows.</p>;
  const act = scan?.actions.find((x) => x.id === "power_plan" && x.target === target && x.state === "applicable");
  return (
    <div className="cfix-panel">
      {!scan && <p className="faint sm">Leggo il piano attuale…</p>}
      {scan && !act && !out && <p className="dim sm">Cobalto non lo propone su questo PC adesso (portatile, piano già attivo o non presente in Windows).</p>}
      {act && !out && !ask && <div><Btn small variant="primary" onClick={() => setAsk(true)}>{act.title}…</Btn></div>}
      {act && ask && !out && (
        <Confirm title={act.title} confirmLabel="Applica" busy={busy === "apply"} onCancel={() => setAsk(false)}
          onConfirm={() => void run("apply", async () => { const r = await call<ApplyOutcome>("optimizer_apply", { action_id: act.id, target: act.target, confirmed: true }); setOut(r); setBack(r.backup_id); setAsk(false); if (r.ok) onDone(); })}>
          <ul className="plain sm" style={{ listStyle: "disc", paddingLeft: 18 }}>
            <li>{act.changes}</li>
            <li>{act.risks}</li>
            <li>{act.restore}</li>
          </ul>
        </Confirm>
      )}
      {out && (
        <div className="chk-res">
          <strong>{out.message}</strong>
          {back && <div><Btn small busy={busy === "undo"} onClick={() => void run("undo", async () => { const r = await call<ApplyOutcome>("optimizer_restore", { backup_id: back }); setBack(null); setOut(r); }, "Piano di prima ripristinato.")}>Torna al piano di prima</Btn></div>}
          <span className="faint sm">Usa il PC qualche giorno e guarda se gli arresti continuano.</span>
        </div>
      )}
    </div>
  );
}
