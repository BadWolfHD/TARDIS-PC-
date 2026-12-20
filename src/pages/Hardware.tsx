import { useState } from "react";
import { Badge, Btn, Card, Empty, ErrorBox, Kv, Loading, Na, Notice, PageHeader } from "../components/ui";
import { bytes, date, DASH, dateTime, mhz, num, pct, temp, uptime, freePct } from "../lib/format";
import { call } from "../lib/api";
import { useAction, useApp, useCall, useLive } from "../lib/store";
import { diskHealth } from "../lib/disks";
import type { Inventory, InventoryResponse } from "../lib/types";

const RAM_TYPE: Record<number, string> = { 20: "DDR", 21: "DDR2", 24: "DDR3", 26: "DDR4", 34: "DDR5" };
const yn = (v: boolean | null | undefined, y = "Sì", n = "No") => (v == null ? <Na /> : v ? y : n);
const txt = (s: string | null | undefined) => (s ? s : <Na />);

export default function Hardware() {
  const { deviceId, isLocal, device, refreshDevices } = useApp();
  const { live } = useLive();
  const inv = useCall<InventoryResponse>("inventory_get", { device_id: deviceId });
  const { busy, run } = useAction();
  const [psuModel, setPsuModel] = useState<string | null>(null);
  const [psuW, setPsuW] = useState<string | null>(null);
  const i: Inventory | null = inv.data?.inventory ?? null;

  if (inv.error && !i) return <div className="page"><PageHeader title="Hardware" /><ErrorBox error={inv.error} onRetry={inv.reload} /></div>;
  if (!i) return <div className="page"><PageHeader title="Hardware" /><Loading label="Lettura dell'inventario…" /></div>;

  const winOnly = !i.is_windows;
  const note = (section: string) => i.notes.filter((n) => n.section === section);
  const savePsu = () =>
    run("psu", async () => {
      const w = (psuW ?? String(device?.psu_watts ?? "")).trim();
      await call("device_set_psu", { id: deviceId, model: (psuModel ?? device?.psu_model ?? "").trim(), watts: w ? Number(w) : null });
      await refreshDevices();
    }, "Alimentatore salvato.");

  return (
    <div className="page">
      <PageHeader title="Hardware" subtitle={`Inventario ${i.collected_ms ? `raccolto il ${dateTime(i.collected_ms)}` : ""}. Quello che Windows non espone è indicato come «non disponibile»: l'app non lo indovina.`} actions={isLocal && <Btn onClick={() => run("r", async () => { await call("inventory_refresh", {}); await inv.reload(); }, "Inventario aggiornato.")} busy={busy === "r"}>Aggiorna</Btn>} />
      {winOnly && <Notice kind="warn" title="Inventario parziale">Il dettaglio hardware completo si ottiene solo su Windows. Qui sono mostrati solo i dati disponibili.</Notice>}
      {i.notes.length > 0 && <Notice kind="info" fold title="Note sulla raccolta">{i.notes.map((n, k) => <div key={k}>{n.section}: {n.message}</div>)}</Notice>}

      <div className="grid g2">
        <Card title="Processore" subtitle={i.cpu.name || undefined}>
          <Kv k="Modello">{txt(i.cpu.name)}</Kv>
          <Kv k="Produttore">{txt(i.cpu.manufacturer)}</Kv>
          <Kv k="Core / thread">{i.cpu.cores != null ? `${i.cpu.cores} / ${i.cpu.threads ?? DASH}` : <Na />}</Kv>
          <Kv k="Frequenza massima" hint="cpu_freq">{i.cpu.max_mhz ? mhz(i.cpu.max_mhz) : <Na />}</Kv>
          <Kv k="Cache L2 / L3">{i.cpu.l2_kb != null || i.cpu.l3_kb != null ? `${i.cpu.l2_kb != null ? bytes(i.cpu.l2_kb * 1024) : DASH} / ${i.cpu.l3_kb != null ? bytes(i.cpu.l3_kb * 1024) : DASH}` : <Na />}</Kv>
          <Kv k="Socket">{txt(i.cpu.socket)}</Kv>
          <Kv k="Virtualizzazione">{yn(i.cpu.virtualization, "Abilitata", "Disabilitata")}</Kv>
          <Kv k="Utilizzo ora" hint="cpu_usage">{live ? pct(live.cpu_pct, 0) : <Na />}</Kv>
        </Card>

        <Card title={i.gpus.length > 1 ? "Schede video" : "Scheda video"}>
          {i.gpus.length === 0 ? <Na why={winOnly ? "disponibile solo su Windows" : "nessuna scheda rilevata"} /> : i.gpus.map((g, k) => (
            <div key={k} style={{ marginBottom: k < i.gpus.length - 1 ? 14 : 0 }}>
              <strong>{g.name}</strong> {g.is_integrated && <Badge kind="info">integrata</Badge>}
              <Kv k="Produttore">{txt(g.vendor)}</Kv>
              <Kv k="Driver" hint="driver">{g.driver_version ? `${g.driver_version}${g.driver_date_ms ? ` · ${date(g.driver_date_ms)}` : ""}` : <Na />}</Kv>
              <Kv k="Memoria video" hint="vram">{g.vram_bytes ? bytes(g.vram_bytes, 0) : g.adapter_ram ? <>{bytes(g.adapter_ram, 0)} <Badge kind="warn" title="Windows limita questo contatore a 4 GB per le schede moderne">può essere sottostimata</Badge></> : <Na />}</Kv>
              <Kv k="Schermo">{g.h_res && g.v_res ? `${g.h_res}×${g.v_res}${g.refresh_hz ? ` a ${g.refresh_hz} Hz` : ""}` : <Na />}</Kv>
              <Kv k="Stato">{txt(g.status)}</Kv>
            </div>
          ))}
        </Card>

        <Card title="Memoria RAM" hint="ram_usage">
          <Kv k="Totale">{i.memory.total_bytes ? bytes(i.memory.total_bytes, 1) : <Na />}</Kv>
          <Kv k="Slot">{i.memory.slots != null ? `${i.memory.modules.length} occupati su ${i.memory.slots}` : <Na why="numero di slot non esposto" />}</Kv>
          <Kv k="Capacità massima supportata">{i.memory.max_kb ? bytes(i.memory.max_kb * 1024, 0) : <Na />}</Kv>
          {i.memory.modules.length === 0 ? <p className="dim sm">Dettaglio dei moduli non disponibile.</p> : (
            <div className="scroll-x"><table className="t"><thead><tr><th>Slot</th><th>Tipo</th><th className="num">Capacità</th><th className="num">Velocità</th><th>Produttore / modello</th></tr></thead>
              <tbody>{i.memory.modules.map((m, k) => (
                <tr key={k}><td>{m.slot || m.bank || DASH}</td><td>{m.smbios_type != null ? RAM_TYPE[m.smbios_type] ?? `tipo ${m.smbios_type}` : DASH}</td><td className="num">{m.capacity ? bytes(m.capacity, 0) : DASH}</td><td className="num">{m.configured || m.speed ? `${m.configured ?? m.speed} MT/s` : DASH}</td><td>{[m.manufacturer, m.part].filter(Boolean).join(" ") || DASH}</td></tr>
              ))}</tbody></table></div>
          )}
        </Card>

        <Card title="Scheda madre e BIOS" hint="bios">
          <Kv k="Scheda madre">{i.board.manufacturer || i.board.product ? `${i.board.manufacturer} ${i.board.product}`.trim() : <Na />}</Kv>
          <Kv k="Computer">{i.os.manufacturer || i.os.model ? `${i.os.manufacturer} ${i.os.model}`.trim() : <Na />}</Kv>
          <Kv k="Tipo">{i.os.is_laptop == null ? <Na /> : i.os.is_laptop ? "Portatile" : "Fisso"}</Kv>
          <Kv k="BIOS">{i.board.bios_vendor || i.board.bios_version ? `${i.board.bios_vendor} ${i.board.bios_version}`.trim() : <Na />}</Kv>
          <Kv k="Data BIOS">{i.board.bios_date_ms ? date(i.board.bios_date_ms) : <Na />}</Kv>
          <p className="dim sm" style={{ marginTop: 8 }}>Cobalto non aggiorna mai il BIOS: è un'operazione rischiosa da fare a mano dal sito del produttore.</p>
        </Card>
      </div>

      <Card title="Dischi" hint="smart" subtitle="Stato di salute e contatori, quando il disco li espone.">
        {i.disks.length === 0 ? <Na why={winOnly ? "disponibile solo su Windows" : "nessun disco fisico rilevato"} /> : (
          <div className="scroll-x"><table className="t"><thead><tr><th>Disco</th><th>Tipo</th><th className="num">Capacità</th><th>Salute</th><th className="num">Temperatura</th><th className="num">Usura</th><th className="num">Ore accesi</th></tr></thead>
            <tbody>{i.disks.map((d) => (
              <tr key={d.number}>
                <td><strong>{d.name || `Disco ${d.number}`}</strong><div className="faint sm">{[d.bus, d.firmware && `firmware ${d.firmware}`].filter(Boolean).join(" · ")}</div></td>
                <td>{d.media && d.media !== "Unspecified" ? d.media : <Na />}</td>
                <td className="num">{bytes(d.size, 0)}</td>
                <td>{(() => { const h = diskHealth(d.health); return h ? <Badge kind={h.kind} title="Stato dichiarato da Windows">{h.label}</Badge> : <Na />; })()}</td>
                <td className="num">{d.temp != null ? temp(d.temp) : <Na />}</td>
                <td className="num">{d.wear != null ? pct(d.wear, 0) : <Na />}</td>
                <td className="num">{d.poh != null ? num(d.poh) : <Na />}</td>
              </tr>))}</tbody></table></div>
        )}
        {i.predict_error && <p className="dim sm" style={{ marginTop: 8 }}>Previsione di guasto: {i.predict_error}</p>}
        {note("storage").map((n, k) => <p key={k} className="dim sm">{n.message}</p>)}
      </Card>

      <div className="grid g2">
        <Card title="Volumi">
          {i.volumes.length === 0 ? <Na /> : <div className="scroll-x"><table className="t"><thead><tr><th>Unità</th><th>File system</th><th className="num">Totale</th><th className="num">Libero</th></tr></thead>
            <tbody>{i.volumes.map((v) => <tr key={v.mount}><td>{v.mount} {v.label && <span className="faint">{v.label}</span>}</td><td>{v.fs || DASH}</td><td className="num">{bytes(v.total_bytes, 0)}</td><td className="num">{bytes(v.free_bytes)} <span className="faint">({pct(freePct(v.total_bytes, v.free_bytes), 0)})</span></td></tr>)}</tbody></table></div>}
        </Card>
        <Card title="Alimentatore" hint="psu" subtitle="Non è rilevabile via software: inseriscilo tu.">
          {isLocal ? (
            <div style={{ display: "grid", gap: 10 }}>
              <label className="field">Modello<input type="text" value={psuModel ?? device?.psu_model ?? ""} onChange={(e) => setPsuModel(e.target.value)} placeholder="es. Corsair RM750x" maxLength={80} /></label>
              <label className="field">Potenza (W)<input type="number" min={0} max={3000} value={psuW ?? (device?.psu_watts != null ? String(device.psu_watts) : "")} onChange={(e) => setPsuW(e.target.value)} /></label>
              <div><Btn variant="primary" onClick={savePsu} busy={busy === "psu"}>Salva</Btn></div>
            </div>
          ) : <><Kv k="Modello">{txt(device?.psu_model)}</Kv><Kv k="Potenza">{device?.psu_watts ? `${device.psu_watts} W` : <Na />}</Kv></>}
        </Card>
        <Card title="Sistema operativo">
          <Kv k="Windows">{txt(i.os.caption)}</Kv>
          <Kv k="Versione / build">{i.os.version ? `${i.os.version} (build ${i.os.build})` : <Na />}</Kv>
          <Kv k="Architettura">{txt(i.os.arch)}</Kv>
          <Kv k="Installato il">{i.os.install_ms ? date(i.os.install_ms) : <Na />}</Kv>
          <Kv k="Acceso da" hint="uptime">{i.os.last_boot_ms ? uptime(i.os.last_boot_ms) : <Na />}</Kv>
        </Card>
        <Card title="Rete">
          {i.network.length === 0 ? <Na why={winOnly ? "disponibile solo su Windows" : undefined} /> : i.network.map((n, k) => (
            <Kv key={k} k={n.name}>{n.desc}{n.speed_bps ? ` · ${bytes(n.speed_bps / 8, 0)}/s di collegamento` : ""} <Badge kind={n.status.toLowerCase() === "up" ? "ok" : "na"}>{n.status || "?"}</Badge></Kv>
          ))}
        </Card>
      </div>
      {i.disks.length === 0 && i.gpus.length === 0 && !i.is_windows && <Empty title="Dettagli hardware non disponibili in questo ambiente">Apri Cobalto su Windows per l'inventario completo.</Empty>}
    </div>
  );
}
