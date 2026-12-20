import { useMemo, useState } from "react";
import { LineChart, type Series } from "../components/charts";
import { PawnIoHelp, PawnIoRow } from "../components/PawnIoHint";
import { Badge, Btn, Card, ErrorBox, Kv, Loading, Modal, Na, Notice, PageHeader, PROC_CLASS, SensorText, Stat, Tabs } from "../components/ui";
import { call } from "../lib/api";
import { bytes, mhz, pct, rate, temp, watts, num } from "../lib/format";
import { useAction, useApp, useCall, useLive } from "../lib/store";
import type { HistPoint, LiveStats, ProcInfo, SensorsStatusResp } from "../lib/types";

type Win = "300" | "900" | "3600" | "0";
const WINS: { id: Win; label: string }[] = [{ id: "300", label: "5 min" }, { id: "900", label: "15 min" }, { id: "3600", label: "1 ora" }, { id: "0", label: "Sessione" }];

export default function Monitor() {
  const { info, toast } = useApp();
  const { live } = useLive();
  const [win, setWin] = useState<Win>("300");
  const hist = useCall<HistPoint[]>("live_history", { window_secs: Number(win), max_points: 240 }, { every: 2000 });
  const stats = useCall<LiveStats>("live_stats", { window_secs: Number(win) || 86400 }, { every: 4000 });
  const procs = useCall<ProcInfo[]>("top_processes", {}, { every: 3000 });
  const sens = useCall<SensorsStatusResp>("sensors_status", {}, { every: 10000 });
  const { busy, run } = useAction();
  const [closing, setClosing] = useState<ProcInfo | null>(null);

  const h = hist.data ?? [];
  const times = useMemo(() => h.map((p) => p.ts_ms), [h]);
  const col = (f: (p: HistPoint) => number | null): (number | null)[] => h.map(f);
  const s = stats.data;
  const gpuName = live?.gpus[0]?.name;
  const cpuProfile = sens.data?.cpu_profile;
  const gpuProfile = sens.data?.gpu_profile;

  if (hist.error && !hist.data) return <div className="page"><PageHeader title="Monitoraggio" /><ErrorBox error={hist.error} onRetry={hist.reload} /></div>;

  const marksFor = (p: typeof cpuProfile) => (p ? [{ value: p.bands.high, label: `alta ${p.bands.high} °C`, color: "var(--warn)" }, { value: p.bands.critical, label: `critica ${p.bands.critical} °C`, color: "var(--crit)" }] : []);
  const pctFmt = (v: number) => `${Math.round(v)}%`;
  const tempFmt = (v: number) => `${Math.round(v)} °C`;

  return (
    <div className="page">
      <PageHeader title="Monitoraggio" subtitle="Misure dal vivo. Un dato assente resta vuoto: non viene disegnato come zero." actions={<Tabs tabs={WINS} value={win} onChange={setWin} />} />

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
        <Card title="Rete" subtitle="Dati letti dalle schede di rete">
          <LineChart times={times} yFmt={(v) => bytes(v, 0)} series={[{ name: "In ricezione", color: "var(--accent)", values: col((p) => p.net_rx), fmt: rate }, { name: "In invio", color: "var(--accent-2)", values: col((p) => p.net_tx), fmt: rate }]} />
        </Card>
        <Card title="Dischi" subtitle="Velocità di lettura e scrittura complessive">
          <LineChart times={times} yFmt={(v) => bytes(v, 0)} series={[{ name: "Lettura", color: "var(--ok)", values: col((p) => p.disk_r), fmt: rate }, { name: "Scrittura", color: "var(--warn)", values: col((p) => p.disk_w), fmt: rate }]} />
        </Card>
      </div>

      <Card title="Programmi che usano più risorse" subtitle="Raggruppati per nome. Chiudere un programma lo ferma subito: salva prima il lavoro.">
        {!procs.data ? <Loading /> : (
          <div className="scroll-x"><table className="t"><thead><tr><th>Programma</th><th>Tipo</th><th className="num">CPU</th><th className="num">RAM</th><th /></tr></thead>
            <tbody>{procs.data.slice(0, 15).map((p) => (
              <tr key={p.name}>
                <td><strong>{p.name}</strong>{p.count > 1 && <span className="faint"> ×{p.count}</span>}{p.note && <div className="faint sm">{p.note}</div>}</td>
                <td><Badge kind={p.class === "system" || p.class === "security" ? "info" : "na"}>{PROC_CLASS[p.class] ?? p.class}</Badge></td>
                <td className="num">{pct(p.cpu_pct, 0)}</td><td className="num">{bytes(p.mem_mb * 1048576, 0)}</td>
                <td className="num">{p.closable ? <Btn small variant="danger" onClick={() => setClosing(p)}>Chiudi…</Btn> : <span className="faint sm" title="Componente di sistema o di sicurezza: l'app non lo chiude mai">protetto</span>}</td>
              </tr>))}</tbody></table></div>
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

      {closing && (
        <Modal title={`Chiudere ${closing.name}?`} onClose={() => setClosing(null)} footer={<>
          <Btn onClick={() => setClosing(null)}>Annulla</Btn>
          <Btn variant="danger" busy={busy === "close"} onClick={() => run("close", async () => { const r = await call<{ closed: number; failed: number }>("close_process", { name: closing.name, confirmed: true }); setClosing(null); procs.reload(); toast(`${r.closed} processi chiusi${r.failed ? `, ${r.failed} non chiudibili` : ""}.`, r.failed ? "info" : "ok"); })}>Chiudi {closing.count > 1 ? `${closing.count} processi` : "il programma"}</Btn></>}>
          <p>{closing.note || "Programma in esecuzione."}</p>
          <p className="dim">Il programma viene terminato immediatamente: eventuali dati non salvati andranno persi. L'operazione non si può annullare, ma si può riaprire il programma. Rimane registrata nel registro delle operazioni.</p>
          <p className="faint sm">Usa {pct(closing.cpu_pct, 0)} di CPU e {num(closing.mem_mb, 0)} MB di RAM.</p>
        </Modal>
      )}
    </div>
  );
}
