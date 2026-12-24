import { useState } from "react";
import { CareGuides } from "../components/CareGuides";
import { Badge, Btn, ErrorBox, Loading } from "../components/ui";
import { call } from "../lib/api";
import { date } from "../lib/format";
import { useAction, useCall } from "../lib/store";
import type { MaintItem } from "../lib/types";
import { PageVoice } from "../components/PageVoice";
import { maintVoice } from "../lib/pageVoice";

// Come si fa: indicazioni generali, scritte a mano. Non dipendono dalle misure del PC.
const HOW: Record<MaintItem["id"], string[]> = {
  dust: [
    "Spegni il PC e stacca il cavo di alimentazione. Lavora all'aperto o vicino a una finestra.",
    "Soffia aria compressa a brevi tratti su ventole e dissipatori, tenendo ferma la ventola con uno stuzzicadenti: così non gira troppo veloce.",
    "Non usare l'aspirapolvere dentro il PC (può creare scariche statiche). Pulisci anche i filtri del case.",
    "In un portatile, aprire il fondo può far decadere la garanzia: controlla prima.",
  ],
  paste: [
    "Serve smontare il dissipatore del processore. Se non l'hai mai fatto, cerca una guida per il tuo modello o chiedi a un tecnico.",
    "Rifalla solo se, dopo la pulizia dalla polvere, la temperatura sotto carico resta alta.",
    "In un portatile o in un PC in garanzia, fallo fare dal centro assistenza.",
  ],
  backup: [
    "Copia documenti, foto e salvataggi dei giochi su un disco esterno o su un servizio online.",
    "Controlla poi che i file copiati si aprano.",
  ],
  updates: ["Apri «Aggiornamenti»: guarda scheda video e Windows. Il BIOS si aggiorna solo se serve, con le precauzioni indicate."],
  battery: [
    "Apri «Nel tempo»: la salute della batteria è la capacità attuale rispetto a quella con cui è nata, letta da Windows.",
    "Sotto il 60% la batteria dura poco: valuta la sostituzione. Fra 60% e 80% è consumata ma si usa ancora.",
    "Guarda le abitudini di carica nelle guide qui sotto: caldo e carica al 100% per lunghi periodi la consumano di più.",
  ],
};

function months(n: number | null): string {
  if (n == null) return "";
  if (n < 1) return "meno di un mese";
  const r = Math.round(n);
  return r === 1 ? "1 mese" : `${r} mesi`;
}

function Card({ m, reload }: { m: MaintItem; reload: () => Promise<void> }) {
  const { busy, run } = useAction();
  const [how, setHow] = useState(false);
  const [other, setOther] = useState(false);
  const [day, setDay] = useState("");
  const today = new Date().toISOString().slice(0, 10);
  const mark = (date_ms?: number) => run(`m:${m.id}`, async () => { await call("maintenance_mark", date_ms == null ? { id: m.id } : { id: m.id, date_ms }); await reload(); }, "Segnato.");
  const state =
    m.state === "never" ? "Mai segnata: tocca a te dirmi quando l'hai fatta."
    : m.state === "due" ? `Da rifare: sono passati ${months(m.months_ago)}.`
    : `Fatta ${m.months_ago != null && m.months_ago < 1 ? "da poco" : `${months(m.months_ago)} fa`}. Promemoria tra ${months(Math.max(0, m.months - (m.months_ago ?? 0)))}.`;
  return (
    <section className={`maint ${m.state}`} aria-label={m.title}>
      <div className="row" style={{ justifyContent: "space-between", gap: 10 }}>
        <h3>{m.title}</h3>
        {m.state === "due" && <Badge kind="warn">Da rifare</Badge>}
        {m.state === "ok" && <Badge kind="ok">A posto</Badge>}
      </div>
      <span className="dim sm">{m.hint}</span>
      <span className="maint-state">{state}</span>
      {m.last_ms != null && <span className="dim sm">Ultima volta: {date(m.last_ms)} · promemoria dopo {m.months} mesi</span>}
      <div className="maint-act">
        <Btn variant="primary" small busy={busy === `m:${m.id}`} onClick={() => mark()}>Fatto oggi</Btn>
        <button className="chip" onClick={() => setOther(!other)} aria-expanded={other}>Un'altra data</button>
        <button className="chip" onClick={() => setHow(!how)} aria-expanded={how}>Come si fa</button>
        {m.last_ms != null && <button className="chip" onClick={() => run(`c:${m.id}`, async () => { await call("maintenance_clear", { id: m.id }); await reload(); }, "Data cancellata.")}>Cancella la data</button>}
      </div>
      {other && (
        <div className="maint-act">
          <input type="date" value={day} max={today} onChange={(e) => setDay(e.target.value)} aria-label={`Data in cui hai fatto: ${m.title}`} />
          <Btn small disabled={!day} onClick={() => { const [y, mo, d] = day.split("-").map(Number); void mark(new Date(y, mo - 1, d, 12).getTime()); setOther(false); }}>Imposta</Btn>
        </div>
      )}
      {how && (
        <ul className="plain dim sm maint-how" style={{ listStyle: "disc" }}>
          {HOW[m.id].map((t, i) => <li key={i}>{t}</li>)}
          {m.id === "updates" && <li><a href="#/updates">Apri Aggiornamenti</a></li>}
          {m.id === "battery" && <li><a href="#/trends">Apri «Nel tempo»</a></li>}
          {m.id === "dust" && <li><a href="#/trends">Guarda le temperature nel tempo</a></li>}
        </ul>
      )}
    </section>
  );
}

export default function Maintenance() {
  const q = useCall<MaintItem[]>("maintenance_get", {});
  if (q.error && !q.data) return <div className="page"><ErrorBox error={String(q.error)} onRetry={q.reload} /></div>;
  if (!q.data) return <div className="page"><Loading /></div>;
  return (
    <div className="page">
      <PageVoice title="Manutenzione" color="var(--t-indigo)" voice={maintVoice(q.data)} />
      <div className="maint-grid">{q.data.map((m) => <Card key={m.id} m={m} reload={q.reload} />)}</div>
      <CareGuides />
    </div>
  );
}
