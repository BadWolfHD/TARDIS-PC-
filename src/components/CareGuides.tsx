import { Badge } from "./ui";
import { useCall } from "../lib/store";
import type { CareGuide } from "../lib/types";

export const EVIDENCE: Record<CareGuide["evidence"], { label: string; text: string }> = {
  solida: { label: "Provato", text: "Si basa sulla fisica o su prove solide." },
  ragionevole: { label: "Pratica comune", text: "È ciò che consigliano di solito i produttori: ha senso, ma l'effetto esatto cambia da PC a PC." },
  limitata: { label: "Regola pratica", text: "Una regola di buon senso, non un dato: dipende molto dal modello e dall'uso." },
};

function Guide({ g }: { g: CareGuide }) {
  const ev = EVIDENCE[g.evidence];
  return (
    <details className="care">
      <summary>
        <span className="care-t">
          <strong>{g.title}</strong>
          <span className="dim sm">{g.summary}</span>
        </span>
        <Badge kind={g.evidence === "solida" ? "ok" : g.evidence === "ragionevole" ? "info" : "na"} title={ev.text}>{ev.label}</Badge>
      </summary>
      <div className="care-body">
        <h4>Quando</h4>
        <p className="sm">{g.when}</p>
        <h4>Come</h4>
        <ol className="sm">{g.how.map((t, i) => <li key={i}>{t}</li>)}</ol>
        <h4>Serve davvero?</h4>
        <p className="sm">{g.helps}</p>
        <p className="faint sm">{ev.label}: {ev.text}</p>
        <h4>Cosa fa Cobalto</h4>
        <p className="sm">{g.cobalto}</p>
        {g.link_page && <a className="chip" href={`#/${g.link_page}`}>Apri la pagina collegata</a>}
      </div>
    </details>
  );
}

/** Le guide di cura: quando, come e se aiutano davvero. I testi arrivano dal nucleo (e lì sono controllati da test). */
export function CareGuides() {
  const q = useCall<CareGuide[]>("care_guides", {});
  if (!q.data || q.data.length === 0) return null;
  return (
    <section className="care-list" aria-label="Guide di cura">
      <h2 className="shelf-title">Guide di cura</h2>
      <p className="dim sm">Cose che nessun programma può fare al posto tuo. Per ognuna: quando, come, e se aiuta davvero.</p>
      {q.data.map((g) => <Guide key={g.id} g={g} />)}
    </section>
  );
}
