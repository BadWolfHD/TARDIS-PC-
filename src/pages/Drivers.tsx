import { useState } from "react";
import { Badge, Btn, Card, Empty, ErrorBox, Kv, Loading, Na, Notice, PageHeader } from "../components/ui";
import { call } from "../lib/api";
import { ago, date, dateTime } from "../lib/format";
import { useAction, useApp, useCall } from "../lib/store";
import type { DriverScan, StabilityReport, UpdateScan } from "../lib/types";

export default function Drivers() {
  const { info, toast } = useApp();
  const drv = useCall<DriverScan | null>("drivers_get", {}, { every: 5000 });
  const upd = useCall<UpdateScan | null>("updates_get", {});
  const stab = useCall<StabilityReport | null>("stability_get", {});
  const { busy, run } = useAction();
  const [openCat, setOpenCat] = useState<string | null>(null);
  const d = drv.data;
  const openUrl = (url: string) => call("open_url", { url }).catch((e) => toast(String(e instanceof Error ? e.message : e), "err"));

  return (
    <div className="page">
      <PageHeader title="Driver & Windows" subtitle="Controllo in sola lettura. TARDIS PC non scarica né installa driver e non aggiorna mai il BIOS: ti porta ai siti ufficiali dei produttori." actions={<Btn onClick={() => run("drv", async () => { await call("drivers_scan", {}); await drv.reload(); }, "Scansione driver completata.")} busy={busy === "drv"} disabled={!info?.is_windows}>Riesegui la scansione</Btn>} />
      {info && !info.is_windows && <Notice kind="warn" title="Solo su Windows">Driver e Windows Update si leggono soltanto su Windows.</Notice>}

      <div className="grid g2">
        <Card title="Dispositivi con errori" hint="driver">
          {!d ? (info?.is_windows ? <Loading label="Scansione in corso…" /> : <Na />) : d.problems.length === 0 ? <p><Badge kind="ok">Gestione dispositivi non segnala errori</Badge></p> : (
            <div style={{ display: "grid", gap: 8 }}>{d.problems.map((p, i) => (
              <div key={i} className="check" style={{ cursor: "default" }}><div className="top"><strong>{p.name}</strong><Badge kind={p.is_real_problem ? "crit" : "info"}>{p.is_real_problem ? "problema reale" : "da sapere"}</Badge></div><span className="dim sm">{p.explanation}</span><span className="faint sm">{p.class} · codice {p.code ?? "?"}</span></div>
            ))}</div>
          )}
        </Card>
        <Card title="Windows Update" hint="windows_update" subtitle="La ricerca contatta Microsoft solo quando premi il pulsante e non scarica nulla.">
          <Kv k="Ultimo aggiornamento riuscito"><LastUpdate /></Kv>
          {upd.data ? (
            <>
              <Kv k="Ultima ricerca">{ago(upd.data.scanned_ms)} · verificata da {upd.data.verified_by}</Kv>
              {upd.data.error ? <Notice kind="warn" title="Ricerca non riuscita">{upd.data.error}</Notice> : upd.data.items.length === 0 ? <p><Badge kind="ok">Nessun aggiornamento in attesa</Badge></p> : (
                <table className="t"><thead><tr><th>Aggiornamento</th><th>Tipo</th></tr></thead><tbody>{upd.data.items.map((u, i) => <tr key={i}><td>{u.title}{u.kb && <span className="faint"> {u.kb}</span>}{u.reboot && <Badge kind="info">riavvio</Badge>}</td><td>{u.kind}{u.driver_manufacturer && <div className="faint sm">{u.driver_manufacturer}</div>}</td></tr>)}</tbody></table>
              )}
            </>
          ) : <p className="dim sm">Nessuna ricerca eseguita in questa sessione.</p>}
          <div style={{ marginTop: 10 }}><Btn onClick={() => run("upd", async () => { await call("updates_check", {}); await upd.reload(); }, "Ricerca completata.")} busy={busy === "upd"} disabled={!info?.is_windows}>Cerca aggiornamenti</Btn> <Btn onClick={() => openUrl("https://support.microsoft.com/it-it/windows")}>Assistenza Microsoft</Btn></div>
        </Card>
      </div>

      <Card title="Fonti ufficiali per i driver" subtitle="Scarica i driver solo da qui o dal sito del produttore del tuo PC. TARDIS PC apre solo domini ufficiali.">
        {!d ? <Na why="esegui la scansione" /> : d.sources.length === 0 ? <p className="dim">Nessuna fonte ufficiale individuata per questo hardware.</p> : (
          <div style={{ display: "grid", gap: 8 }}>{d.sources.map((s) => (
            <div key={s.url} className="row"><div style={{ flex: 1, minWidth: 220 }}><strong>{s.label}</strong><div className="dim sm">{s.note}</div></div><Btn small onClick={() => openUrl(s.url)}>Apri sito ufficiale</Btn></div>
          ))}</div>
        )}
      </Card>

      <Card title={`Driver installati${d ? ` (${d.total_drivers})` : ""}`} subtitle="Per categoria, con versione, data ed editore. Un driver non firmato è evidenziato." flush>
        {!d ? <div className="card-body"><Na /></div> : d.categories.map((c) => (
          <div key={c.id}>
            <button className="check" style={{ borderRadius: 0, border: 0, borderBottom: "1px solid var(--border)" }} onClick={() => setOpenCat(openCat === c.id ? null : c.id)}><div className="top"><strong>{c.label}</strong><span className="faint">{c.entries.length} {openCat === c.id ? "▲" : "▼"}</span></div></button>
            {openCat === c.id && <div className="scroll-x"><table className="t"><thead><tr><th>Dispositivo</th><th>Versione</th><th>Data</th><th>Editore</th><th>Firma</th></tr></thead><tbody>{c.entries.map((e, i) => <tr key={i}><td>{e.name}</td><td className="mono">{e.version || "—"}</td><td>{date(e.date_ms)}</td><td className="sm">{e.manufacturer || e.provider || "—"}</td><td>{e.signed == null ? <Na /> : e.signed ? <Badge kind="ok">firmato</Badge> : <Badge kind="warn">non firmato</Badge>}</td></tr>)}</tbody></table></div>}
          </div>
        ))}
        {d && d.notes.map((n, i) => <p key={i} className="dim sm card-body">{n}</p>)}
      </Card>

      <Card title="Stabilità del sistema" subtitle={stab.data ? `Eventi di Windows degli ultimi ${stab.data.days} giorni, letti ${ago(stab.data.scanned_ms)}` : "Eventi di errore registrati da Windows"} actions={<Btn small onClick={() => run("stab", async () => { await call("stability_scan", { days: 30 }); await stab.reload(); }, "Analisi completata.")} busy={busy === "stab"} disabled={!info?.is_windows}>Analizza gli ultimi 30 giorni</Btn>}>
        {stab.error && <ErrorBox error={stab.error} />}
        {!stab.data ? <Empty title="Analisi non ancora eseguita">Legge il registro eventi di Windows: errori hardware, arresti anomali, errori del disco e reset del driver video.</Empty> : (
          <>
            {[["Errori hardware (WHEA)", stab.data.whea, "whea"], ["Arresti anomali (bugcheck)", stab.data.bugcheck, "crash"], ["Riavvii imprevisti", stab.data.kernel_power, "crash"], ["Reset del driver video", stab.data.display_tdr, "crash"], ["Errori del disco", stab.data.disk, "smart"], ["Errori del file system", stab.data.ntfs, "smart"]].map(([label, ev, hint]) => {
              const e = ev as StabilityReport["whea"];
              return <Kv key={label as string} k={label as string} hint={hint as string}>{!e || e.count == null ? <Na why="registro non leggibile (potrebbe servire l'amministratore)" /> : e.count === 0 ? <Badge kind="ok">nessuno</Badge> : <><Badge kind="warn">{e.count}</Badge> ultimo {dateTime(e.last_ms)}{e.sample && <div className="faint sm">{e.sample}</div>}</>}</Kv>;
            })}
            {stab.data.errors.length > 0 && <p className="dim sm">{stab.data.errors.map(([k, v]) => `${k}: ${v}`).join(" · ")}</p>}
          </>
        )}
      </Card>
    </div>
  );
}

function LastUpdate() {
  const inv = useCall<{ inventory: { security: { last_update_ms: number | null; reboot_pending: boolean | null } } | null }>("inventory_get", {});
  const s = inv.data?.inventory?.security;
  if (!s) return <Na />;
  return (
    <>
      {s.last_update_ms ? `${date(s.last_update_ms)} (${ago(s.last_update_ms)})` : <Na />}
      {s.reboot_pending && <Badge kind="info">riavvio in sospeso</Badge>}
    </>
  );
}
