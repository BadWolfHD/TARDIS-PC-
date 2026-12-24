/**
 * Sottotitoli delle pagine: al massimo 8 parole. Le spiegazioni lunghe stanno nel pannello «?» (`help.ts`).
 * Un test controlla la lunghezza, così la regola non si perde col tempo.
 */
export const PAGE_SUB: Record<string, string> = {
  gaming: "Gli FPS veri mentre giochi.",
  lol: "Cali di FPS: causa e riparazione.",
  updates: "BIOS, driver e Windows: solo indicazioni.",
  monitor: "Misure dal vivo.",
  report: "La salute del PC, da stampare o salvare.",
  learn: "Ogni valore, in parole semplici.",
  nvidia: "Cosa sa fare la tua scheda.",
  maintenance: "Segna quando le fai, al resto penso io.",
  games: "Ottimizza un gioco, o torna com'era.",
  trends: "Temperature, dischi e batteria nel tempo.",
  storage: "Dischi, spazio e pulizia di Windows.",
  drivers: "Driver installati e Windows Update.",
  tidy: "File grandi, doppioni e programmi pesanti.",
  integrity: "I file di Windows sono a posto?",
  optimizer: "Interventi annullabili, solo con il tuo sì.",
};

/** Quante parole ha un testo (gli spazi in più non contano). */
export function words(s: string): number {
  return s.trim() ? s.trim().split(/\s+/).length : 0;
}
