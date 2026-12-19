import { call } from "../lib/api";
import { useAction, useApp, useCall } from "../lib/store";
import type { TuneItem } from "../lib/types";
import { Badge, Btn, Card, ErrorBox, Loading, Modal } from "./ui";

const STATE: Record<TuneItem["state"], { label: string; kind: "ok" | "warn" | "info" | "na" }> = { ok: { label: "A posto", kind: "ok" }, suggest: { label: "Da controllare", kind: "warn" }, info: { label: "Informazione", kind: "info" }, unavailable: { label: "Non disponibile", kind: "na" } };

/** Controlli di configurazione (RAM XMP/EXPO e frequenza dello schermo): spiegano cosa risulta e come cambiarlo. Non modificano nulla da soli. */
export function TuningCard() {
  const { isLocal } = useApp();
  const t = useCall<TuneItem[]>(isLocal ? "tuning_scan" : null, {});
  return (
    <Card title="Controlli che non costano nulla" subtitle="Due impostazioni che spesso non sfruttano l'hardware che hai già pagato. Cobalto non le cambia: ti dice cosa risulta e come farlo." actions={<Btn onClick={t.reload} busy={t.loading}>Ricontrolla</Btn>}>
      {t.error && !t.data ? <ErrorBox error={t.error} onRetry={t.reload} /> : !t.data ? <Loading label="Leggo RAM e schermi…" /> : (
        <div style={{ display: "grid", gap: 14 }}>
          {t.data.map((it) => <TuneBody key={it.id} it={it} />)}
        </div>
      )}
    </Card>
  );
}

function TuneBody({ it }: { it: TuneItem }) {
  const { busy, run } = useAction();
  return (
    <div style={{ display: "grid", gap: 6 }}>
      <div className="row"><strong>{it.title}</strong><Badge kind={STATE[it.state].kind}>{STATE[it.state].label}</Badge></div>
      <p className="dim" style={{ margin: 0 }}>{it.summary}</p>
      {it.evidence.length > 0 && <ul className="mini-list sm">{it.evidence.map((e, i) => <li key={i}>{e}</li>)}</ul>}
      {it.steps.length > 0 && <ol className="mini-list sm" style={{ paddingLeft: 18 }}>{it.steps.map((s, i) => <li key={i}>{s}</li>)}</ol>}
      {it.setting && <div><Btn small onClick={() => run(`set-${it.id}`, () => call("open_windows_setting", { id: it.setting }), "Pagina aperta in Impostazioni di Windows.")} busy={busy === `set-${it.id}`}>Apri le impostazioni dello schermo</Btn></div>}
    </div>
  );
}

export function TuningModal({ item, onClose }: { item: TuneItem; onClose: () => void }) {
  return <Modal title={item.title} wide onClose={onClose} footer={<Btn variant="primary" onClick={onClose}>Chiudi</Btn>}><TuneBody it={item} /><p className="faint sm">Cobalto non cambia questa impostazione da solo: il BIOS e lo schermo si configurano a mano.</p></Modal>;
}
