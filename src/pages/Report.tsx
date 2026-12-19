import { useRef } from "react";
import { Btn, Card, ErrorBox, Loading, Notice, PageHeader } from "../components/ui";
import { call } from "../lib/api";
import { useAction, useApp, useCall } from "../lib/store";

export default function Report() {
  const { deviceId, tzOffsetMin, info } = useApp();
  const rep = useCall<{ html: string; filename: string }>("report_build", { device_id: deviceId, tz_offset_min: tzOffsetMin });
  const { busy, run } = useAction();
  const frame = useRef<HTMLIFrameElement>(null);

  const print = () => {
    const w = frame.current?.contentWindow;
    if (w) {
      w.focus();
      w.print();
    }
  };
  const save = () => run("save", async () => { const r = await call<{ path: string }>("report_export", { device_id: deviceId, tz_offset_min: tzOffsetMin }); return r; }, (r) => `Rapporto salvato in: ${r.path}`);

  return (
    <div className="page">
      <PageHeader title="Report" subtitle="Rapporto sulla salute del PC: stato, problemi, misure non disponibili, driver e cronologia degli interventi. Contiene solo dati del PC selezionato." actions={<><Btn onClick={rep.reload} busy={rep.loading}>Rigenera</Btn><Btn onClick={save} busy={busy === "save"}>Salva come pagina web</Btn><Btn variant="primary" onClick={print} disabled={!rep.data}>Stampa o salva come PDF</Btn></>} />
      <Notice kind="info" fold title="Come ottenere un PDF">Premi «Stampa o salva come PDF» e, nella finestra di stampa di Windows, scegli «Microsoft Print to PDF» (o «Salva come PDF»). Il rapporto non lascia il tuo computer: resta nel file che scegli tu.{info && !info.is_windows ? " Il salvataggio automatico in Documenti è pensato per Windows." : ""}</Notice>
      <Card title="Anteprima" flush>
        {rep.error && !rep.data ? <div className="card-body"><ErrorBox error={rep.error} onRetry={rep.reload} /></div> : !rep.data ? <div className="card-body"><Loading label="Preparazione del rapporto…" /></div> : <iframe ref={frame} className="report" title="Anteprima del rapporto" srcDoc={rep.data.html} sandbox="allow-same-origin allow-modals" />}
      </Card>
    </div>
  );
}
