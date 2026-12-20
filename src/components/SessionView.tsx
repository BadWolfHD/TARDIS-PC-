import { LineChart } from "./charts";
import { alignBySecond, compareSessions, headline } from "../lib/compare";
import { Badge, Card, Hint, Kv, Na, Notice, Stat } from "./ui";
import { dateTime, duration, num, pct, temp } from "../lib/format";
import type { Diagnosis, GameSession, Hypothesis } from "../lib/types";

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
          <Stat label="1% low" hint="low1" value={m.low1_fps != null ? num(m.low1_fps, 0) : "—"} sub={m.low01_fps != null ? `0,1% low ${num(m.low01_fps, 0)} · frame time p99 ${num(m.frametime_p99_ms, 1)} ms` : m.frametime_p99_ms != null ? `frame time p99 ${num(m.frametime_p99_ms, 1)} ms${m.frames < 1000 ? " · 0,1% low serve ≥1000 frame" : ""}` : undefined} />
          <Stat label="Scatti" hint="stutter" value={m.fps_available ? String(m.stutters) : "—"} sub={m.frametime_max_ms != null ? `${m.stutter_share_pct != null ? `${num(m.stutter_share_pct, 2)}% dei frame · ` : ""}picco ${num(m.frametime_max_ms, 0)} ms` : undefined} />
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

const STATE_LABEL = { better: "meglio", worse: "peggio", same: "simile", info: "", na: "" } as const;

export function CompareView({ a, b }: { a: GameSession; b: GameSession }) {
  const rows = compareSessions(a.summary, b.summary);
  const head = headline(rows);
  const sameGame = a.process.toLowerCase() === b.process.toLowerCase();
  const both = a.summary.fps_available && b.summary.fps_available;
  const fps = alignBySecond(a.series.map((p) => ({ t: p.t, v: p.fps })), b.series.map((p) => ({ t: p.t, v: p.fps })));
  const ft = alignBySecond(a.series.map((p) => ({ t: p.t, v: p.ft_max })), b.series.map((p) => ({ t: p.t, v: p.ft_max })));
  return (
    <div style={{ display: "grid", gap: 14 }}>
      <Card title="Confronto tra sessioni" subtitle="A = la prima (di solito «prima della modifica»), B = la seconda. Si confrontano solo misure presenti in entrambe.">
        {!sameGame && <Notice kind="warn" title="Sono giochi diversi">«{a.game}» e «{b.game}» non sono lo stesso programma: il confronto dice poco. Serve a verificare una modifica sullo stesso gioco.</Notice>}
        <Notice kind={head.kind === "na" ? "info" : head.kind} title="In breve">{head.text}</Notice>
        <div className="scroll-x" style={{ marginTop: 10 }}>
          <table className="t"><thead><tr><th>Misura</th><th className="num">A · {dateTime(a.started_ms)}</th><th className="num">B · {dateTime(b.started_ms)}</th><th className="num">Differenza</th></tr></thead>
            <tbody>{rows.map((r) => (
              <tr key={r.metric.id}>
                <td>{r.metric.label}</td>
                <td className="num">{r.a != null ? num(r.a, r.metric.digits) : "—"}</td>
                <td className="num">{r.b != null ? num(r.b, r.metric.digits) : "—"}</td>
                <td className="num">{r.diff == null ? "—" : <Badge kind={r.state === "better" ? "ok" : r.state === "worse" ? "warn" : "na"}>{r.diff > 0 ? "+" : ""}{num(r.diff, r.metric.digits)}{r.relPct != null && r.state !== "info" ? ` (${r.relPct > 0 ? "+" : ""}${num(r.relPct, 0)}%)` : ""}{STATE_LABEL[r.state] ? ` · ${STATE_LABEL[r.state]}` : ""}</Badge>}</td>
              </tr>
            ))}</tbody></table>
        </div>
        <Kv k="Nota">Sessioni diverse (mappa, modalità, ora del giorno) non sono perfettamente confrontabili: usa il confronto per verificare l'effetto di una modifica a parità di condizioni. «Simile» = meno del 3% di differenza (2 °C per le temperature): sotto quella soglia è rumore di misura.</Kv>
        <p className="faint sm"><Hint id="fps" /> Lo 0,1% low esiste solo con almeno 1000 frame misurati.</p>
      </Card>
      {both && (
        <div className="grid g2">
          <Card title="FPS a confronto" subtitle="Secondo per secondo dall'inizio della sessione">
            <LineChart times={fps.times} yFmt={(v) => String(Math.round(v))} series={[{ name: "A", color: "var(--accent-2)", values: fps.a, fmt: (v) => num(v, 0) }, { name: "B", color: "var(--accent)", values: fps.b, fmt: (v) => num(v, 0) }]} />
          </Card>
          <Card title="Frame più lento di ogni secondo" subtitle="I picchi sono gli scatti: meno e più bassi è meglio">
            <LineChart times={ft.times} yFmt={(v) => `${Math.round(v)} ms`} series={[{ name: "A", color: "var(--accent-2)", values: ft.a, fmt: (v) => `${num(v, 1)} ms` }, { name: "B", color: "var(--accent)", values: ft.b, fmt: (v) => `${num(v, 1)} ms` }]} />
          </Card>
        </div>
      )}
    </div>
  );
}
