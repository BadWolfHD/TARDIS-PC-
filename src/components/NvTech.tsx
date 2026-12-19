import { call } from "../lib/api";
import { useApp } from "../lib/store";
import type { NvCard, NvSources, NvStatus } from "../lib/types";
import { Badge, type Kind } from "./ui";

/** Etichetta breve: cosa risulta per questo gioco (o per la scheda, quando non c'è un gioco). */
function statusOf(c: NvCard): { label: string; kind: Kind; mark: string } {
  const s: NvStatus = c.status;
  if (s === "gpu_no") return { label: "Non sulla tua scheda", kind: "na", mark: "" };
  if (s === "present") return { label: "Trovato nel gioco", kind: "ok", mark: "ok" };
  if (s === "listed") return { label: "Indicato da fonte ufficiale", kind: "ok", mark: "ok" };
  if (s === "maybe") return { label: "Possibile", kind: "info", mark: "info" };
  if (s === "not_found") return { label: "Non trovato nei file", kind: "na", mark: "" };
  return c.gpu === "yes" ? { label: "La tua scheda lo supporta", kind: "ok", mark: "ok" } : { label: "Non determinabile", kind: "na", mark: "" };
}

const MODEL_TEXT: Record<string, string> = {
  transformer: "Libreria della generazione DLSS 4 (SDK 310 o successivo): può usare il modello transformer, se il gioco lo richiede.",
  cnn: "Libreria della generazione precedente (modello classico). Dall'app NVIDIA si può provare a forzare il modello più recente, se il gioco è tra quelli supportati.",
};

/** Una riga per tecnologia: si apre per vedere cosa fa, cosa è stato trovato e cosa impostare nel gioco. */
export function NvTechList({ cards }: { cards: NvCard[] }) {
  return (
    <div className="rows">
      {cards.map((c) => {
        const st = statusOf(c);
        return (
          <details key={c.id}>
            <summary>
              <span className={`mark ${st.mark}`} aria-hidden />
              <span className="r-main">
                <strong>{c.name}</strong>
                <span className="dim sm">{c.advice ? `Consigliato: ${c.advice.value}` : c.requirement}</span>
              </span>
              <span className="r-status"><Badge kind={st.kind}>{st.label}</Badge></span>
            </summary>
            <div className="r-body">
              <span>{c.what}</span>
              <span className="dim sm"><strong>Serve:</strong> {c.requirement}</span>
              {c.evidence.length > 0 && <ul className="mini-list">{c.evidence.map((e) => <li key={e} className="sm">{e}</li>)}</ul>}
              {c.model && <span className="dim sm">{MODEL_TEXT[c.model]}</span>}
              {c.status === "not_found" && <span className="dim sm">Cobalto ha cercato solo nei file del gioco: se non c'è, guarda comunque nel menu video, perché alcuni giochi caricano la libreria in altro modo.</span>}
              {c.advice && (
                <div className="advice">
                  <strong>Nel gioco imposta: {c.advice.value}</strong>
                  <span className="dim sm">{c.advice.why}</span>
                  <span className="faint sm">Dove: {c.where_to_set}</span>
                </div>
              )}
            </div>
          </details>
        );
      })}
    </div>
  );
}

/** Da dove vengono i dati, con le date: nessuna informazione senza fonte. */
export function NvSourcesNote({ s }: { s: NvSources }) {
  const { toast } = useApp();
  const open = (url: string) => call("open_url", { url }).catch((e) => toast(String(e), "err"));
  return (
    <p className="faint sm" style={{ margin: 0 }}>
      Requisiti delle schede: pagine ufficiali NVIDIA{" "}
      <button className="chip" onClick={() => open(s.dlss_url)}>DLSS</button>. Giochi con Reflex: elenco ufficiale NVIDIA copiato il {s.reflex_date}{" "}
      <button className="chip" onClick={() => open(s.reflex_url)}>Apri l'elenco</button>. L'elenco non è completo: se un gioco non c'è, non vuol dire che non abbia la tecnologia. Le librerie nei file del gioco sono lette in questo momento dal tuo PC.
    </p>
  );
}
