import { useState } from "react";
import { call } from "../lib/api";
import { copyText } from "../lib/clipboard";
import { useAction, useApp } from "../lib/store";
import { Btn, Card } from "./ui";

/** Crea il rapporto di diagnostica (senza nome utente né nome del PC) e lo copia negli appunti. */
export function useCopyReport() {
  const { toast } = useApp();
  const { busy, run } = useAction();
  const copy = () =>
    run("report-copy", async () => {
      const r = await call<{ text: string }>("diagnostic_report", {});
      if (await copyText(r.text)) toast("Rapporto copiato: incollalo dove chiedi aiuto.", "ok");
      else toast("Non riesco a usare gli appunti: apri Impostazioni → Privacy e trasparenza e copia il testo da lì.", "err");
      return r.text;
    });
  return { copy, busy: busy === "report-copy" };
}

/** Pulsante piccolo da affiancare a un messaggio di errore. */
export function CopyReportButton() {
  const { copy, busy } = useCopyReport();
  return <Btn small onClick={copy} busy={busy} title="Copia versione, sistema, stato delle scansioni ed errori recenti. Senza nome utente né nome del PC.">Copia rapporto per l'assistenza</Btn>;
}

export function DiagnosticReportCard() {
  const { run, busy } = useAction();
  const [text, setText] = useState<string | null>(null);
  const [path, setPath] = useState<string | null>(null);
  const { toast } = useApp();
  const make = (save: boolean) =>
    run(save ? "rep-save" : "rep-make", async () => {
      const r = await call<{ text: string; path?: string }>("diagnostic_report", { save });
      setText(r.text);
      setPath(r.path ?? null);
      if (!save && (await copyText(r.text))) toast("Rapporto copiato negli appunti.", "ok");
    });
  return (
    <Card title="Rapporto di diagnostica" subtitle="Se qualcosa non funziona, incolla questo testo a chi ti aiuta. Contiene versione, sistema, stato delle scansioni ed errori recenti; nome utente e nome del PC vengono oscurati. Non viene inviato da nessuna parte.">
      <div className="row">
        <Btn variant="primary" onClick={() => make(false)} busy={busy === "rep-make"}>Crea e copia</Btn>
        <Btn onClick={() => make(true)} busy={busy === "rep-save"}>Salva come file</Btn>
        {path && <span className="dim sm">Salvato in <span className="mono">{path}</span></span>}
      </div>
      {text && <pre className="code" style={{ marginTop: 12, maxHeight: 280, overflow: "auto" }}>{text}</pre>}
    </Card>
  );
}
