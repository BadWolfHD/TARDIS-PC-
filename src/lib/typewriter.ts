/** I passi della frase di Cobalto «scritta a macchina»: una parola alla volta, o tutta subito con le animazioni calme. */
export function typeSteps(text: string, calm: boolean): string[] {
  const words = text.split(" ").filter(Boolean);
  if (calm || words.length <= 1) return [text];
  return words.map((_, i) => words.slice(0, i + 1).join(" "));
}
