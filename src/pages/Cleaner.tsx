import { useEffect, useMemo, useState } from "react";
import { GameTune } from "../components/GameTune";
import { RestoreOption } from "../components/RestorePoint";
import { Badge, Btn, Card, Empty, ErrorBox, Loading, Modal, Notice, Tabs } from "../components/ui";
import { call } from "../lib/api";
import { bytes } from "../lib/format";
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

  const go = () =>
    act("clean", async () => {
      const r = await run(chosen.map((e) => e.id), restore);
      setConfirm(false);
      setDone(r);
      onDone();
    });

  return (
    <>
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
          <Notice kind={done.failed === 0 ? "ok" : "warn"} title={`Spazio liberato: ${bytes(done.freed_bytes)}`}>{done.failed > 0 ? `${done.failed} ${done.failed === 1 ? "voce non è riuscita" : "voci non sono riuscite"}: dettagli sotto.` : "Tutte le voci sono state completate."}</Notice>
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
      <Notice kind="info" title="Come funziona">Cobalto elenca solo cartelle che conosce e misura lo spazio reale. Sono preselezionate soltanto le voci sicure; le altre le scegli tu, leggendo l'avvertenza. Non elimina documenti, immagini, download, password, cookie né salvataggi dei giochi.</Notice>
      <Card title="Pulizia profonda di Windows" subtitle="File temporanei, rapporti di errore, cache di Windows Update e dei browser, cache delle schede video e dei launcher." actions={<Btn onClick={scan.reload} busy={scan.loading}>Ricalcola</Btn>}>
        {scan.error && !scan.data ? <ErrorBox error={scan.error} onRetry={scan.reload} /> : !scan.data ? <Loading label="Misuro lo spazio recuperabile (può richiedere qualche secondo)…" /> : entries.length === 0 ? <Empty title="Nulla da pulire">{info?.is_windows ? "Non ho trovato cartelle da pulire." : "La pulizia di Windows è disponibile solo su Windows."}</Empty> : (
          <Checklist entries={entries} isAdmin={scan.data.is_admin} canRestore run={(ids, restore) => call<CleanRun>("clean_run", { ids, confirmed: true, restore_point: restore })} onDone={scan.reload} />
        )}
      </Card>
    </>
  );
}

export function GameClean() {
  const games = useCall<CleanGame[]>("clean_games_list", {});
  const { info } = useApp();
  const { busy, run } = useAction();
  const [sel, setSel] = useState<string>("");
  const [mode, setMode] = useState<"clean" | "tune">("clean");
  const [res, setRes] = useState<CleanGameScan | null>(null);
  const [name, setName] = useState("");
  const [folder, setFolder] = useState("");
  const list = games.data ?? [];
  const cur = list.find((g) => g.id === sel) ?? null;

  /** `keep`: rilegge lo stesso gioco senza far sparire l'elenco (e la finestra con l'esito). */
  const analyze = (id: string, keep = false) => {
    setSel(id);
    if (!keep) setRes(null);
    return run("gscan", async () => setRes(await call<CleanGameScan>("clean_game_scan", { game_id: id })));
  };
  /** Sceglie il gioco; l'analisi della pulizia parte solo se è aperta la scheda «Pulizia». */
  const choose = (id: string) => {
    setSel(id);
    setRes(null);
    if (mode === "clean") void analyze(id);
  };
  const switchMode = (m: "clean" | "tune") => {
    setMode(m);
    if (m === "clean" && sel && !res) void analyze(sel);
  };
  const add = () =>
    run("gadd", async () => {
      const r = await call<{ id: string }>("user_game_add", { name, folder });
      setName("");
      setFolder("");
      await games.reload();
      choose(r.id);
    }, "Gioco aggiunto.");
  const remove = (g: CleanGame) =>
    run("grem", async () => {
      await call("user_game_remove", { id: g.id });
      if (sel === g.id) { setSel(""); setRes(null); }
      await games.reload();
    }, "Gioco tolto dall'elenco (i suoi file non sono stati toccati).");

  const detected = useMemo(() => list.filter((g) => !g.custom), [list]);
  const custom = useMemo(() => list.filter((g) => g.custom), [list]);
  const gameBtn = (g: CleanGame) => (
    <div key={g.id} className="row" style={{ gap: 6 }}>
      <button className={`chip ${sel === g.id ? "on" : ""}`} onClick={() => choose(g.id)} disabled={!g.usable} title={g.usable ? g.install_dir : "Cartella non accettabile o non trovata"}>{g.name}</button>
      {g.running && <Badge kind="warn" title="Il gioco è aperto">in esecuzione</Badge>}
      {g.custom && <button className="icon-btn" onClick={() => remove(g)} aria-label={`Togli ${g.name} dall'elenco`} title="Togli dall'elenco (non cancella file)">✕</button>}
    </div>
  );

  return (
    <>
      <Notice kind="info" title="Pulizia mirata, un gioco alla volta">Scegli un gioco: Cobalto cerca nella sua cartella solo log, rapporti di crash e cache, e (per Steam) gli shader di quel gioco. Salvataggi, configurazioni, mod, profili, screenshot e file del gioco non vengono mai toccati. Il gioco deve essere chiuso.</Notice>
      <Card title="I tuoi giochi" subtitle="Rilevati da Steam, Epic, GOG, EA e Ubisoft, più quelli che aggiungi tu.">
        {!games.data ? (games.error ? <ErrorBox error={games.error} onRetry={games.reload} /> : <Loading />) : (
          <div style={{ display: "grid", gap: 12 }}>
            {detected.length === 0 && custom.length === 0 && <p className="dim" style={{ margin: 0 }}>{info?.is_windows ? "Nessun gioco rilevato dai launcher: aggiungi la cartella di un gioco qui sotto." : "Il rilevamento dei giochi è disponibile solo su Windows, ma puoi aggiungere una cartella a mano."}</p>}
            {detected.length > 0 && <div><strong className="sm">Rilevati</strong><div className="row" style={{ marginTop: 6 }}>{detected.map(gameBtn)}</div></div>}
            {custom.length > 0 && <div><strong className="sm">Aggiunti da te</strong><div className="row" style={{ marginTop: 6 }}>{custom.map(gameBtn)}</div></div>}
            <div style={{ borderTop: "1px solid var(--border)", paddingTop: 12 }}>
              <strong className="sm">Aggiungi un gioco</strong>
              <div className="row" style={{ marginTop: 6 }}>
                <input type="text" value={name} onChange={(e) => setName(e.target.value)} placeholder="Nome (es. Valorant)" maxLength={60} style={{ width: 200 }} aria-label="Nome del gioco" />
                <input type="text" value={folder} onChange={(e) => setFolder(e.target.value)} placeholder="Cartella del gioco (es. D:\Giochi\NomeGioco)" className="mono" style={{ flex: 1, minWidth: 260 }} aria-label="Cartella del gioco" />
                <Btn variant="primary" onClick={add} busy={busy === "gadd"} disabled={!name.trim() || !folder.trim()}>Aggiungi e analizza</Btn>
              </div>
              <p className="faint sm" style={{ marginBottom: 0 }}>Suggerimento: in Esplora file clicca sulla barra dell'indirizzo della cartella del gioco, copia il percorso e incollalo qui. Cartelle di Windows, di sistema o personali (Documenti, Immagini…) vengono rifiutate.</p>
            </div>
          </div>
        )}
      </Card>
      {cur && <Tabs<"clean" | "tune"> value={mode} onChange={switchMode} tabs={[{ id: "clean", label: "Pulizia" }, { id: "tune", label: "Impostazioni per questo PC" }]} />}
      {cur && mode === "tune" && <GameTune key={cur.id} game={cur} />}
      {cur && mode === "clean" && (
        <Card title={`Pulizia di ${cur.name}`} subtitle={<span className="mono">{cur.install_dir}</span>}>
          {!res ? <Loading label="Analizzo la cartella del gioco…" /> : (
            <Checklist entries={res.entries} isAdmin={false} canRestore={false} blocked={res.running ? `${cur.name} risulta aperto (${res.running}). Chiudilo e ricalcola.` : null}
              run={(ids) => call<CleanRun>("clean_game_run", { game_id: cur.id, ids, confirmed: true })} onDone={() => analyze(cur.id, true)} />
          )}
        </Card>
      )}
    </>
  );
}
