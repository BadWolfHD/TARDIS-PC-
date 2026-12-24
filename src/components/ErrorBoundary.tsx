import { Component, type ReactNode } from "react";
import { Btn, Notice } from "./ui";

/**
 * Se una parte dell'interfaccia va in errore, mostra un messaggio al suo posto invece di svuotare tutta la finestra.
 * In App sta attorno alla sola pagina, così barra in alto e altre sezioni restano usabili; in main è l'ultima rete.
 */
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(e: unknown) {
    return { error: e instanceof Error ? e : new Error(String(e)) };
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div className="page">
        <Notice kind="crit" title="Questa parte di Cobalto si è interrotta">
          <p>Non è un problema del tuo PC. Puoi riprovare; se succede ancora, ricarica l'interfaccia.</p>
          <p className="dim sm">{error.message}</p>
          <p style={{ display: "flex", gap: 8 }}>
            <Btn variant="primary" onClick={() => this.setState({ error: null })}>Riprova</Btn>
            <Btn onClick={() => window.location.reload()}>Ricarica l'interfaccia</Btn>
          </p>
        </Notice>
      </div>
    );
  }
}
