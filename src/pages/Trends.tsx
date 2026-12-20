import { useState } from "react";
import { Sparkline } from "../components/charts";
import { BootSlowCard, StabilityCard } from "../components/Stability";
import { Badge, Btn, Card, ErrorBox, Loading, Modal, Notice, PageHeader } from "../components/ui";
import { call } from "../lib/api";
import { bytes as fmtBytes, date, num } from "../lib/format";
import { useAction, useCall } from "../lib/store";
import type { TrendMetric, Trends as TrendsData } from "../lib/types";

const STATE: Record<TrendMetric["state"], { label: string; kind: "ok" | "warn" | "na" | "info" }> = {
  ok: { label: "A posto", kind: "ok" },
  watch: { label: "Da guardare", kind: "warn" },
  waiting: { label: "Raccolgo dati", kind: "na" },
  info: { label: "Ultima misura", kind: "info" },
};

/** Valore grande della scheda: la misura più recente, con la sua unità. */
export function trendValue(m: TrendMetric): string {
  if (m.latest == null) return "—";
  if (m.unit === "°C") return `${num(m.latest)} °C`;
  if (m.unit === "%") return `${num(m.latest, m.latest < 10 ? 1 : 0)}%`;
  if (m.unit === "s") return `${num(m.latest)} s`;
  return `${num(m.latest)} ${m.unit}`;
}

/** Su quale scala si disegna la linea: percentuali da 0 a 100, il resto adattato ai dati. */
export function trendScale(m: TrendMetric): { min: number; max: number } {
  const vs = m.points.map((p) => p.v);
  if (m.unit === "%") return { min: 0, max: 100 };
  const lo = Math.min(...vs), hi = Math.max(...vs);
  const pad = Math.max(2, (hi - lo) * 0.2);
  return { min: Math.max(0, Math.floor(lo - pad)), max: Math.ceil(hi + pad) };
}

function MetricCard({ m }: { m: TrendMetric }) {
  const st = STATE[m.state];
  const sc = trendScale(m.points.length ? m : { ...m, points: [{ ts: 0, v: 0 }] });
  const first = m.points[0]?.ts;
  const last = m.points[m.points.length - 1]?.ts;
  return (
    <section className={`trend ${m.state}`} aria-label={m.title}>
      <div className="row" style={{ justifyContent: "space-between", gap: 10 }}>
        <h3>{m.title}</h3>
        <Badge kind={st.kind}>{st.label}</Badge>
      </div>
      <div className="trend-val">{trendValue(m)}</div>
      {m.points.length >= 2 ? (
        <div className="trend-chart">
          <Sparkline values={m.points.map((p) => p.v)} min={sc.min} max={sc.max} height={54} color={m.state === "watch" ? "var(--warn, #f5a524)" : "var(--accent)"} />
          <div className="row faint sm" style={{ justifyContent: "space-between" }}>
            <span>{date(first)}</span>
            <span>{m.points.length} misure</span>
            <span>{date(last)}</span>
          </div>
        </div>
      ) : (
        <p className="faint sm">Una sola misura per ora: il grafico compare dalla seconda.</p>
      )}
      <p className="sm">{m.summary}</p>
      {m.caveat && <p className="faint sm">{m.caveat}</p>}
    </section>
  );
}

const GROUPS: { id: string; title: string; test: (m: TrendMetric) => boolean }[] = [
  { id: "temp", title: "Temperature", test: (m) => m.id.startsWith("temp.") },
  { id: "disk", title: "Dischi", test: (m) => m.id.startsWith("disk.") || m.id.startsWith("vol.") },
  { id: "bat", title: "Batteria e avvio", test: (m) => m.id.startsWith("bat.") || m.id === "boot.s" },
];

export default function Trends() {
  const q = useCall<TrendsData>("history_get", {}, { every: 60000 });
  const { busy, run } = useAction();
  const [ask, setAsk] = useState(false);
  if (q.error && !q.data) return <div className="page"><ErrorBox error={String(q.error)} onRetry={q.reload} /></div>;
  if (!q.data) return <div className="page"><Loading /></div>;
  const d = q.data;
  const empty = d.metrics.length === 0;
  return (
    <div className="page">
      <PageHeader
        title="Nel tempo"
        subtitle="Come cambiano temperature, dischi e batteria. Cobalto registra solo mentre è aperto, e le misure restano su questo PC."
        actions={!empty && <Btn small onClick={() => setAsk(true)}>Cancella lo storico</Btn>}
      />
      {empty && (
        <Notice kind="info" title="Sto cominciando a raccogliere le misure">
          La prima temperatura a riposo arriva dopo dieci minuti con il PC fermo e Cobalto aperto; usura dei dischi e spazio libero dopo il primo controllo. Per un confronto vero servono un paio di settimane di uso: fino ad allora Cobalto non dà giudizi.
        </Notice>
      )}
      {GROUPS.map((g) => {
        const ms = d.metrics.filter(g.test);
        if (!ms.length) return null;
        return (
          <section key={g.id} aria-label={g.title}>
            <h2 className="shelf-title">{g.title}</h2>
            <div className="trend-grid">{ms.map((m) => <MetricCard key={m.id} m={m} />)}</div>
          </section>
        );
      })}
      <StabilityCard />
      <BootSlowCard />
      {d.missing.length > 0 && (
        <Card title="Cosa non sto registrando" subtitle="Non sono problemi: sono misure che oggi non ho.">
          <ul className="plain dim sm" style={{ listStyle: "disc" }}>{d.missing.map((t, i) => <li key={i}>{t}</li>)}</ul>
        </Card>
      )}
      {d.first_ms != null && <p className="faint sm">Prima misura registrata il {date(d.first_ms)}. Si conservano al massimo 400 giorni.</p>}
      {ask && (
        <Modal title="Cancellare lo storico?" onClose={() => setAsk(false)} footer={<>
          <Btn onClick={() => setAsk(false)}>Annulla</Btn>
          <Btn variant="danger" busy={busy === "clear"} onClick={() => void run("clear", async () => { await call("history_clear", { confirmed: true }); setAsk(false); await q.reload(); }, "Storico cancellato.")}>Cancella tutto</Btn>
        </>}>
          <p>Verranno tolte tutte le misure di temperatura, usura dei dischi, spazio libero, batteria e avvio. Non si può annullare; Cobalto ricomincia a raccoglierle da zero.</p>
          <p className="dim sm">Le {d.metrics.reduce((a, m) => a + m.points.length, 0)} misure attuali occupano pochissimo spazio ({fmtBytes(d.metrics.reduce((a, m) => a + m.points.length, 0) * 40)} circa).</p>
        </Modal>
      )}
    </div>
  );
}
