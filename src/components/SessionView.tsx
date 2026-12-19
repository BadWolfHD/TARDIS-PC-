import { LineChart } from "./charts";
import { Badge, Card, Hint, Kv, Na, Notice, Stat } from "./ui";
import { dateTime, duration, num, pct, temp } from "../lib/format";
import type { Diagnosis, GameSession, Hypothesis, SessionSummary } from "../lib/types";

const H_LABEL: Record<Hypothesis["status"], { label: string; kind: "crit" | "na" | "ok" }> = {
  supported: { label: "Supportata dalle prove", kind: "crit" },
  not_supported: { label: "Esclusa dalle misure", kind: "ok" },
  unknown: { label: "Non verificabile", kind: "na" },
};

export function SessionView({ s, d }: { s: GameSession; d: Diagnosis | null }) {
  const m = s.summary;
  const t = s.series.map((p) => p.t);
  const has = (f: (p: (typeof s.series)[number]) => number | null) => s.series.some((p) => f(p) != null);
  return (
    <div style={{ display: "grid", gap: 14 }}>
      <Card title={`${s.game}${s.label ? ` · ${s.label}` : ""}`} subtitle={`${dateTime(s.started_ms)} · durata ${duration(m.duration_s)}`}>
        {!m.fps_available && <Notice kind="warn" title="FPS non misurati">{m.fps_note}</Notice>}
        <div className="grid g4" style={{ marginTop: 8 }}>
          <Stat label="FPS medi" hint="fps" value={m.avg_fps != null ? num(m.avg_fps, 0) : "—"} sub={m.min_fps != null ? `minimo ${num(m.min_fps, 0)}` : undefined} />
          <Stat label="1% low" hint="low1" value={m.low1_fps != null ? num(m.low1_fps, 0) : "—"} sub={m.frametime_p99_ms != null ? `frame time p99 ${num(m.frametime_p99_ms, 1)} ms` : undefined} />
          <Stat label="Scatti" hint="stutter" value={m.fps_available ? String(m.stutters) : "—"} sub={m.frametime_max_ms != null ? `picco ${num(m.frametime_max_ms, 0)} ms` : undefined} />
          <Stat label="Cali di FPS" value={m.fps_available ? String(m.drops.length) : "—"} sub="≥3 s sotto il 60% del normale" />
        </div>
        <div className="grid g4" style={{ marginTop: 10 }}>
          <Stat label="CPU media / picco" value={`${pct(m.cpu_avg, 0)} / ${pct(m.cpu_max, 0)}`} sub={`core più carico (media) ${pct(m.cpu_core_max_avg, 0)}`} />
          <Stat label="GPU media / picco" value={m.gpu_util_avg != null ? `${pct(m.gpu_util_avg, 0)} / ${pct(m.gpu_util_max, 0)}` : "—"} sub={m.gpu_util_avg == null ? "dato non disponibile" : undefined} />
          <Stat label="RAM media / picco" value={`${pct(m.ram_pct_avg, 0)} / ${pct(m.ram_pct_max, 0)}`} sub={m.swap_peak_mb > 0 ? `paging al picco ${num(m.swap_peak_mb, 0)} MB` : undefined} />
          <Stat label="Temperature massime" value={`${m.cpu_temp_max != null ? temp(m.cpu_temp_max) : "n.d."} / ${m.gpu_temp_max != null ? temp(m.gpu_temp_max) : "n.d."}`} sub="CPU / GPU" />
        </div>
        {m.anomalies.length > 0 && <Notice kind="warn" title="Anomalie rilevate nella sessione"><ul className="mini-list">{m.anomalies.map((a, i) => <li key={i}>{a}</li>)}</ul></Notice>}
      </Card>

      <div className="grid g2">
        <Card title="FPS nel tempo" hint="fps">
          {m.fps_available ? <LineChart times={t} yFmt={(v) => String(Math.round(v))} series={[{ name: "FPS", color: "var(--accent)", values: s.series.map((p) => p.fps), fmt: (v) => num(v, 0) }]} /> : <div className="chart-empty" style={{ height: 170 }}>Senza PresentMon non ci sono FPS da mostrare.</div>}
        </Card>
        <Card title="Frame time" hint="frametime">
          {m.fps_available ? <LineChart times={t} yFmt={(v) => `${Math.round(v)} ms`} series={[{ name: "medio", color: "var(--accent-2)", values: s.series.map((p) => p.ft_avg), fmt: (v) => `${num(v, 1)} ms` }, { name: "massimo", color: "var(--warn)", values: s.series.map((p) => p.ft_max), fmt: (v) => `${num(v, 1)} ms` }]} /> : <div className="chart-empty" style={{ height: 170 }}>Non disponibile senza PresentMon.</div>}
        </Card>
        <Card title="Carico di CPU e GPU" subtitle="Il core più carico spiega i limiti della CPU anche quando la media è bassa" hint="bottleneck">
          <LineChart times={t} yMax={100} yFmt={(v) => `${Math.round(v)}%`} series={[
            { name: "CPU media", color: "var(--accent)", values: s.series.map((p) => p.cpu), fmt: (v) => pct(v, 0) },
            { name: "Core più carico", color: "var(--warn)", values: s.series.map((p) => p.cpu_core_max), fmt: (v) => pct(v, 0) },
            ...(has((p) => p.gpu_util) ? [{ name: "GPU", color: "var(--ok)", values: s.series.map((p) => p.gpu_util), fmt: (v: number) => pct(v, 0) }] : []),
            { name: "RAM", color: "var(--info)", values: s.series.map((p) => p.ram_pct), fmt: (v) => pct(v, 0) },
          ]} />
        </Card>
        <Card title="Temperature" hint="cpu_temp">
          {has((p) => p.cpu_temp) || has((p) => p.gpu_temp) ? (
            <LineChart times={t} yMin={20} yMax={110} yFmt={(v) => `${Math.round(v)}°`} marks={m.gpu_slowdown_c ? [{ value: m.gpu_slowdown_c, label: `rallentamento GPU ${m.gpu_slowdown_c} °C`, color: "var(--crit)" }] : []} series={[
              ...(has((p) => p.cpu_temp) ? [{ name: "CPU", color: "var(--warn)", values: s.series.map((p) => p.cpu_temp), fmt: (v: number) => temp(v) }] : []),
              ...(has((p) => p.gpu_temp) ? [{ name: "GPU", color: "var(--crit)", values: s.series.map((p) => p.gpu_temp), fmt: (v: number) => temp(v) }] : []),
            ]} />
          ) : <div className="chart-empty" style={{ height: 170 }}>Nessun sensore di temperatura disponibile durante la sessione.</div>}
        </Card>
      </div>

      {m.drops.length > 0 && (
        <Card title={`Cali di FPS (${m.drops.length})`} subtitle="Cosa stava succedendo nel sistema in quei momenti" flush>
          <div className="scroll-x"><table className="t"><thead><tr><th>Da</th><th>Durata</th><th className="num">FPS min / normali</th><th className="num">CPU</th><th className="num">GPU</th><th className="num">Temp CPU / GPU</th><th className="num">RAM</th></tr></thead>
            <tbody>{m.drops.map((x, i) => <tr key={i}><td>{duration(x.start_s)}</td><td>{x.duration_s} s</td><td className="num">{num(x.min_fps, 0)} / {num(x.baseline_fps, 0)}</td><td className="num">{pct(x.cpu, 0)}</td><td className="num">{x.gpu_util != null ? pct(x.gpu_util, 0) : <Na />}</td><td className="num">{x.cpu_temp != null ? temp(x.cpu_temp) : "n.d."} / {x.gpu_temp != null ? temp(x.gpu_temp) : "n.d."}</td><td className="num">{pct(x.ram_pct, 0)}</td></tr>)}</tbody></table></div>
        </Card>
      )}
      {d && <DiagnosisView d={d} />}
    </div>
  );
}

export function DiagnosisView({ d }: { d: Diagnosis }) {
  const order = { supported: 0, unknown: 1, not_supported: 2 } as const;
  const hs = [...d.hypotheses].sort((a, b) => order[a.status] - order[b.status]);
  return (
    <Card title="Diagnosi" subtitle="Ogni ipotesi è valutata solo con le misure della sessione. Nessuna causa viene attribuita senza prove." hint="bottleneck">
      <Notice kind={d.hypotheses.some((h) => h.status === "supported") ? "warn" : "info"} title="Sintesi">{d.verdict}</Notice>
      <div style={{ display: "grid", gap: 10, marginTop: 12 }}>
        {hs.map((h) => (
          <div key={h.id} className="check" style={{ cursor: "default" }}>
            <div className="top"><strong>{h.label}</strong><Badge kind={H_LABEL[h.status].kind}>{H_LABEL[h.status].label}</Badge></div>
            {h.evidence.length > 0 && <ul className="mini-list sm">{h.evidence.map((e, i) => <li key={i}>{e}</li>)}</ul>}
            {h.status === "supported" && h.what_to_do.length > 0 && <div className="sm"><b>Cosa fare</b><ul className="mini-list">{h.what_to_do.map((w, i) => <li key={i}>{w}</li>)}</ul></div>}
          </div>
        ))}
      </div>
    </Card>
  );
}

const METRICS: { label: string; get: (m: SessionSummary) => number | null; fmt: (v: number) => string; higherBetter: boolean | null }[] = [
  { label: "FPS medi", get: (m) => m.avg_fps, fmt: (v) => num(v, 0), higherBetter: true },
  { label: "1% low", get: (m) => m.low1_fps, fmt: (v) => num(v, 0), higherBetter: true },
  { label: "FPS minimi", get: (m) => m.min_fps, fmt: (v) => num(v, 0), higherBetter: true },
  { label: "Frame time p99 (ms)", get: (m) => m.frametime_p99_ms, fmt: (v) => num(v, 1), higherBetter: false },
  { label: "Scatti", get: (m) => (m.fps_available ? m.stutters : null), fmt: (v) => num(v, 0), higherBetter: false },
  { label: "Cali di FPS", get: (m) => (m.fps_available ? m.drops.length : null), fmt: (v) => num(v, 0), higherBetter: false },
  { label: "CPU media %", get: (m) => m.cpu_avg, fmt: (v) => num(v, 0), higherBetter: null },
  { label: "GPU media %", get: (m) => m.gpu_util_avg, fmt: (v) => num(v, 0), higherBetter: null },
  { label: "RAM media %", get: (m) => m.ram_pct_avg, fmt: (v) => num(v, 0), higherBetter: false },
  { label: "Temp CPU max °C", get: (m) => m.cpu_temp_max, fmt: (v) => num(v, 0), higherBetter: false },
  { label: "Temp GPU max °C", get: (m) => m.gpu_temp_max, fmt: (v) => num(v, 0), higherBetter: false },
];

export function CompareView({ a, b }: { a: GameSession; b: GameSession }) {
  return (
    <Card title="Confronto tra sessioni" subtitle="Solo misure disponibili in entrambe vengono confrontate">
      <table className="t"><thead><tr><th>Misura</th><th className="num">A · {dateTime(a.started_ms)}</th><th className="num">B · {dateTime(b.started_ms)}</th><th className="num">Differenza</th></tr></thead>
        <tbody>{METRICS.map((x) => {
          const va = x.get(a.summary), vb = x.get(b.summary);
          const diff = va != null && vb != null ? vb - va : null;
          const good = diff == null || x.higherBetter == null || diff === 0 ? null : (diff > 0) === x.higherBetter;
          return <tr key={x.label}><td>{x.label}</td><td className="num">{va != null ? x.fmt(va) : "—"}</td><td className="num">{vb != null ? x.fmt(vb) : "—"}</td><td className="num">{diff == null ? "—" : <Badge kind={good == null ? "na" : good ? "ok" : "warn"}>{diff > 0 ? "+" : ""}{x.fmt(diff)}</Badge>}</td></tr>;
        })}</tbody></table>
      <Kv k="Nota">Sessioni diverse (mappa, modalità, ora del giorno) non sono perfettamente confrontabili: usa il confronto per verificare l'effetto di una modifica a parità di condizioni.</Kv>
      <p className="faint sm"><Hint id="fps" /> Differenze piccole possono essere rumore di misura.</p>
    </Card>
  );
}
