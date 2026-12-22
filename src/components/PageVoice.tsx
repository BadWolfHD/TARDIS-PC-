import type { CSSProperties, ReactNode } from "react";
import type { Voice } from "../lib/pageVoice";
import { Say } from "./Assistant";
import { CobaltoMark } from "./Logo";

export interface VoiceAction { label: string; onClick: () => void; busy?: boolean; disabled?: boolean; title?: string }

/** Testa di pagina: il nome in piccolo, la frase di Cobalto in grande, al più un pulsante. Prende il posto di PageHeader. */
export function PageVoice({ title, voice, action, extra, color }: {
  title: string;
  voice: Voice;
  /** Il pulsante principale: c'è solo se la frase ne propone uno. */
  action?: VoiceAction;
  /** Azioni secondarie della pagina (già presenti prima), in stile chiaro. */
  extra?: ReactNode;
  /** Colore della sezione (var(--t-…)). */
  color: string;
}) {
  const busy = voice.tone === "busy";
  return (
    <header className={`hero page-voice v-${voice.tone}`} style={{ "--hc": color } as CSSProperties} aria-live="polite">
      <div className="pv-body">
        <h1 className="pv-title">
          <CobaltoMark mode={busy ? "beat" : "static"} className="pv-mark" />
          {title}
        </h1>
        <Say text={voice.say} className="pv-say" tag="p" />
        {voice.note && <p className="pv-note">{voice.note}</p>}
      </div>
      {(action || extra) && (
        <div className="pv-act">
          {extra}
          {action && (
            <button className="pill-btn solid" onClick={action.onClick} disabled={action.disabled || action.busy} title={action.title} aria-busy={action.busy || undefined}>
              {action.busy && <span className="spinner" aria-hidden />}
              {action.label}
            </button>
          )}
        </div>
      )}
    </header>
  );
}

/** La stessa voce in piccolo, dentro una scheda (pulizia): frase, riga sotto, pulsante. */
export function VoiceLine({ voice, action }: { voice: Voice; action?: VoiceAction }) {
  return (
    <div className={`voice-line v-${voice.tone}`} aria-live="polite">
      <CobaltoMark mode="static" className="vl-mark" />
      <div className="vl-body">
        <Say text={voice.say} className="vl-say" tag="p" />
        {voice.note && <p className="dim sm">{voice.note}</p>}
      </div>
      {action && (
        <button className="btn primary" onClick={action.onClick} disabled={action.disabled || action.busy} title={action.title}>
          {action.label}
        </button>
      )}
    </div>
  );
}
