import { useEffect, useState } from "react";
import { Badge, Btn, Card, ErrorBox, Loading, Modal, Notice, PageHeader } from "../components/ui";
import { call } from "../lib/api";
import { ago, dateTime } from "../lib/format";
import { useApp, useAction, useCall } from "../lib/store";
import type { IntegrityOp, IntegrityState } from "../lib/types";

const KIND = { ok: "ok", problem: "warn", unknown: "info", need_admin: "na", error: "na" } as const;
const LABEL = { ok: "A posto", problem: "Da guardare", unknown: "Da leggere", need_admin: "Serve admin", error: "Non concluso" } as const;

/** Da quanto tempo gira un controllo, in parole. */
export function elapsed(since: number, now = Date.now()): string {
  const m = Math.max(0, Math.floor((now - since) / 60000));
  return m < 1 ? "meno di un minuto" : m === 1 ? "1 minuto" : `${m} minuti`;
}

function Check({ op, repair, state, reload }: { op: IntegrityOp; repair?: IntegrityOp; state: IntegrityState; reload: () => Promise<void> }) {
  const { busy, run } = useAction();
  const [ask, setAsk] = useState(false);
  const running = op.running_since_ms != null || repair?.running_since_ms != null;
  const anyRunning = state.ops.some((o) => o.running_since_ms != null);
  const last = op.last;
  const repairLast = repair?.last;
  const canStart = state.available && state.is_admin && !anyRunning;
  return (
    <section className={`chk ${last?.state ?? ""}`} aria-label={op.title}>
      <div className="row" style={{ justifyContent: "space-between", gap: 10 }}>
        <h3>{op.title}</h3>
        {last && !running && <Badge kind={KIND[last.state]}>{LABEL[last.state]}</Badge>}
      </div>
      <span className="dim sm">{op.blurb} Dura {op.how_long}.</span>
      {running ? (
        <p className="chk-run" role="status"><span className="spinner" aria-hidden /> In corso da {elapsed((op.running_since_ms ?? repair?.running_since_ms)!)}. Puoi usare il PC o cambiare pagina: il risultato resta qui.</p>
      ) : last ? (
        <div className="chk-res">
          <strong>{last.headline}</strong>
          {last.advice && <p className="sm">{last.advice}</p>}
          {last.windows_text && (
            <details className="chk-text"><summary>Messaggio di Windows</summary><pre>{last.windows_text}</pre></details>
          )}
          <span className="faint sm">Controllato {ago(last.finished_ms)} ({dateTime(last.finished_ms)})</span>
        </div>
      ) : (
        <p className="faint sm">Non l'hai ancora fatto.</p>
      )}
      {repairLast && !running && (
        <div className="chk-res">
          <strong>Riparazione: {repairLast.headline}</strong>
          {repairLast.advice && <p className="sm">{repairLast.advice}</p>}
          {repairLast.windows_text && <details className="chk-text"><summary>Messaggio di Windows</summary><pre>{repairLast.windows_text}</pre></details>}
        </div>
      )}
      <div className="maint-act">
        <Btn variant="primary" small disabled={!canStart || running} busy={busy === op.id} onClick={() => void run(op.id, async () => { await call("integrity_start", { op: op.id }); await reload(); })}>
          {last ? "Ripeti il controllo" : "Controlla"}
        </Btn>
        {last?.repair && repair && !running && (
          <Btn small disabled={!canStart} onClick={() => setAsk(true)}>Ripara…</Btn>
        )}
      </div>
      {ask && repair && (
        <Modal title={repair.title} onClose={() => setAsk(false)} footer={<>
          <Btn onClick={() => setAsk(false)}>Annulla</Btn>
          <Btn variant="primary" busy={busy === repair.id} onClick={() => void run(repair.id, async () => { await call("integrity_start", { op: repair.id, confirmed: true }); setAsk(false); await reload(); }, "Riparazione avviata.")}>Avvia la riparazione</Btn>
        </>}>
          <p>{repair.blurb} Dura {repair.how_long}.</p>
          <ul className="plain sm" style={{ listStyle: "disc" }}>
            <li>È un'operazione di Windows: Cobalto la avvia e te ne mostra il messaggio, non la sostituisce.</li>
            <li>Non spegnere il PC e non chiudere Cobalto finché non finisce.</li>
            {repair.id === "image_repair" && <li>Serve internet: Windows scarica da Windows Update i componenti buoni.</li>}
            <li>Se puoi, prima fai una copia dei dati importanti.</li>
          </ul>
        </Modal>
      )}
    </section>
  );
}

export default function Integrity() {
  const { info } = useApp();
  const q = useCall<IntegrityState>("integrity_get", {});
  const { reload } = q;
  const { busy, run } = useAction();
  const running = q.data?.ops.some((o) => o.running_since_ms != null) ?? false;
  // Mentre un controllo gira si rilegge lo stato ogni 4 secondi: nessuna percentuale inventata, solo «in corso» o «finito».
  useEffect(() => {
    if (!running) return;
    const t = setInterval(() => void reload(), 4000);
    return () => clearInterval(t);
  }, [running, reload]);
  if (q.error && !q.data) return <div className="page"><ErrorBox error={String(q.error)} onRetry={q.reload} /></div>;
  if (!q.data) return <div className="page"><Loading /></div>;
  const d = q.data;
  const byId = Object.fromEntries(d.ops.map((o) => [o.id, o]));
  const pairs: [string, string | undefined][] = [["image_check", undefined], ["image_scan", "image_repair"], ["sfc", "sfc_repair"], ["disk", undefined]];
  return (
    <div className="page">
      <PageHeader title="Controlli di Windows" subtitle="Chiede a Windows se i suoi file e il disco di sistema risultano a posto. In sola lettura: non cambia nulla." />
      {!d.available && <Notice kind="info" title="Disponibile solo su Windows">Questi controlli usano strumenti di Windows e qui non si possono eseguire.</Notice>}
      {d.available && !d.is_admin && (
        <Notice kind="warn" title="Serve l'avvio come amministratore">
          Windows permette questi controlli solo agli amministratori. <Btn small busy={busy === "elev"} onClick={() => void run("elev", () => call("restart_elevated", {}), "Conferma la richiesta di Windows, poi riapri qui i controlli.")}>Riavvia come amministratore</Btn>
        </Notice>
      )}
      <div className="chk-grid">
        {pairs.map(([id, rep]) => <Check key={id} op={byId[id]} repair={rep ? byId[rep] : undefined} state={d} reload={q.reload} />)}
        <section className="chk" aria-label="Memoria RAM">
          <h3>Memoria RAM</h3>
          <span className="dim sm">Lo strumento di Windows prova la RAM al prossimo avvio: serve riavviare il PC, e Windows lo chiede prima di procedere.</span>
          <div className="maint-act">
            <Btn small disabled={!info?.is_windows} onClick={() => void run("mem", () => call("open_windows_setting", { id: "memory_diagnostic" }), "Aperto lo strumento di Windows.")} busy={busy === "mem"}>Apri lo strumento di Windows</Btn>
          </div>
        </section>
      </div>
      <Card title="Come leggere i risultati">
        <ul className="plain dim sm" style={{ listStyle: "disc" }}>
          <li><strong>A posto</strong>: Windows non ha segnalato problemi in quel controllo. Non è una garanzia sul futuro.</li>
          <li><strong>Da leggere</strong>: Windows ha risposto in modo che da solo non basta a dire se c'è un danno; il suo messaggio spiega.</li>
          <li><strong>Da guardare</strong>: Windows segnala un problema. Cobalto propone la riparazione solo in questo caso, e solo con la tua conferma.</li>
        </ul>
      </Card>
    </div>
  );
}
