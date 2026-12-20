import { useMemo, useState } from "react";
import { Btn, Card, ErrorBox, Loading, Modal, Notice, PageHeader } from "../components/ui";
import { call } from "../lib/api";
import { bytes, date } from "../lib/format";
import { motionOn, sleep } from "../lib/motion";
import { useAction, useApp, useCall } from "../lib/store";
import type { TidyExtras, TidyFile, TidyGroup, TidyScan, TidyTrashResult } from "../lib/types";

/** «3 mesi fa», «2 anni fa»: l'età di una modifica, senza dire se il file serve ancora. */
export function age(days: number): string {
  if (days < 1) return "oggi";
  if (days < 31) return days === 1 ? "ieri" : `${days} giorni fa`;
  if (days < 365) return `${Math.round(days / 30)} mesi fa`;
  const y = Math.floor(days / 365);
  return y === 1 ? "1 anno fa" : `${y} anni fa`;
}

/** Le copie «in più» di un gruppo: tutte tranne la più vecchia (la prima: il nucleo le ordina per data). */
export function extraCopies(g: TidyGroup): string[] {
  return g.files.slice(1).map((f) => f.id);
}

/** Si può spuntare un file di un gruppo solo se resta almeno un'altra copia non spuntata. */
export function canSelect(g: TidyGroup, id: string, sel: Set<string>): boolean {
  if (sel.has(id)) return true;
  return g.files.filter((f) => !sel.has(f.id) && f.id !== id).length >= 1;
}

function FileRow({ f, checked, disabled, onToggle, showFolder = true, leaving }: { f: TidyFile; checked: boolean; disabled?: boolean; onToggle: () => void; showFolder?: boolean; leaving?: boolean }) {
  return (
    <label className={`tidy-row ${checked ? "on" : ""} ${disabled ? "off" : ""} ${leaving ? "leaving" : ""}`}>
      <input type="checkbox" checked={checked} disabled={disabled} onChange={onToggle} aria-label={`Scegli ${f.name}`} />
      <span className="tidy-name">
        <strong>{f.name}</strong>
        {showFolder && <span className="faint sm">{f.folder}</span>}
      </span>
      <span className="tidy-size">{bytes(f.size)}</span>
      <span className="faint sm tidy-age" title={`Ultima modifica: ${date(f.modified_ms)}`}>modificato {age(f.age_days)}</span>
    </label>
  );
}

export default function Tidy() {
  const { info } = useApp();
  const { busy, run } = useAction();
  const [scan, setScan] = useState<TidyScan | null>(null);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [ask, setAsk] = useState(false);
  const [done, setDone] = useState<TidyTrashResult | null>(null);
  // File appena finiti davvero nel Cestino: scivolano via un istante prima che la lista si aggiorni.
  const [leaving, setLeaving] = useState<Set<string>>(new Set());
  const extras = useCall<TidyExtras>("tidy_extras", {});

  const files = useMemo(() => {
    const m = new Map<string, TidyFile>();
    scan?.big.forEach((f) => m.set(f.id, f));
    scan?.groups.forEach((g) => g.files.forEach((f) => m.set(f.id, f)));
    return m;
  }, [scan]);
  const chosen = [...sel].map((id) => files.get(id)).filter((f): f is TidyFile => !!f);
  const chosenBytes = chosen.reduce((a, f) => a + f.size, 0);

  const toggle = (id: string) => setSel((s) => { const n = new Set(s); n.has(id) ? n.delete(id) : n.add(id); return n; });
  const doScan = () => run("scan", async () => { setDone(null); setSel(new Set()); setScan(await call<TidyScan>("tidy_scan", {})); });
  const trash = () => run("trash", async () => {
    const r = await call<TidyTrashResult>("tidy_trash", { ids: [...sel], confirmed: true });
    setAsk(false);
    setDone(r);
    if (r.failed.length === 0 && r.moved > 0 && motionOn()) {
      setLeaving(new Set(sel));
      await sleep(420);
    }
    setSel(new Set());
    setLeaving(new Set());
    setScan(await call<TidyScan>("tidy_scan", {}));
    return r;
  });
  const openSetting = (id: string) => run(`o:${id}`, () => call("open_windows_setting", { id }));

  return (
    <div className="page">
      <PageHeader
        title="Fai spazio"
        subtitle="File grandi dimenticati, file identici e programmi pesanti. Cobalto cerca solo nelle tue cartelle personali e non cancella nulla da solo."
        actions={<Btn variant="primary" busy={busy === "scan"} onClick={() => void doScan()}>{scan ? "Cerca di nuovo" : "Cerca file grandi e doppioni"}</Btn>}
      />
      {busy === "scan" && <Notice kind="info" title="Sto cercando…">Cobalto legge Download, Scrivania, Documenti, Immagini, Video e Musica. Può durare fino a un minuto; si ferma da solo e dice se non è riuscito a guardare tutto.</Notice>}
      {done && (
        <Notice kind={done.failed.length ? "warn" : "ok"} title={`${done.moved} file spostati nel Cestino (${bytes(done.moved_bytes)})`}>
          {done.note}
          {done.failed.length > 0 && <ul className="plain sm" style={{ listStyle: "disc" }}>{done.failed.map((f, i) => <li key={i}><strong>{f.name}</strong>: {f.error}</li>)}</ul>}
        </Notice>
      )}
      {!scan && busy !== "scan" && (
        <Card title="Cosa fa la ricerca">
          <ul className="plain dim sm" style={{ listStyle: "disc" }}>
            <li>Legge soltanto: non apre né modifica i tuoi file, e non scarica quelli «solo online» di OneDrive.</li>
            <li>Un file è «doppio» solo se è identico byte per byte a un altro.</li>
            <li>Nulla è preselezionato. Quello che scegli va nel Cestino, non viene eliminato per sempre.</li>
          </ul>
        </Card>
      )}
      {scan && (
        <>
          {scan.partial && <Notice kind="warn" title="Ricerca non completa">Cobalto si è fermato per tempo (o per numero di file): potrebbero mancare dei risultati. Puoi cercare di nuovo.</Notice>}
          <section aria-label="File grandi">
            <h2 className="shelf-title">File grandi in Download e Scrivania</h2>
            {scan.big.length === 0 ? <p className="dim sm">Nessun file da 100 MB in su in queste due cartelle.</p> : (
              <div className="tidy-list">{scan.big.map((f) => <FileRow key={f.id} f={f} checked={sel.has(f.id)} leaving={leaving.has(f.id)} onToggle={() => toggle(f.id)} />)}</div>
            )}
            <p className="faint sm">La data è quella dell'ultima modifica, non dell'ultimo uso: un file vecchio può servire ancora.</p>
          </section>
          <section aria-label="File doppi">
            <div className="row" style={{ justifyContent: "space-between" }}>
              <h2 className="shelf-title">File doppi</h2>
              {scan.groups.length > 0 && <span className="dim sm">Tenendo una copia per gruppo si liberano {bytes(scan.reclaimable_bytes)}</span>}
            </div>
            {scan.groups.length === 0 ? <p className="dim sm">Nessun doppione da 1 MB in su nelle cartelle controllate.</p> : scan.groups.map((g) => (
              <div className="tidy-group" key={g.id}>
                <div className="row" style={{ justifyContent: "space-between", gap: 10 }}>
                  <strong>{g.files.length} copie identiche · {bytes(g.size)} ciascuna</strong>
                  <button className="chip" onClick={() => setSel((s) => { const n = new Set(s); extraCopies(g).forEach((id) => n.add(id)); return n; })}>Scegli le copie in più (tieni la più vecchia)</button>
                </div>
                {g.files.map((f) => <FileRow key={f.id} f={f} checked={sel.has(f.id)} leaving={leaving.has(f.id)} disabled={!canSelect(g, f.id, sel)} onToggle={() => toggle(f.id)} />)}
              </div>
            ))}
          </section>
        </>
      )}
      {extras.data && (
        <>
          <section aria-label="Programmi pesanti">
            <h2 className="shelf-title">Programmi che occupano più spazio</h2>
            {!extras.data.apps_available ? <p className="dim sm">L'elenco dei programmi è disponibile solo su Windows.</p> : (extras.data.apps ?? []).length === 0 ? <p className="dim sm">Nessun programma sopra i 300 MB.</p> : (
              <>
                <div className="tidy-list">
                  {(extras.data.apps ?? []).map((a, i) => (
                    <div className="tidy-row app" key={i}>
                      <span className="tidy-name"><strong>{a.name}</strong><span className="faint sm">{[a.publisher, a.version].filter(Boolean).join(" · ")}</span></span>
                      <span className="tidy-size">{bytes(a.bytes)}</span>
                      <span className="faint sm tidy-age">{a.installed ? `installato il ${a.installed}` : "data non nota"}</span>
                    </div>
                  ))}
                </div>
                <p className="faint sm">Windows non dice quanto spesso apri un programma, quindi Cobalto non dice quali siano inutili: lo sai tu. Driver e componenti usati da altri programmi non compaiono.</p>
                <Btn small disabled={!info?.is_windows} busy={busy === "o:apps"} onClick={() => void openSetting("apps")}>Apri «App e funzionalità» di Windows</Btn>
              </>
            )}
          </section>
          {extras.data.hidden.length > 0 && (
            <section aria-label="Pesi nascosti">
              <h2 className="shelf-title">Pesi nascosti</h2>
              <div className="tidy-hidden">
                {extras.data.hidden.map((h) => (
                  <div className="tidy-row app" key={h.id}>
                    <span className="tidy-name"><strong>{h.title}</strong><span className="sm dim">{h.detail}</span></span>
                    <span className="tidy-size">{h.bytes != null ? bytes(h.bytes) : "peso non calcolato"}</span>
                    {h.action && <Btn small busy={busy === `o:${h.action}`} onClick={() => void openSetting(h.action!)}>Apri le impostazioni</Btn>}
                  </div>
                ))}
              </div>
            </section>
          )}
        </>
      )}
      {extras.error && !extras.data && <ErrorBox error={String(extras.error)} onRetry={extras.reload} />}
      {extras.loading && !extras.data && !extras.error && <Loading />}
      <p className="faint sm">Per file temporanei e cache di Windows c'è la <a href="#/storage">pulizia profonda in Archiviazione</a>.</p>

      {sel.size > 0 && (
        <div className="tidy-bar" role="region" aria-label="File scelti">
          <span><strong>{sel.size}</strong> {sel.size === 1 ? "file scelto" : "file scelti"} · {bytes(chosenBytes)}</span>
          <Btn variant="danger" onClick={() => setAsk(true)}>Sposta nel Cestino…</Btn>
        </div>
      )}
      {ask && (
        <Modal title="Spostare nel Cestino?" onClose={() => setAsk(false)} footer={<>
          <Btn onClick={() => setAsk(false)}>Annulla</Btn>
          <Btn variant="danger" busy={busy === "trash"} onClick={() => void trash()}>Sposta {chosen.length} file nel Cestino</Btn>
        </>}>
          <p>Questi file vanno nel Cestino di Windows, non vengono eliminati per sempre: potrai ripristinarli da lì finché non lo svuoti. Lo spazio si libera quando lo svuoti.</p>
          <ul className="plain sm tidy-confirm">{chosen.slice(0, 12).map((f) => <li key={f.id}><strong>{f.name}</strong> <span className="faint">({bytes(f.size)})</span></li>)}{chosen.length > 12 && <li className="faint">…e altri {chosen.length - 12}</li>}</ul>
          <p className="faint sm">Se un file è troppo grande per il Cestino, Windows ti chiede cosa fare: leggi la sua domanda prima di rispondere «Sì».</p>
        </Modal>
      )}
    </div>
  );
}
