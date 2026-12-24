import { useState } from "react";
import { call } from "../lib/api";
import { copyText } from "../lib/clipboard";
import { errText, useApp } from "../lib/store";
import { Badge, Btn, Notice } from "./ui";

const WINGET = "winget install namazso.PawnIO";

/** Stato del driver PawnIO e, se manca, cosa fare. Cobalto non lo scarica né lo installa: lo decide l'utente. */
export function PawnIoRow({ pawnio }: { pawnio: boolean | null }) {
  if (pawnio === null) return <Badge kind="na" title="Si vede quando i sensori avanzati sono collegati">non verificabile</Badge>;
  return pawnio ? <Badge kind="ok">trovato</Badge> : <Badge kind="warn">non trovato</Badge>;
}

export function PawnIoHelp() {
  const { toast } = useApp();
  const [copied, setCopied] = useState(false);
  const copy = () => {
    void copyText(WINGET).then((ok) => { if (ok) { setCopied(true); setTimeout(() => setCopied(false), 1800); } else toast("Copia non riuscita: seleziona il testo a mano.", "err"); });
  };
  return (
    <Notice kind="info" title="Temperatura e consumi della CPU: serve il driver PawnIO">
      <p style={{ margin: "0 0 8px" }}>I sensori avanzati leggono la CPU e la scheda madre tramite PawnIO, un driver firmato che <b>Cobalto non scarica e non installa</b>. Senza, queste misure restano «non disponibili» (le altre funzionano).</p>
      <p style={{ margin: "0 0 8px" }}>Se vuoi, installalo tu dalla pagina ufficiale, oppure da Windows con <code>{WINGET}</code>. Dopo l'installazione chiudi e riapri Cobalto come amministratore.</p>
      <p className="dim sm" style={{ margin: "0 0 10px" }}>Attenzione: alcuni sistemi anti-cheat (per esempio FACEIT) hanno segnalato problemi con PawnIO. Se giochi online con anti-cheat rigidi, informati prima.</p>
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        <Btn small onClick={() => call("open_url", { url: "https://github.com/namazso/PawnIO.Setup/releases" }).catch((e) => toast(errText(e), "err"))}>Pagina ufficiale di PawnIO</Btn>
        <Btn small onClick={copy}>{copied ? "Copiato" : "Copia il comando winget"}</Btn>
      </div>
    </Notice>
  );
}
