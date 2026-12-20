/** Navigazione «a telecomando»: dato l'elemento in focus e una direzione, sceglie il vicino più naturale.
 *  Funzione pura (solo rettangoli), così si prova senza browser. */
export interface Box { left: number; top: number; right: number; bottom: number }
export type Dir = "left" | "right" | "up" | "down";

const cx = (b: Box) => (b.left + b.right) / 2;
const cy = (b: Box) => (b.top + b.bottom) / 2;
/** Distanza fra due intervalli: 0 se si sovrappongono. */
const gap = (a1: number, a2: number, b1: number, b2: number) => Math.max(0, Math.max(a1, b1) - Math.min(a2, b2));

/** Indice del candidato migliore nella direzione data, o -1 se non c'è nulla in quella direzione.
 *  Conta di più restare allineati sull'altro asse che essere vicini: così «giù» scende nella stessa colonna. */
export function pickNext(cur: Box, cands: Box[], dir: Dir): number {
  const horizontal = dir === "left" || dir === "right";
  let best = -1;
  let bestScore = Infinity;
  cands.forEach((c, i) => {
    if (c === cur) return;
    const dMain = horizontal ? cx(c) - cx(cur) : cy(c) - cy(cur);
    const sign = dir === "right" || dir === "down" ? 1 : -1;
    if (dMain * sign <= 1) return; // non è in quella direzione
    const edge = horizontal
      ? dir === "right" ? c.left - cur.right : cur.left - c.right
      : dir === "down" ? c.top - cur.bottom : cur.top - c.bottom;
    const main = Math.max(0, edge) + 0.25 * Math.abs(dMain);
    const cross = horizontal ? gap(cur.top, cur.bottom, c.top, c.bottom) : gap(cur.left, cur.right, c.left, c.right);
    const crossCenter = Math.abs(horizontal ? cy(c) - cy(cur) : cx(c) - cx(cur));
    const score = main + 3 * cross + 0.5 * crossCenter;
    if (score < bestScore) {
      bestScore = score;
      best = i;
    }
  });
  return best;
}
