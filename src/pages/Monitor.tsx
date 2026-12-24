import { useMemo, useRef, useState } from "react";
import { LineChart, type Series } from "../components/charts";
import { PawnIoHelp, PawnIoRow } from "../components/PawnIoHint";
import { PageVoice } from "../components/PageVoice";
import { Badge, Btn, Card, ErrorBox, Fold, Kv, Loading, Modal, Na, Notice, PageHeader, PROC_CLASS, SensorText, Stat, Tabs } from "../components/ui";
import { call } from "../lib/api";
import { bytes, mhz, pct, rate, temp, watts, num, time } from "../lib/format";
import { useAction, useApp, useCall, useLive } from "../lib/store";
import type { Extremes, HistPoint, LiveStats, ProcInfo, SensorsStatusResp } from "../lib/types";
import { monitorVoice, type MonitorAlert } from "../lib/pageVoice";
import { motionOn } from "../lib/motion";

/** Tacca dell'asse dei byte: un decimale solo quando serve (1,5 MB sì, «2,0 MB» no). */
const byteTick = (v: number) => bytes(v, 1).replace(/[.,]0 /, " ");

type Win = "300" | "900" | "3600" | "0";
const WINS: { id: Win; label: string }[] = [{ id: "300", label: "5 min" }, { id: "900", label: "15 min" }, { id: "3600", label: "1 ora" }, { id: "0", label: "Sessione" }];

export default function Monitor() {
  const { info, toast, tzOffsetMin } = useApp();
  const { live } = useLive();
  const [win, setWin] = useState<Win>("300");
  const hist = useCall<HistPoint[]>("live_history", { window_secs: Number(win), max_points: 240 }, { every: 2000 });
  const stats = useCall<LiveStats>("live_stats", { window_secs: Number(win) || 86400 }, { every: 4000 });
  // «Azzera»: da quel momento in poi minimi, massimi e medie ricominciano (utile prima di un test o di una partita).
  const [since, setSince] = useState<number | null>(null);
  const ext = useCall<Extremes>("live_extremes", { window_secs: Number(win), since_ms: since }, { every: 4000 });
  const procs = useCall<ProcInfo[]>("top_processes", {}, { every: 3000 });
  const sens = useCall<SensorsStatusResp>("sensors_status", {}, { every: 10000 });
  const { busy, run } = useAction();
  const [closing, setClosing] = useState<ProcInfo | null>(null);

  const h = useMemo(() => hist.data ?? [], [hist.data]);
  const times = useMemo(() => h.map((p) => p.ts_ms), [h]);
  const col = (f: (p: HistPoint) => number | null): (number | null)[] => h.map(f);
  const s = stats.data;
  const gpuName = live?.gpus[0]?.name;
  const cpuProfile = sens.data?.cpu_profile;
  const gpuProfile = sens.data?.gpu_profile;
  const alertRef = useRef<MonitorAlert | null>(null);
  const procsRef = useRef<HTMLDivElement>(null);
  const { voice, alert } = monitorVoice({
    cpu: live?.cpu_pct ?? null,
    ram: live && live.mem_total_mb > 0 ? (live.mem_used_mb / live.mem_total_mb) * 100 : null,
    cpuTemp: live?.cpu_temp_c.value ?? null,
    gpuTemp: live?.gpus[0]?.temp_c ?? null,
    cpuHigh: cpuProfile?.bands.high ?? null,
    gpuHigh: gpuProfile?.bands.high ?? null,
  }, alertRef.current);
  alertRef.current = alert;
  const toProcs = () => procsRef.current?.scrollIntoView({ behavior: motionOn() ? "smooth" : "auto", block: "start" });

  if (hist.error && !hist.data) return <div className="page"><PageHeader title="Monitoraggio" /><ErrorBox error={hist.error} onRetry={hist.reload} /></div>;

  const marksFor = (p: typeof cpuProfile) => (p ? [{ value: p.bands.high, label: `alta ${p.bands.high} °C`, color: "var(--warn)" }, { value: p.bands.critical, label: `critica ${p.bands.critical} °C`, color: "var(--crit)" }] : []);
  const pctFmt = (v: number) => `${Math.round(v)}%`;
  const tempFmt = (v: number) => `${Math.round(v)} °C`;

  return (
    <div className="page">
      <PageVoice title="Monitoraggio" voice={voice} color="var(--t-teal)" action={voice.primary === "procs" ? { label: "Chi la usa?", onClick: toProcs } : undefined} />
      <div className="row pv-tools"><span className="dim sm">Grafici degli ultimi</span><Tabs tabs={WINS} value={win} onChange={setWin} /></div>

      <div className="grid g4">
        <Card><Stat label="CPU" hint="cpu_usage" value={pct(live?.cpu_pct, 0)} sub={s ? `media ${pct(s.cpu_avg, 0)} · picco ${pct(s.cpu_peak, 0)}` : undefined} /></Card>
        <Card><Stat label="Frequenza CPU" hint="cpu_freq" value={<SensorText s={live?.cpu_freq_mhz} fmt={mhz} />} /></Card>
        <Card><Stat label="RAM" hint="ram_usage" value={live ? pct((live.mem_used_mb / live.mem_total_mb) * 100, 0) : "—"} sub={s ? `media ${pct(s.mem_pct_avg, 0)} · picco ${pct(s.mem_pct_peak, 0)}` : undefined} /></Card>
        <Card><Stat label="Consumo CPU" value={<SensorText s={live?.cpu_power_w} fmt={watts} />} /></Card>
      </div>

      <div className="grid g2">
        <Card title="Utilizzo CPU" hint="cpu_usage" subtitle={s ? `Media ${pct(s.cpu_avg, 0)} · 90° percentile ${pct(s.cpu_p90, 0)} · core più carico (picco) ${pct(s.cpu_max_core_peak, 0)}` : undefined}>
          <LineChart times={times} yMax={100} yFmt={pctFmt} series={[{ name: "CPU", color: "var(--accent)", values: col((p) => p.cpu_pct), fmt: (v) => pct(v, 1) }]} />
        </Card>
        <Card title="Memoria RAM" hint="ram_usage" subtitle={s ? `Libera al minimo ${bytes(s.mem_avail_min_mb * 1048576)} · swap al picco ${bytes(s.swap_peak_mb * 1048576)}` : undefined}>
          <LineChart times={times} yMax={100} yFmt={pctFmt} series={[{ name: "RAM", color: "var(--accent-2)", values: col((p) => p.mem_pct), fmt: (v) => pct(v, 1) }]} />
        </Card>
        <Card title="Temperatura CPU" hint="cpu_temp" subtitle={cpuProfile ? `Soglie per questo modello (${cpuProfile.source}, affidabilità ${cpuProfile.confidence === "high" ? "alta" : cpuProfile.confidence === "medium" ? "media" : "bassa"})` : undefined}>
          {live?.cpu_temp_c.value == null && !h.some((p) => p.cpu_temp != null) ? (
            <Notice kind="info" title="Sensore non disponibile">{live?.cpu_temp_c.note ?? "Windows non espone la temperatura dei core senza un driver di sensori."} Non è un problema del PC.</Notice>
          ) : (
            <LineChart times={times} yMin={20} yMax={110} yFmt={tempFmt} marks={marksFor(cpuProfile)} series={[{ name: "CPU", color: "var(--warn)", values: col((p) => p.cpu_temp), fmt: (v) => temp(v) }]} />
          )}
        </Card>
        <Card title={`Scheda video${gpuName ? ` · ${gpuName}` : ""}`} hint="gpu_usage" subtitle={s?.gpu_util_avg != null ? `Utilizzo medio ${pct(s.gpu_util_avg, 0)}` : undefined}>
          {!live || live.gpus.length === 0 ? (
            <Notice kind="info" title="Nessun dato dalla scheda video">Le schede NVIDIA espongono i dati tramite il driver ufficiale; per le altre servono i sensori avanzati.</Notice>
          ) : (
            <LineChart times={times} yMax={110} yFmt={(v) => `${Math.round(v)}`} marks={marksFor(gpuProfile)} series={([
              { name: "Utilizzo %", color: "var(--accent)", values: col((p) => p.gpu_util), fmt: (v: number) => pct(v, 0) },
              { name: "Temperatura °C", color: "var(--crit)", values: col((p) => p.gpu_temp), fmt: (v: number) => temp(v) },
              { name: "VRAM %", color: "var(--info)", values: col((p) => p.gpu_mem_pct), fmt: (v: number) => pct(v, 0) },
            ] as Series[]).filter((x) => x.values.some((v) => v != null))} />
          )}
          {live?.gpus.map((g) => (
            <div key={g.name} style={{ marginTop: 10 }}>
              <Kv k="Frequenza core">{g.core_mhz != null ? mhz(g.core_mhz) : <Na />}</Kv>
              <Kv k="Consumo">{g.power_w != null ? watts(g.power_w) : <Na />}</Kv>
              <Kv k="Ventola">{g.fan_pct != null ? pct(g.fan_pct, 0) : <Na />}</Kv>
              <Kv k="Rallentamenti" hint="throttling">{g.throttle_reasons.length ? g.throttle_reasons.join(", ") : g.source.includes("nvidia") ? "Nessuno dichiarato dal driver" : <Na why="rilevabili solo con il driver NVIDIA" />}</Kv>
              {g.note && <p className="dim sm">{g.note}</p>}
            </div>
          ))}
        </Card>
      </div>

      <div ref={procsRef} className="scroll-anchor" />
      <Card title="Programmi che usano più risorse" subtitle="Chiuderne uno lo ferma subito: salva prima.">
        {!procs.data ? <Loading /> : (
          <div className="scroll-x"><table className="t"><thead><tr><th>Programma</th><th>Tipo</th><th className="num">CPU</th><th className="num">RAM</th><th /></tr></thead>
            <tbody>{procs.data.slice(0, 15).map((p) => (
              <tr key={p.name}>
                <td><strong>{p.name}</strong>{p.count > 1 && <span className="faint"> ×{p.count}</span>}{p.note && <div className="faint sm">{p.note}</div>}</td>
                <td><Badge kind={p.class === "system" || p.class === "security" ? "info" : "na"}>{PROC_CLASS[p.class] ?? p.class}</Badge></td>
                <td className="num">{pct(p.cpu_pct, 0)}</td><td className="num">{bytes(p.mem_mb * 1048576, 0)}</td>
                <td className="num">{p.closable ? <Btn small className="row-act" onClick={() => setClosing(p)}>Chiudi…</Btn> : <span className="faint sm" title="Componente di sistema o di sicurezza: l'app non lo chiude mai">protetto</span>}</td>
              </tr>))}</tbody></table></div>
        )}
      </Card>

      <Fold title="Altri grafici e sensori">
        <div className="grid g2">
          <Card title="Rete" subtitle="Dati letti dalle schede di rete">
            <LineChart times={times} yNice="bin" yFmt={byteTick} series={[{ name: "In ricezione", color: "var(--accent)", values: col((p) => p.net_rx), fmt: rate }, { name: "In invio", color: "var(--accent-2)", values: col((p) => p.net_tx), fmt: rate }]} />
          </Card>
          <Card title="Dischi" subtitle="Velocità di lettura e scrittura complessive">
            <LineChart times={times} yNice="bin" yFmt={byteTick} series={[{ name: "Lettura", color: "var(--ok)", values: col((p) => p.disk_r), fmt: rate }, { name: "Scrittura", color: "var(--warn)", values: col((p) => p.disk_w), fmt: rate }]} />
          </Card>
        </div>
        <Card
          title="Minimi, massimi e medie"
          subtitle={since != null ? `Da quando hai azzerato (${time(since)}). Ogni riga è una misura vera: quando il sensore manca la riga non c'è.` : `Nella finestra scelta in alto. Il picco è il valore più alto davvero misurato, non una media.`}
          actions={<>
            <Btn small onClick={() => setSince(Date.now())} title="Ricomincia da adesso: lancia un gioco o un test e guarda cosa succede">Azzera da adesso</Btn>
            {since != null && <Btn small onClick={() => setSince(null)}>Torna alla finestra</Btn>}
            <Btn small busy={busy === "csv"} onClick={() => run("csv", () => call<{ path: string; rows: number }>("live_export_csv", { window_secs: Number(win), since_ms: since, tz_offset_min: tzOffsetMin }), (r) => `Salvate ${r.rows} righe in: ${r.path}`)}>Salva in CSV</Btn>
          </>}
        >
          {!ext.data ? <Loading /> : ext.data.items.length === 0 ? (
            <p className="dim sm">Ancora nessuna misura {since != null ? "dopo l'azzeramento" : "in questa finestra"}: aspetta qualche secondo.</p>
          ) : (
            <>
              <div className="scroll-x"><table className="t"><thead><tr><th>Misura</th><th className="num">Minimo</th><th className="num">Massimo</th><th className="num">Media</th><th className="num">Misure</th></tr></thead>
                <tbody>{ext.data.items.map((x) => {
                  const f = (v: number) => (x.unit === "MHz" ? `${num(v, 0)} MHz` : x.unit === "°C" ? temp(v) : x.unit === "W" ? watts(v) : pct(v, 0));
                  return <tr key={x.id}><td>{x.label}</td><td className="num">{f(x.min)}</td><td className="num">{f(x.max)} <span className="faint sm">alle {time(x.max_ts)}</span></td><td className="num">{f(x.avg)}</td><td className="num faint">{x.n}</td></tr>;
                })}</tbody></table></div>
              {ext.data.missing.length > 0 && <p className="faint sm">Non misurati ora: {ext.data.missing.join(", ")}. Un sensore assente non è un problema del PC.</p>}
              <p className="faint sm">Il file CSV si apre con Excel (separatore «;», virgola decimale). Le celle vuote sono misure che non c'erano.</p>
            </>
          )}
        </Card>

        <Card title="Sensori attivi" subtitle="Da dove arrivano i dati e cosa manca">
          {!sens.data ? <Loading /> : (
            <>
              <Kv k="Contatori di Windows">{sens.data.status.probe_running ? <Badge kind="ok">attivi</Badge> : <Badge kind="na">non attivi</Badge>}</Kv>
              <Kv k="Driver NVIDIA (nvidia-smi)">{sens.data.status.nvidia_smi ? <Badge kind="ok">disponibile</Badge> : <Badge kind="na">non trovato</Badge>}</Kv>
              <Kv k="LibreHardwareMonitor / OpenHardwareMonitor">{sens.data.status.lhm_wmi ? <Badge kind="ok">{sens.data.status.lhm_wmi}</Badge> : <Badge kind="na">non in esecuzione</Badge>}</Kv>
              <Kv k="Sensori avanzati di Cobalto">{sens.data.status.sidecar_connected ? <Badge kind="ok">collegati</Badge> : <Badge kind="na">non attivi</Badge>}</Kv>
              {sens.data.status.sidecar_connected && <Kv k="Driver PawnIO (CPU e scheda madre)"><PawnIoRow pawnio={sens.data.status.pawnio} /></Kv>}
              <Kv k="Zone termiche ACPI">{sens.data.status.thermal_zone_available ? <Badge kind="info">disponibili (bassa affidabilità)</Badge> : <Badge kind="na">non disponibili</Badge>}</Kv>
              {sens.data.status.pawnio === false && <div style={{ marginTop: 10 }}><PawnIoHelp /></div>}
              {info?.is_windows && !info.is_admin && !sens.data.status.sidecar_connected && (
                <div style={{ marginTop: 10 }}>
                  <Btn onClick={() => run("elev", () => call("restart_elevated", {}), "Conferma la richiesta di Windows, poi chiudi questa finestra.")} busy={busy === "elev"}>Riavvia come amministratore</Btn>
                  <p className="dim sm">Per la temperatura della CPU servono i sensori avanzati, che richiedono il permesso di amministratore. Windows chiederà conferma.</p>
                </div>
              )}
            </>
          )}
        </Card>
      </Fold>

      {closing && (
        <Modal title={`Chiudere ${closing.name}?`} onClose={() => setClosing(null)} footer={<>
          <Btn onClick={() => setClosing(null)}>Annulla</Btn>
          <Btn variant="danger" busy={busy === "close"} onClick={() => run("close", async () => { const r = await call<{ closed: number; failed: number }>("close_process", { name: closing.name, confirmed: true }); setClosing(null); void procs.reload(); toast(`${r.closed} processi chiusi${r.failed ? `, ${r.failed} non chiudibili` : ""}.`, r.failed ? "info" : "ok"); })}>Chiudi {closing.count > 1 ? `${closing.count} processi` : "il programma"}</Btn></>}>
          <p>{closing.note || "Programma in esecuzione."}</p>
          <p className="dim">Il programma viene terminato immediatamente: eventuali dati non salvati andranno persi. L'operazione non si può annullare, ma si può riaprire il programma. Rimane registrata nel registro delle operazioni.</p>
          <p className="faint sm">Usa {pct(closing.cpu_pct, 0)} di CPU e {num(closing.mem_mb, 0)} MB di RAM.</p>
        </Modal>
      )}
    </div>
  );
}
