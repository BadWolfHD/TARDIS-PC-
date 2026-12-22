import { useEffect, useState } from "react";
import { BarList, Treemap } from "../components/charts";
import { RestorePointBar } from "../components/RestorePoint";
import { Badge, Bar, Btn, Card, ErrorBox, Hint, Loading, Na, Notice, Tabs } from "../components/ui";
import { call } from "../lib/api";
import { bytes, duration, freePct, pct, temp } from "../lib/format";
import { useAction, useApp, useCall } from "../lib/store";
import { diskHealth } from "../lib/disks";
import type { InventoryResponse, StorageScan } from "../lib/types";
import { DeepClean } from "./Cleaner";
import { PageVoice } from "../components/PageVoice";
import { storageVoice } from "../lib/pageVoice";

type Tab = "overview" | "clean";

export default function Storage({ param }: { param?: string }) {
  const { deviceId, isLocal } = useApp();
  const inv = useCall<InventoryResponse>("inventory_get", { device_id: deviceId });
  const [tab, setTab] = useState<Tab>(param === "clean" ? param : "overview");
  // «Pulisci» dall'icona vicino all'orologio apre la pulizia anche se la pagina era già aperta.
  useEffect(() => {
    if (param === "clean") setTab("clean");
  }, [param]);
  const { busy, run } = useAction();
  const [path, setPath] = useState("");
  const [res, setRes] = useState<StorageScan | null>(null);
  const i = inv.data?.inventory;
  const voice = i ? storageVoice(i.volumes, (n) => bytes(n, 0)) : { say: "Leggo i dischi…", tone: "busy" as const };

  const analyze = (p: string) => run("scan", async () => { const r = await call<StorageScan>("storage_analyze", { path: p }); setRes(r); setPath(r.path); });

  return (
    <div className="page">
      <PageVoice title="Archiviazione" color="var(--t-orange)" voice={voice}
        action={voice.primary === "clean" && isLocal && tab !== "clean" ? { label: "Fai pulizia", onClick: () => setTab("clean") } : undefined} />
      {isLocal && <Tabs<Tab> value={tab} onChange={setTab} tabs={[{ id: "overview", label: "Panoramica" }, { id: "clean", label: "Pulizia profonda" }]} />}
      {isLocal && tab !== "overview" && <Card><RestorePointBar /></Card>}
      {isLocal && tab === "clean" && <DeepClean />}
      {(tab === "overview" || !isLocal) && (<>
      <div className="grid g2">
        <Card title="Volumi" hint="disk_space">
          {!i ? (inv.error ? <ErrorBox error={inv.error} /> : <Loading />) : i.volumes.filter((v) => !v.removable).map((v) => {
            const f = freePct(v.total_bytes, v.free_bytes);
            return <div key={v.mount} style={{ marginBottom: 12 }}><div className="row"><strong>{v.mount}</strong><span className="dim sm">{v.label}{v.fs && ` · ${v.fs}`}</span><span className="spacer" /><span className="sm">{bytes(v.free_bytes)} liberi di {bytes(v.total_bytes, 0)} ({pct(f, 0)})</span></div><Bar value={f == null ? null : 100 - f} kind={f != null && f < 10 ? "crit" : f != null && f < 15 ? "warn" : "accent"} /></div>;
          })}
        </Card>
        <Card title="Stato dei dischi" hint="smart">
          {!i ? <Loading /> : i.disks.length === 0 ? <Na why={i.is_windows ? "Windows non ha restituito dischi" : "disponibile solo su Windows"} /> : i.disks.map((d) => {
            const v = inv.data?.disk_verdicts?.find((x) => x.number === d.number);
            return (
              <div key={d.number} style={{ marginBottom: 12, display: "grid", gap: 6 }}>
                <div className="row"><strong>{d.name || `Disco ${d.number}`}</strong><Badge kind="info">{d.media && d.media !== "Unspecified" ? d.media : "tipo n.d."}</Badge>{(() => { const h = diskHealth(d.health); return h && <Badge kind={h.kind} title="Stato dichiarato da Windows">{h.label}</Badge>; })()}<span className="dim sm">{bytes(d.size, 0)}{d.temp != null && ` · ${temp(d.temp)}`}{d.wear != null && ` · usura ${pct(d.wear, 0)}`}</span></div>
                {v && (
                  <div className={`disk-verdict ${v.level}`}>
                    <div className="dv-head"><Badge kind={v.level === "ok" ? "ok" : v.level === "warn" ? "warn" : v.level === "crit" ? "crit" : "info"}>{v.level === "ok" ? "Tutto regolare" : v.level === "warn" ? "Da tenere d'occhio" : v.level === "crit" ? "Serve attenzione" : "Non valutabile"}</Badge></div>
                    <span>{v.sentence}</span>
                    {v.reasons.length > 0 && <ul className="plain sm">{v.reasons.map((r) => <li key={r}>{r}</li>)}</ul>}
                    {v.not_reported.length > 0 && <span className="faint sm">Il disco non comunica: {v.not_reported.join(", ")}. Non è un problema, ma Cobalto non può giudicarlo.</span>}
                  </div>
                )}
              </div>
            );
          })}
          {i && i.disks.length > 0 && <p className="faint sm">Il giudizio usa solo ciò che il disco dichiara a Windows. Non prevede quanto durerà: nessun programma può farlo davvero.</p>}
        </Card>
      </div>

      {isLocal && (
        <>
          <Card title="Cosa occupa spazio" subtitle="Sola lettura, al massimo 25 secondi." actions={<><input type="text" value={path} onChange={(e) => setPath(e.target.value)} placeholder="Cartella (vuoto = la tua cartella utente)" style={{ width: 300 }} className="mono" /><Btn variant="primary" onClick={() => analyze(path)} busy={busy === "scan"}>Analizza</Btn></>}>
            {!res ? <p className="dim">Scegli una cartella e premi «Analizza». Puoi entrare in una sottocartella cliccandola.</p> : (
              <div style={{ display: "grid", gap: 14 }}>
                <p className="dim sm"><span className="mono">{res.path}</span> · {bytes(res.total_bytes)} in {res.scanned_files.toLocaleString("it-IT")} file · {duration(res.elapsed_ms / 1000)}{res.partial && <Badge kind="warn" title="L'analisi si è fermata al limite di tempo">risultato parziale</Badge>}</p>
                <Treemap fmt={(v) => bytes(v)} onOpen={(p) => analyze(p)} items={res.entries.filter((e) => e.bytes != null && e.bytes > 0).slice(0, 40).map((e) => ({ id: e.path, label: e.name, value: e.bytes ?? 0, dir: e.is_dir, sub: e.is_dir ? `${e.files.toLocaleString("it-IT")} file` : undefined }))} />
                {res.entries.some((e) => e.bytes == null) && <p className="faint sm">Alcune voci non sono state misurate entro il tempo limite e non compaiono nella mappa.</p>}
                <BarList fmt={(v) => bytes(v)} items={res.entries.filter((e) => e.bytes != null).slice(0, 15).map((e) => ({ label: e.name, value: e.bytes ?? 0, sub: e.is_dir ? `${e.files.toLocaleString("it-IT")} file` : undefined }))} />
                <div className="row">{res.entries.filter((e) => e.is_dir).slice(0, 10).map((e) => <button key={e.path} className="chip" onClick={() => analyze(e.path)}>↳ {e.name}</button>)}</div>
                {res.big_files.length > 0 && <div><strong>File più grandi</strong><table className="t"><tbody>{res.big_files.slice(0, 10).map((f) => <tr key={f.path}><td className="mono" style={{ wordBreak: "break-all" }}>{f.path}</td><td className="num">{bytes(f.bytes)}</td></tr>)}</tbody></table></div>}
              </div>
            )}
          </Card>
          <Notice kind="info" fold title="Vuoi liberare spazio?">Apri «Pulizia profonda» per Windows, browser e cache. La pulizia di un singolo gioco è nella pagina del gioco, in «Giochi». Ogni voce mostra lo spazio reale e chiede conferma.</Notice>
        </>
      )}
      <p className="faint sm"><Hint id="hdd_ssd" /> Windows su SSD rende avvio e programmi molto più rapidi.</p>
      </>)}
    </div>
  );
}
