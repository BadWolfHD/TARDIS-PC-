import { useState } from "react";
import { BarList } from "../components/charts";
import { RestorePointBar } from "../components/RestorePoint";
import { Badge, Bar, Btn, Card, ErrorBox, Hint, Loading, Na, Notice, PageHeader, Tabs } from "../components/ui";
import { call } from "../lib/api";
import { bytes, duration, freePct, pct, temp } from "../lib/format";
import { useAction, useApp, useCall } from "../lib/store";
import type { InventoryResponse, StorageScan } from "../lib/types";
import { DeepClean, GameClean } from "./Cleaner";

type Tab = "overview" | "clean" | "games";

export default function Storage({ param }: { param?: string }) {
  const { deviceId, isLocal } = useApp();
  const inv = useCall<InventoryResponse>("inventory_get", { device_id: deviceId });
  const [tab, setTab] = useState<Tab>(param === "clean" || param === "games" ? param : "overview");
  const { busy, run } = useAction();
  const [path, setPath] = useState("");
  const [res, setRes] = useState<StorageScan | null>(null);
  const i = inv.data?.inventory;

  const analyze = (p: string) => run("scan", async () => { const r = await call<StorageScan>("storage_analyze", { path: p }); setRes(r); setPath(r.path); });

  return (
    <div className="page">
      <PageHeader title="Archiviazione" subtitle="Stato dei dischi, spazio occupato e pulizia profonda di Windows e dei giochi. L'app non elimina mai file personali." />
      {isLocal && <Tabs<Tab> value={tab} onChange={setTab} tabs={[{ id: "overview", label: "Panoramica" }, { id: "clean", label: "Pulizia profonda" }, { id: "games", label: "Giochi" }]} />}
      {isLocal && tab !== "overview" && <Card><RestorePointBar /></Card>}
      {isLocal && tab === "clean" && <DeepClean />}
      {isLocal && tab === "games" && <GameClean />}
      {(tab === "overview" || !isLocal) && (<>
      <div className="grid g2">
        <Card title="Volumi" hint="disk_space">
          {!i ? (inv.error ? <ErrorBox error={inv.error} /> : <Loading />) : i.volumes.filter((v) => !v.removable).map((v) => {
            const f = freePct(v.total_bytes, v.free_bytes);
            return <div key={v.mount} style={{ marginBottom: 12 }}><div className="row"><strong>{v.mount}</strong><span className="dim sm">{v.label}{v.fs && ` · ${v.fs}`}</span><span className="spacer" /><span className="sm">{bytes(v.free_bytes)} liberi di {bytes(v.total_bytes, 0)} ({pct(f, 0)})</span></div><Bar value={f == null ? null : 100 - f} kind={f != null && f < 10 ? "crit" : f != null && f < 15 ? "warn" : "accent"} /></div>;
          })}
        </Card>
        <Card title="Stato dei dischi" hint="smart">
          {!i ? <Loading /> : i.disks.length === 0 ? <Na why={i.is_windows ? "Windows non ha restituito dischi" : "disponibile solo su Windows"} /> : i.disks.map((d) => (
            <div key={d.number} style={{ marginBottom: 10 }}><div className="row"><strong>{d.name || `Disco ${d.number}`}</strong><Badge kind="info">{d.media && d.media !== "Unspecified" ? d.media : "tipo n.d."}</Badge>{d.health && <Badge kind={d.health.toLowerCase() === "healthy" ? "ok" : "crit"}>{d.health}</Badge>}</div>
              <div className="dim sm">{bytes(d.size, 0)}{d.temp != null && ` · ${temp(d.temp)}`}{d.wear != null && ` · usura ${pct(d.wear, 0)}`}</div></div>
          ))}
        </Card>
      </div>

      {isLocal && (
        <>
          <Card title="Cosa occupa spazio" subtitle="Analisi di una cartella (massimo 25 secondi). Sola lettura: nulla viene modificato." actions={<><input type="text" value={path} onChange={(e) => setPath(e.target.value)} placeholder="Cartella (vuoto = la tua cartella utente)" style={{ width: 300 }} className="mono" /><Btn variant="primary" onClick={() => analyze(path)} busy={busy === "scan"}>Analizza</Btn></>}>
            {!res ? <p className="dim">Scegli una cartella e premi «Analizza». Puoi entrare in una sottocartella cliccandola.</p> : (
              <div style={{ display: "grid", gap: 14 }}>
                <p className="dim sm"><span className="mono">{res.path}</span> · {bytes(res.total_bytes)} in {res.scanned_files.toLocaleString("it-IT")} file · {duration(res.elapsed_ms / 1000)}{res.partial && <Badge kind="warn" title="L'analisi si è fermata al limite di tempo">risultato parziale</Badge>}</p>
                <BarList fmt={(v) => bytes(v)} items={res.entries.filter((e) => e.bytes != null).slice(0, 15).map((e) => ({ label: e.name, value: e.bytes ?? 0, sub: e.is_dir ? `${e.files.toLocaleString("it-IT")} file` : undefined }))} />
                <div className="row">{res.entries.filter((e) => e.is_dir).slice(0, 10).map((e) => <button key={e.path} className="chip" onClick={() => analyze(e.path)}>↳ {e.name}</button>)}</div>
                {res.big_files.length > 0 && <div><strong>File più grandi</strong><table className="t"><tbody>{res.big_files.slice(0, 10).map((f) => <tr key={f.path}><td className="mono" style={{ wordBreak: "break-all" }}>{f.path}</td><td className="num">{bytes(f.bytes)}</td></tr>)}</tbody></table></div>}
              </div>
            )}
          </Card>
          <Notice kind="info" title="Vuoi liberare spazio?">Apri «Pulizia profonda» (Windows, browser, cache) o «Giochi» (log e cache dei singoli giochi): ogni voce mostra lo spazio reale e ti chiede conferma.</Notice>
        </>
      )}
      <p className="faint sm"><Hint id="hdd_ssd" /> Windows su SSD rende avvio e programmi molto più rapidi.</p>
      </>)}
    </div>
  );
}
