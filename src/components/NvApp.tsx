import { useEffect, useState } from "react";
import { call } from "../lib/api";
import { errText, useApp } from "../lib/store";
import type { NvManualSetting } from "../lib/types";
import { Btn } from "./ui";

/** L'app NVIDIA è tra le app del menu Start? `null` = non ancora saputo (o non Windows): in quel caso il tasto non compare. */
function useNvApp(enabled: boolean): boolean | null {
  const [found, setFound] = useState<boolean | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    call<{ found: boolean }>("nvidia_app", { op: "find" })
      .then((r) => alive && setFound(r.found))
      .catch(() => alive && setFound(null));
    return () => { alive = false; };
  }, [enabled]);
  return found;
}

/** Le due voci del driver da cambiare a mano nell'app NVIDIA, con il percorso nell'app e, se Cobalto la trova, il tasto per aprirla. */
export function NvAppGuide({ settings, game }: { settings: NvManualSetting[]; game: string }) {
  const { toast } = useApp();
  const found = useNvApp(settings.length > 0);
  const [busy, setBusy] = useState(false);
  const open = async () => {
    setBusy(true);
    try { await call("nvidia_app", { op: "open" }); } catch (e) { toast(errText(e), "err"); } finally { setBusy(false); }
  };
  if (settings.length === 0) return null;
  return (
    <div style={{ display: "grid", gap: 10 }}>
      <p className="dim sm" style={{ margin: 0 }}>Cobalto non scrive nel driver NVIDIA: lo fa già l'app NVIDIA in modo ufficiale, anche per i giochi che hanno un profilo predefinito.</p>
      <ol className="mini-list" style={{ margin: 0, paddingLeft: 20 }}>
        <li>Apri l'app NVIDIA → <strong>Grafica</strong> → scheda <strong>Impostazioni programma</strong>.</li>
        <li>Scegli <strong>{game}</strong> nell'elenco a sinistra (se non c'è, aggiungilo).</li>
        <li>
          In <strong>Impostazioni driver</strong> cambia:
          <ul style={{ margin: "6px 0 0", paddingLeft: 18 }}>
            {settings.map((s) => (
              <li key={s.key} style={{ marginBottom: 6 }}>
                «{s.name}» → <strong>{s.value}</strong> <span className="faint sm">· {s.selected ? "consigliata nel tuo caso" : "facoltativa"}</span>
                <br /><span className="dim sm">{s.why}</span>
                {s.caution && <span className="sm" style={{ display: "block", color: "var(--warn)" }}>{s.caution}</span>}
              </li>
            ))}
          </ul>
        </li>
        <li>Per tornare indietro rimetti queste voci su «Globale».</li>
      </ol>
      {found === true && <div><Btn busy={busy} onClick={open}>Apri app NVIDIA</Btn></div>}
    </div>
  );
}
