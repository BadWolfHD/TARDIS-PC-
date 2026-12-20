import { LineChart } from "./charts";
import { Badge, Card, ErrorBox, Loading, Na } from "./ui";
import { dateTime, num } from "../lib/format";
import { useCall } from "../lib/store";
import type { BootSlowReport, ReliabilityEvent, ReliabilityReport } from "../lib/types";

const KIND: Record<ReliabilityEvent["kind"], { label: string; badge: "warn" | "crit" | "info" | "na" }> = {
  app: { label: "Programma chiuso o bloccato", badge: "warn" },
  windows: { label: "Windows", badge: "crit" },
  install: { label: "Installazione o aggiornamento", badge: "info" },
  altro: { label: "Altro", badge: "na" },
};

/** «Stabilità di Windows»: l'indice che Windows calcola da solo (1–10) con i guasti e le installazioni dei giorni. */
export function StabilityCard() {
  const q = useCall<ReliabilityReport>("reliability_get", { days: 30 });
  if (q.error && !q.data) return <Card title="Stabilità di Windows"><ErrorBox error={String(q.error)} onRetry={q.reload} /></Card>;
  if (!q.data) return <Card title="Stabilità di Windows"><Loading /></Card>;
  const r = q.data;
  if (!r.available) {
    return (
      <Card title="Stabilità di Windows" subtitle="L'indice di affidabilità che Windows tiene da solo.">
        <Na why={r.reason ?? "Windows non ha dati di affidabilità su questo PC."} />
        <p className="faint sm">Non è un problema del PC: su alcune installazioni Windows non registra questi dati.</p>
      </Card>
    );
  }
  const days = r.days;
  return (
    <Card title="Stabilità di Windows" subtitle={`Ultimi ${r.window_days} giorni. L'indice lo calcola Windows (10 = nessun guasto): Cobalto lo legge e basta.`}>
      <p>{r.summary}</p>
      {days.some((d) => d.index != null) && (
        <LineChart times={days.map((d) => d.ts)} series={[{ name: "Indice di stabilità", color: "var(--accent)", values: days.map((d) => d.index), fmt: (v) => num(v, 1) }]} yMin={0} yMax={10} height={150} yFmt={(v) => num(v, 0)} />
      )}
      {r.coincidences.length > 0 && (
        <p className="sm dim">Giorni in cui un guasto e un'installazione sono capitati insieme: {r.coincidences.join(", ")}. Stesso giorno non vuol dire che c'entrino l'uno con l'altro.</p>
      )}
      {r.events.length > 0 && (
        <div className="scroll-x"><table className="t"><thead><tr><th>Quando</th><th>Che cosa</th><th>Dettaglio</th></tr></thead>
          <tbody>{r.events.slice(0, 14).map((e, i) => (
            <tr key={i}><td className="sm">{dateTime(e.ts)}</td><td><Badge kind={KIND[e.kind].badge}>{KIND[e.kind].label}</Badge></td><td className="sm"><strong>{e.product || e.source}</strong>{e.summary && <div className="faint">{e.summary}</div>}</td></tr>
          ))}</tbody></table></div>
      )}
      {r.events.length === 0 && <p className="faint sm">Nessun guasto né installazione registrati in questo periodo.</p>}
    </Card>
  );
}

/** «Cosa rallenta l'avvio»: i programmi, i driver e i servizi che Windows stesso ha segnalato come lenti. */
export function BootSlowCard() {
  const q = useCall<BootSlowReport>("bootslow_get", { days: 60 });
  if (q.error && !q.data) return <Card title="Cosa rallenta l'avvio"><ErrorBox error={String(q.error)} onRetry={q.reload} /></Card>;
  if (!q.data) return <Card title="Cosa rallenta l'avvio"><Loading /></Card>;
  const r = q.data;
  if (!r.available) {
    return (
      <Card title="Cosa rallenta l'avvio" subtitle="Windows segnala da solo i programmi, i driver e i servizi che allungano l'avvio.">
        <Na why={r.reason ?? "Windows non ha segnalazioni sull'avvio in questo periodo."} />
      </Card>
    );
  }
  return (
    <Card title="Cosa rallenta l'avvio" subtitle={`Segnalazioni di Windows degli ultimi ${r.window_days} giorni. Cobalto non misura nulla di suo: legge ciò che Windows ha già registrato.`}>
      <p>{r.summary}</p>
      {r.culprits.length > 0 && (
        <div className="scroll-x"><table className="t"><thead><tr><th>Nome</th><th>Tipo</th><th className="num">Volte</th><th className="num">Secondi persi (media)</th><th className="num">Peggiore</th></tr></thead>
          <tbody>{r.culprits.map((c) => (
            <tr key={`${c.kind}:${c.file}`}><td><strong>{c.friendly || c.file}</strong>{c.friendly && c.friendly !== c.file && <div className="faint sm mono">{c.file}</div>}</td><td><Badge kind="na">{c.kind_label}</Badge></td><td className="num">{c.times}</td><td className="num">{num(c.avg_lost_s, 1)} s</td><td className="num">{num(c.max_lost_s, 1)} s</td></tr>
          ))}</tbody></table></div>
      )}
      <p className="faint sm">Un nome in questa lista non è una colpa: è ciò che Windows ha visto rallentare. Per i programmi puoi decidere da «Programmi che partono con Windows»; driver e servizi di Windows non vanno toccati.</p>
    </Card>
  );
}
