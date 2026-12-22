import { useEffect, useState } from "react";
import { CountUp, DoneBurst } from "../components/DoneBurst";
import { VoiceLine } from "../components/PageVoice";
import { RestoreOption } from "../components/RestorePoint";
import { Badge, Btn, Card, Empty, ErrorBox, Loading, Modal, Notice } from "../components/ui";
import { call } from "../lib/api";
import { bytes } from "../lib/format";
import { cleanVoice } from "../lib/pageVoice";
import { useAction, useApp, useCall } from "../lib/store";
import type { CleanEntry, CleanGame, CleanGameScan, CleanRun, CleanScan } from "../lib/types";

const GROUPS: Record<string, string> = { windows: "Windows", browser: "Browser (solo cache: mai password, cookie o cronologia)", gpu: "Cache della scheda video", launcher: "Launcher e app", game: "Questo gioco" };
const GROUP_ORDER = ["windows", "browser", "gpu", "launcher", "game"];

const sizeText = (e: CleanEntry): string => (e.bytes == null ? "non stimabile" : e.bytes === 0 ? "niente da pulire" : `${e.truncated ? "oltre " : ""}${bytes(e.bytes)}`);

/** Elenco con caselle: dimensioni reali, solo le voci sicure preselezionate, conferma esplicita prima di eliminare. */
function Checklist({ entries, isAdmin, canRestore, run, onDone, blocked }: { entries: CleanEntry[]; isAdmin: boolean; canRestore: boolean; run: (ids: string[], restore: boolean) => Promise<CleanRun>; onDone: () => void; blocked?: string | null }) {
  const usable = (e: CleanEntry) => e.available && !(e.needs_admin && !isAdmin) && (e.bytes == null || e.bytes > 0);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [restore, setRestore] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [done, setDone] = useState<CleanRun | null>(null);
  const { busy, run: act } = useAction();
  useEffect(() => setSel(new Set(entries.filter((e) => e.selected && usable(e)).map((e) => e.id))), [entries, isAdmin]); // eslint-disable-line react-hooks/exhaustive-deps

  const chosen = entries.filter((e) => sel.has(e.id));
  const total = chosen.reduce((s, e) => s + (e.bytes ?? 0), 0);
  const unknown = chosen.some((e) => e.bytes == null);
  const cautions = chosen.filter((e) => e.caution);
  const toggle = (id: string) => setSel((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  const groups = GROUP_ORDER.filter((g) => entries.some((e) => e.group === g));
  const voice = cleanVoice({ usable: entries.filter(usable).length, count: chosen.length, total, size: bytes(total), unknown, blocked: !!blocked });

  const go = () =>
    act("clean", async () => {
      const r = await run(chosen.map((e) => e.id), restore);
      setConfirm(false);
      setDone(r);
      onDone();
    });

  return (
    <>
      <VoiceLine voice={voice} action={voice.primary === "clean" ? { label: "Pulisci…", onClick: () => setConfirm(true) } : undefined} />
      {groups.map((g) => (
        <div key={g} style={{ marginBottom: 14 }}>
          <strong>{GROUPS[g] ?? g}</strong>
          <div style={{ display: "grid", gap: 2, marginTop: 6 }}>
            {entries.filter((e) => e.group === g).map((e) => {
              const off = !usable(e);
              const why = !e.available ? e.reason : e.needs_admin && !isAdmin ? "Serve avviare Cobalto come amministratore." : e.bytes === 0 ? "Niente da pulire." : "";
              return (
                <label key={e.id} className="switch" style={{ opacity: off ? 0.6 : 1, alignItems: "flex-start" }}>
                  <input type="checkbox" checked={sel.has(e.id)} disabled={off || !!blocked} onChange={() => toggle(e.id)} />
                  <span style={{ flex: 1 }}>
                    <span className="row" style={{ gap: 8 }}>
                      <strong>{e.label}</strong>
                      <Badge kind={e.bytes == null ? "na" : "info"}>{sizeText(e)}</Badge>
                      {e.needs_admin && <Badge kind="warn" title="Richiede l'avvio come amministratore">amministratore</Badge>}
                      {e.long_running && <Badge kind="na" title="Può richiedere alcuni minuti">lenta</Badge>}
                      {e.tier !== "A" && <Badge kind="warn" title="Non preselezionata: leggi l'avvertenza">scelta tua</Badge>}
                    </span>
                    <span className="dim sm">{e.note}</span>
                    {why && <span className="faint sm"> · {why}</span>}
                    {e.caution && <span className="sm" style={{ display: "block", color: "var(--warn)" }}>{e.caution}</span>}
                  </span>
                </label>
              );
            })}
          </div>
        </div>
      ))}
      {blocked && <Notice kind="warn" title="Per ora non si può pulire">{blocked}</Notice>}
      <div className="row" style={{ gap: 12, marginTop: 4 }}>
        <Btn variant="primary" disabled={chosen.length === 0 || !!blocked} onClick={() => setConfirm(true)}>Pulisci selezionati…</Btn>
        <span className="dim sm">{chosen.length === 0 ? "Seleziona almeno una voce." : `${chosen.length} ${chosen.length === 1 ? "voce" : "voci"} · circa ${bytes(total)}${unknown ? " + voci non stimabili" : ""}`}</span>
      </div>

      {confirm && (
        <Modal title="Confermi la pulizia?" wide onClose={() => setConfirm(false)} footer={<><Btn onClick={() => setConfirm(false)}>Annulla</Btn><Btn variant="danger" busy={busy === "clean"} onClick={go}>Elimina ora</Btn></>}>
          <Notice kind="warn" title="Operazione non annullabile">I file eliminati non passano dal Cestino. Cobalto non tocca documenti, immagini, download, salvataggi né impostazioni dei giochi, e salta i file in uso.</Notice>
          <ul className="mini-list">{chosen.map((e) => <li key={e.id}><strong>{e.label}</strong> <span className="dim sm">· {sizeText(e)}</span></li>)}</ul>
          {cautions.length > 0 && <Notice kind="info" title="Da sapere">{cautions.map((e) => <div key={e.id}><strong>{e.label}:</strong> {e.caution}</div>)}</Notice>}
          {chosen.some((e) => e.long_running) && <p className="dim sm">Una voce può richiedere alcuni minuti: lascia aperta la finestra.</p>}
          {canRestore && <RestoreOption checked={restore} onChange={setRestore} />}
        </Modal>
      )}
      {done && (
        <Modal title={done.failed === 0 ? "Pulizia completata" : "Pulizia terminata con problemi"} wide onClose={() => setDone(null)} footer={<Btn variant="primary" onClick={() => setDone(null)}>Chiudi</Btn>}>
          {done.failed === 0
            ? <DoneBurst title={<>Ho liberato <CountUp value={done.freed_bytes} fmt={(n) => bytes(n)} /></>}>Tutte le voci sono state completate.</DoneBurst>
            : <Notice kind="warn" title={`Spazio liberato: ${bytes(done.freed_bytes)}`}>{`${done.failed} ${done.failed === 1 ? "voce non è riuscita" : "voci non sono riuscite"}: dettagli sotto.`}</Notice>}
          {done.restore && <p className="dim sm">Punto di ripristino: {done.restore.message}</p>}
          <table className="t"><thead><tr><th>Voce</th><th>Esito</th><th className="num">Liberato</th></tr></thead>
            <tbody>{done.results.map((r) => (
              <tr key={r.id}><td>{r.label}{r.skipped_files > 0 && <div className="faint sm">{r.skipped_files} file in uso saltati</div>}{r.message && <div className="faint sm">{r.message}</div>}</td><td><Badge kind={r.ok ? "ok" : "crit"}>{r.ok ? "ok" : "non riuscita"}</Badge></td><td className="num">{bytes(r.freed_bytes)}</td></tr>
            ))}</tbody></table>
        </Modal>
      )}
    </>
  );
}

export function DeepClean() {
  const { info } = useApp();
  const scan = useCall<CleanScan>("clean_scan", {});
  const entries = scan.data?.entries ?? [];
  return (
    <>
      <Notice kind="info" fold title="Come funziona">Cobalto elenca solo cartelle che conosce e misura lo spazio reale. Sono preselezionate soltanto le voci sicure; le altre le scegli tu, leggendo l'avvertenza. Non elimina documenti, immagini, download, password, cookie né salvataggi dei giochi.</Notice>
      <Card title="Pulizia profonda di Windows" subtitle="Temporanei, rapporti di errore e cache." actions={<Btn onClick={scan.reload} busy={scan.loading}>Ricalcola</Btn>}>
        {scan.error && !scan.data ? <ErrorBox error={scan.error} onRetry={scan.reload} /> : !scan.data ? <Loading label="Misuro lo spazio recuperabile (può richiedere qualche secondo)…" /> : entries.length === 0 ? <Empty title="Nulla da pulire">{info?.is_windows ? "Non ho trovato cartelle da pulire." : "La pulizia di Windows è disponibile solo su Windows."}</Empty> : (
          <Checklist entries={entries} isAdmin={scan.data.is_admin} canRestore run={(ids, restore) => call<CleanRun>("clean_run", { ids, confirmed: true, restore_point: restore })} onDone={scan.reload} />
        )}
      </Card>
    </>
  );
}

/** Pulizia mirata di un solo gioco: solo log, rapporti di crash e cache (per Steam anche gli shader di quel gioco). */
export function GameCleanFor({ game }: { game: CleanGame }) {
  const [res, setRes] = useState<CleanGameScan | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const analyze = async () => {
    try {
      setErr(null);
      setRes(await call<CleanGameScan>("clean_game_scan", { game_id: game.id }));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };
  useEffect(() => {
    setRes(null);
    void analyze();
  }, [game.id]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <Card title={`Pulizia di ${game.name}`} subtitle="Log, crash e cache. Chiudi prima il gioco.">
      <Notice kind="info" fold title="Cosa non viene mai toccato">Salvataggi, configurazioni, mod, profili, screenshot e file del gioco. Cobalto cerca nella cartella del gioco solo log, rapporti di crash e cache e, per Steam, gli shader di quel gioco.</Notice>
      {err ? <ErrorBox error={err} onRetry={analyze} /> : !res ? <Loading label="Analizzo la cartella del gioco…" /> : (
        <Checklist entries={res.entries} isAdmin={false} canRestore={false} blocked={res.running ? `${game.name} risulta aperto (${res.running}). Chiudilo e ricalcola.` : null}
          run={(ids) => call<CleanRun>("clean_game_run", { game_id: game.id, ids, confirmed: true })} onDone={analyze} />
      )}
    </Card>
  );
}
