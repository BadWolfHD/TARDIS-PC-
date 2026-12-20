/** Saluto secondo l'ora locale (0–23). Senza nome: Cobalto non sa chi sei e non lo chiede. */
export function greeting(hour: number): string {
  if (!Number.isFinite(hour)) return "Ciao";
  const h = ((Math.floor(hour) % 24) + 24) % 24;
  if (h >= 5 && h < 13) return "Buongiorno";
  if (h >= 13 && h < 18) return "Buon pomeriggio";
  if (h >= 18 && h < 22) return "Buonasera";
  return "Ciao";
}

/** In una frase semplice, cosa vuol dire il voto. Non si inventa nulla: se manca il voto lo dice. */
export function scoreWords(score: number | null): string {
  if (score == null) return "Per dare un voto servono più misure: Cobalto non lo inventa.";
  if (score >= 90) return "Un voto alto: il PC è in ottima forma.";
  if (score >= 75) return "Un buon voto: il PC va bene, con qualche cosa da guardare.";
  if (score >= 55) return "Un voto medio: ci sono cose che vale la pena sistemare.";
  return "Un voto basso: ci sono problemi da guardare, partendo da «Cosa non va».";
}
