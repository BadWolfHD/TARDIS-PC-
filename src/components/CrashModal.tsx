import { useCallback, useEffect, useState } from "react";
import { call } from "../lib/api";
import { dateTime, bytes } from "../lib/format";
import { parseDone, serializeDone, sinceLastStep } from "../lib/crashfix";
import { errText, useAction, useApp } from "../lib/store";
import { SOL_KIND } from "../lib/verdict";
import { PowerPlanPanel, SfcPanel, WinUpdatePanel } from "./FixPanels";
import type { CrashReport, FixStep } from "../lib/types";
import { Badge, Btn, ErrorBox, Loading, Modal, Notice, Tabs } from "./ui";


type Tab = "fix" | "what";

/** Arresti anomali: i passi per risolvere (dal più semplice) e il dettaglio di cosa è successo. */
export function CrashModal({ onClose }: { onClose: () => void }) {
  const { info, toast } = useApp();
  const [r, setR] = useState<CrashReport | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [done, setDone] = useState<Record<string, number>>({});
  const [tab, setTab] = useState<Tab>("fix");
  const { busy, run } = useAction();
  const load = () => { setErr(null); call<CrashReport>("crashes_scan", { days: 90 }).then(setR).catch((e) => setErr(e instanceof Error ? e.message : String(e))); };
  useEffect(load, []);
  useEffect(() => { call<Record<string, string>>("settings_get", {}).then((s) => setDone(parseDone(s.crashfix_done))).catch(() => undefined); }, []);

  const [open, setOpen] = useState<Record<string, boolean>>({});
  // Un passo aperto alla volta: di base il primo non ancora fatto; chi legge può aprirne un altro o chiudere tutto ("none").
  const [cur, setCur] = useState<string | null>(null);
  // Un intervento riuscito segna da solo il passo come fatto (solo se non lo era già): il conteggio parte da lì.
  const autoMark = useCallback(async (id: string) => {
    const next = { ...done, [id]: Date.now() };
    setCur(id); // il passo resta aperto: l'esito dell'intervento si legge lì sotto
    await call("settings_set", { key: "crashfix_done", value: serializeDone(next) }).then(() => setDone(next)).catch((e) => toast(`Passo non segnato come fatto: ${errText(e)}`, "err"));
  }, [done, toast]);
  const mark = (id: string) => run(`done:${id}`, async () => {
    const next = { ...done };
    const marking = !next[id];
    if (next[id]) delete next[id]; else next[id] = Date.now();
    await call("settings_set", { key: "crashfix_done", value: serializeDone(next) });
    setDone(next);
    if (marking) setCur(null); // passa da solo al primo passo non ancora fatto
  });
  const act = (s: FixStep) => {
    const a = s.action;
    if (!a) return null;
    if (a.kind === "winupdate" || a.kind === "sfc" || a.kind === "power_plan") {
      return <Btn small variant={open[s.id] ? "ghost" : "primary"} onClick={() => { setOpen({ ...open, [s.id]: !open[s.id] }); setCur(s.id); }} aria-expanded={!!open[s.id]}>{open[s.id] ? "Nascondi" : a.label}</Btn>;
    }
    if (a.kind === "route") return <a className="btn primary sm" href={a.target} onClick={onClose}>{a.label}</a>;
    if (a.kind === "setting") return <Btn small variant="primary" busy={busy === `a:${s.id}`} onClick={() => void run(`a:${s.id}`, () => call("open_windows_setting", { id: a.target }), "Si è aperto lo strumento di Windows.")}>{a.label}</Btn>;
    return <Btn small variant="primary" busy={busy === `a:${s.id}`} onClick={() => void run(`a:${s.id}`, () => call("restart_elevated", {}), "Conferma la richiesta di Windows, poi riapri qui la guida.")}>{a.label}</Btn>;
  };
  const since = r ? sinceLastStep(r, done, Date.now()) : null;
  const plan = r?.plan;
  const curId = cur === "none" ? null : (cur ?? plan?.steps.find((x) => !done[x.id])?.id ?? null);
  const doneCount = plan ? plan.steps.filter((x) => done[x.id]).length : 0;
  const anyEvents = !!r && r.bugchecks.length + r.power_losses.length + r.display_resets.length > 0;

  return (
    <Modal title="Arresti anomali" wide onClose={onClose} footer={<><Btn onClick={() => run("again", async () => load())} busy={busy === "again"}>Rileggi</Btn><Btn variant="primary" onClick={onClose}>Chiudi</Btn></>}>
      {err ? <ErrorBox error={err} onRetry={load} /> : !r ? <Loading label="Leggo il registro eventi di Windows (ultimi 90 giorni)…" /> : (
        <div style={{ display: "grid", gap: 12 }}>
          <Notice kind={anyEvents ? "warn" : "ok"} title="Riepilogo">{r.summary}</Notice>
          <Tabs<Tab> value={tab} onChange={setTab} tabs={[{ id: "fix", label: "Come risolvere" }, { id: "what", label: "Cosa è successo" }]} />

          {tab === "fix" && (
            <div className="cfix">
              {!plan || plan.steps.length === 0 ? <p className="dim">{plan?.caveat ?? "Nessun passo da proporre."}</p> : (
                <>
                  {plan.suspects.length > 0 && (
                    <div>
                      <strong>Cosa indicano i tuoi dati</strong>
                      <div className="row" style={{ flexWrap: "wrap", gap: 6, marginTop: 6 }}>
                        {plan.suspects.map((s) => <Badge key={s.area} kind="info">{s.area}: {s.count}</Badge>)}
                      </div>
                      <p className="faint sm">Un codice può puntare a più aree: sono indizi, non una diagnosi.</p>
                    </div>
                  )}
                  <p className="dim sm">{plan.caveat}</p>
                  <p className="faint sm" aria-live="polite">{doneCount === 0 ? `${plan.steps.length} passi, dal più semplice. Se ne apre uno alla volta.` : `${doneCount} di ${plan.steps.length} passi segnati come fatti.`}</p>
                  <ol className="plain cfix-list">
                    {plan.steps.map((s, i) => {
                      const d = done[s.id];
                      const isOpen = s.id === curId;
                      return (
                        <li key={s.id} className={`cfix-step ${d ? "done" : ""} ${isOpen ? "open" : ""}`}>
                          <span className="cfix-n" aria-hidden>{d ? "✓" : i + 1}</span>
                          <div className="cfix-body">
                            <button type="button" className="cfix-head" aria-expanded={isOpen} aria-controls={`cfix-${s.id}`} onClick={() => setCur(isOpen ? "none" : s.id)}>
                              <strong>{s.title}</strong><span className={`sol-tag ${s.kind}`}>{SOL_KIND[s.kind]}</span>
                              <span className="faint sm cfix-state">{d ? `Fatto il ${dateTime(d)}` : `Passo ${i + 1} di ${plan.steps.length}`}</span>
                              <span className="cfix-chev" aria-hidden>{isOpen ? "▴" : "▾"}</span>
                            </button>
                            {isOpen && <div className="cfix-open" id={`cfix-${s.id}`}>
                            <p className="dim sm">{s.why}</p>
                            <ul className="sm cfix-how">{s.how.map((h, k) => <li key={k}>{h}</li>)}</ul>
                            {s.caution && <p className="faint sm">{s.caution}</p>}
                            <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
                              {act(s)}
                              <Btn small busy={busy === `done:${s.id}`} onClick={() => void mark(s.id)}>{d ? `Fatto il ${dateTime(d)} · annulla` : "L'ho fatto"}</Btn>
                            </div>
                            {open[s.id] && s.action?.kind === "winupdate" && <WinUpdatePanel onDone={() => void autoMark(s.id)} />}
                            {open[s.id] && s.action?.kind === "sfc" && <SfcPanel onDone={() => void autoMark(s.id)} />}
                            {open[s.id] && s.action?.kind === "power_plan" && <PowerPlanPanel target={s.action.target} onDone={() => void autoMark(s.id)} />}
                            </div>}
                          </div>
                        </li>
                      );
                    })}
                  </ol>
                  {since && (
                    <Notice kind={since.state === "again" ? "warn" : since.state === "quiet" ? "ok" : "info"} title={`Da quando hai segnato l'ultimo passo (${dateTime(since.since)})`}>
                      {since.count === 0 ? "Nessun arresto registrato" : `${since.count} ${since.count === 1 ? "arresto registrato" : "arresti registrati"}`} in {since.days === 0 ? "meno di un giorno" : since.days === 1 ? "1 giorno" : `${since.days} giorni`}.{" "}
                      {since.state === "early" && "È presto per dire se è servito: servono almeno una o due settimane di uso normale."}
                      {since.state === "quiet" && "È un buon segno, ma non prova che il problema sia risolto: un PC che si riavvia di rado può restare stabile per caso."}
                      {since.state === "again" && "Gli arresti sono continuati: passa al passo successivo."}
                    </Notice>
                  )}
                </>
              )}
            </div>
          )}

          {tab === "what" && (
            <>
              {r.bugchecks.length > 0 && (
                <div>
                  <strong>Schermate blu (BSOD)</strong>
                  <table className="t"><thead><tr><th>Quando</th><th>Codice</th><th>Significato</th></tr></thead>
                    <tbody>{r.bugchecks.map((b, i) => (
                      <tr key={i}><td>{dateTime(b.ms)}</td><td className="mono">{b.code}{b.name && <div className="faint sm">{b.name}</div>}</td><td>{b.meaning || <span className="dim">Codice non in elenco: cercalo su Microsoft.</span>}{b.area && <div><Badge kind="info">area probabile: {b.area}</Badge></div>}</td></tr>
                    ))}</tbody></table>
                </div>
              )}
              {r.power_losses.length > 0 && <div><strong>Riavvii senza schermata blu ({r.power_losses.length})</strong><p className="dim sm" style={{ margin: "4px 0" }}>Il PC si è spento o riavviato di colpo: alimentazione, blocco totale o reset forzato. Date: {r.power_losses.slice(0, 8).map((m) => dateTime(m)).join(" · ")}{r.power_losses.length > 8 ? " …" : ""}</p></div>}
              {r.display_resets.length > 0 && <div><strong>Reset del driver video ({r.display_resets.length})</strong><p className="dim sm" style={{ margin: "4px 0" }}>Il driver della scheda video ha smesso di rispondere ed è stato riavviato da Windows. Date: {r.display_resets.slice(0, 8).map((m) => dateTime(m)).join(" · ")}{r.display_resets.length > 8 ? " …" : ""}</p></div>}
              {r.minidumps.length > 0 && <div><strong>File di dump salvati da Windows</strong><ul className="mini-list">{r.minidumps.slice(0, 10).map((d) => <li key={d.name} className="mono">{d.name} · {bytes(d.size)}{d.ms ? ` · ${dateTime(d.ms)}` : ""}</li>)}</ul></div>}
              <p className="dim sm">{r.note}</p>
              {r.errors.length > 0 && <p className="faint sm">Letture non riuscite: {r.errors.map(([k, v]) => `${k} (${v})`).join("; ")}</p>}
              {!info?.is_admin && <p className="faint sm">Cobalto non è avviato come amministratore: alcune letture (dump, errori hardware) possono mancare.</p>}
            </>
          )}
        </div>
      )}
    </Modal>
  );
}
