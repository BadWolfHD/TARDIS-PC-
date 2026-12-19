import { useState } from "react";
import { call } from "../lib/api";
import { dateTime } from "../lib/format";
import { bytes } from "../lib/format";
import { useAction } from "../lib/store";
import type { CrashReport } from "../lib/types";
import { Badge, Btn, ErrorBox, Loading, Modal, Notice } from "./ui";
import { useEffect } from "react";

/** Dettaglio degli arresti anomali: codici di errore con il loro significato, riavvii imprevisti e file di dump. */
export function CrashModal({ onClose }: { onClose: () => void }) {
  const [r, setR] = useState<CrashReport | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const { busy, run } = useAction();
  const load = () => { setErr(null); call<CrashReport>("crashes_scan", { days: 90 }).then(setR).catch((e) => setErr(e instanceof Error ? e.message : String(e))); };
  useEffect(load, []); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <Modal title="Arresti anomali: cosa è successo" wide onClose={onClose} footer={<><Btn onClick={() => run("again", async () => load())} busy={busy === "again"}>Rileggi</Btn><Btn variant="primary" onClick={onClose}>Chiudi</Btn></>}>
      {err ? <ErrorBox error={err} onRetry={load} /> : !r ? <Loading label="Leggo il registro eventi di Windows (ultimi 90 giorni)…" /> : (
        <div style={{ display: "grid", gap: 12 }}>
          <Notice kind={r.bugchecks.length + r.power_losses.length === 0 ? "ok" : "warn"} title="Riepilogo">{r.summary}</Notice>
          {r.bugchecks.length > 0 && (
            <div>
              <strong>Schermate blu (BSOD)</strong>
              <table className="t"><thead><tr><th>Quando</th><th>Codice</th><th>Significato</th></tr></thead>
                <tbody>{r.bugchecks.map((b, i) => (
                  <tr key={i}><td>{dateTime(b.ms)}</td><td className="mono">{b.code}{b.name && <div className="faint sm">{b.name}</div>}</td><td>{b.meaning || <span className="dim">Codice non in elenco: cercalo su Microsoft.</span>}{b.area && <div><Badge kind="info">area probabile: {b.area}</Badge></div>}</td></tr>
                ))}</tbody></table>
            </div>
          )}
          {r.power_losses.length > 0 && <div><strong>Riavvii senza schermata blu ({r.power_losses.length})</strong><p className="dim sm" style={{ margin: "4px 0" }}>Il PC si è spento o riavviato di colpo: alimentazione, blocco totale o reset forzato. Date: {r.power_losses.slice(0, 8).map((m) => dateTime(m)).join(" · ")}{r.power_losses.length > 8 ? " …" : ""}</p></div>}
          {r.display_resets.length > 0 && <div><strong>Reset del driver video ({r.display_resets.length})</strong><p className="dim sm" style={{ margin: "4px 0" }}>Il driver della scheda video ha smesso di rispondere ed è stato riavviato da Windows. Date: {r.display_resets.slice(0, 8).map((m) => dateTime(m)).join(" · ")}{r.display_resets.length > 8 ? " …" : ""}</p></div>}
          {r.minidumps.length > 0 && <div><strong>File di dump salvati da Windows</strong><ul className="mini-list">{r.minidumps.slice(0, 10).map((d) => <li key={d.name} className="mono">{d.name} · {bytes(d.size)}{d.ms ? ` · ${dateTime(d.ms)}` : ""}</li>)}</ul></div>}
          <p className="dim sm">{r.note}</p>
          {r.errors.length > 0 && <p className="faint sm">Letture non riuscite: {r.errors.map(([k, v]) => `${k} (${v})`).join("; ")}</p>}
        </div>
      )}
    </Modal>
  );
}
