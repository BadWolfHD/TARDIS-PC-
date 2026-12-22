import { useState } from "react";
import { Badge, Btn, Card, ErrorBox, Loading } from "../components/ui";
import { call } from "../lib/api";
import { date } from "../lib/format";
import { useAction, useApp, useCall } from "../lib/store";
import type { MaintItem, OverviewItem, UpdatesOverview } from "../lib/types";
import { PageVoice } from "../components/PageVoice";
import { updatesVoice } from "../lib/pageVoice";

const STATUS: Record<OverviewItem["status"], { kind: "ok" | "warn" | "info" | "na"; label: string }> = {
  ok: { kind: "ok", label: "A posto" },
  check: { kind: "warn", label: "Da controllare" },
  info: { kind: "info", label: "Informazione" },
  unknown: { kind: "na", label: "Non so" },
};

/** «5 anni fa», «8 mesi fa»: l'età si mostra solo se c'è una data vera. */
function age(y: number | null): string {
  if (y == null) return "";
  if (y < 1 / 12) return "questo mese";
  if (y < 1) return `${Math.round(y * 12)} mesi fa`;
  const n = Math.round(y * 10) / 10;
  return `${n % 1 === 0 ? n.toFixed(0) : n.toString().replace(".", ",")} ${n === 1 ? "anno" : "anni"} fa`;
}

function Row({ it, extra }: { it: OverviewItem; extra?: React.ReactNode }) {
  const [open, setOpen] = useState(false);
  const s = STATUS[it.status];
  return (
    <div className="upd-row">
      <span className="upd-label">{it.label}</span>
      <div className="upd-val">
        <span>
          {it.value ? <span className="mono">{it.value}</span> : <span className="dim">—</span>}
          {it.date_ms != null && <span className="dim"> · {date(it.date_ms)} ({age(it.age_years)})</span>}
        </span>
        <span className="dim sm">{it.note}</span>
        {open && it.details.length > 0 && <ul className="plain dim sm" style={{ margin: "4px 0 0", paddingLeft: 18, listStyle: "disc" }}>{it.details.map((d, i) => <li key={i}>{d}</li>)}</ul>}
      </div>
      <div className="upd-act">
        {it.status !== "info" && <Badge kind={s.kind}>{s.label}</Badge>}
        {extra}
        {it.details.length > 0 && <button className="chip" onClick={() => setOpen(!open)} aria-expanded={open}>{open ? "Nascondi" : "Dettagli"}</button>}
      </div>
    </div>
  );
}

export default function Updates() {
  const { info, toast } = useApp();
  const q = useCall<UpdatesOverview>("updates_overview", {}, { every: 20000 });
  const maint = useCall<MaintItem[]>("maintenance_get", {});
  const { busy, run } = useAction();
  const [pre, setPre] = useState(false);
  const d = q.data;
  const openUrl = (url: string) => call("open_url", { url }).catch((e) => toast(String(e instanceof Error ? e.message : e), "err"));
  const checked = maint.data?.find((m) => m.id === "updates");

  if (q.error && !d) return <div className="page"><ErrorBox error={String(q.error)} onRetry={q.reload} /></div>;
  if (!d) return <div className="page"><Loading label="Sto leggendo BIOS e driver…" /></div>;

  return (
    <div className="page">
      <PageVoice title="Aggiornamenti" color="var(--t-blue)" voice={updatesVoice(d.items)}
        extra={<button className="pill-btn" onClick={() => void run("scan", async () => { await call("drivers_scan", {}); await q.reload(); }, "Driver riletti.")} disabled={busy === "scan" || !info?.is_windows}>{busy === "scan" && <span className="spinner" aria-hidden />}Controlla ora</button>} />

      <Card>
        <div className="upd-list">
          {d.items.map((it) => (
            <Row
              key={`${it.id}:${it.label}`}
              it={it}
              extra={it.id === "windows" && (
                <Btn small onClick={() => run("upd", async () => { await call("updates_check", {}); await q.reload(); }, "Ricerca completata.")} busy={busy === "upd"} disabled={!info?.is_windows} title="Contatta Microsoft solo adesso, senza scaricare nulla">
                  Cerca su Windows Update
                </Btn>
              )}
            />
          ))}
        </div>
        {d.drivers_scanned_ms == null && <p className="dim sm">Chipset, audio e rete si leggono con «Controlla ora».</p>}
      </Card>

      <Card title="Aggiornare qualcosa?" subtitle={d.model ? `Il tuo modello: ${d.model}` : "Windows non ha dichiarato il modello: cercalo sull'etichetta del PC o della scheda madre."}>
        <div className="row" style={{ gap: 10, flexWrap: "wrap" }}>
          {d.official && <Btn variant="primary" onClick={() => openUrl(d.official!.url)}>Apri la pagina ufficiale del tuo modello</Btn>}
          {d.gpu_sources.map((s) => <Btn key={s.url} onClick={() => openUrl(s.url)}>{s.label}</Btn>)}
          <Btn onClick={() => setPre(!pre)} aria-expanded={pre}>Prima di aggiornare il BIOS</Btn>
          <a className="btn ghost" href="#/drivers">Elenco completo dei driver</a>
        </div>
        {pre && <ul className="plain dim sm" style={{ margin: "12px 0 0", paddingLeft: 18, listStyle: "disc" }}>{d.bios_precautions.map((p, i) => <li key={i}>{p}</li>)}</ul>}
        <div className="row" style={{ gap: 10, marginTop: 14 }}>
          <Btn small onClick={() => run("mark", async () => { await call("maintenance_mark", { id: "updates" }); await maint.reload(); }, "Segnato: controllo di oggi.")} busy={busy === "mark"}>Ho controllato oggi</Btn>
          <span className="dim sm">{checked?.last_ms ? `Ultimo controllo segnato: ${date(checked.last_ms)}` : "Nessun controllo segnato finora."}</span>
        </div>
      </Card>
    </div>
  );
}
