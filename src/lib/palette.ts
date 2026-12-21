// Ricerca rapida (Ctrl+K): trova una sezione, una spiegazione o un comando scrivendo qualche lettera.
// Logica pura, senza React: è coperta dai test in palette.test.ts.

export interface PaletteItem {
  id: string;
  label: string;
  /** Riga sotto il nome: cosa trovi aprendo la voce. */
  sub: string;
  /** Dove sta la voce («Il mio PC», «Spiegazioni», «Comando»…): compare a destra nel risultato. */
  group: string;
  /** Parole in più che la ricerca riconosce (sinonimi). */
  keys?: string;
}

/** Minuscole e senza accenti: «perché» si trova anche scrivendo «perche». */
export function fold(s: string): string {
  return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
}

/** Quanto bene la voce risponde alla ricerca: 0 = non risponde. Ogni parola scritta deve trovarsi da qualche parte. */
export function score(item: PaletteItem, query: string): number {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (words.length === 0) return 1;
  const label = fold(item.label);
  const labelWords = label.split(/[^a-z0-9]+/);
  const rest = fold(`${item.sub} ${item.keys ?? ""} ${item.group}`);
  let total = 0;
  for (const w of words) {
    if (label.startsWith(w)) total += 100;
    else if (labelWords.some((x) => x.startsWith(w))) total += 60;
    else if (label.includes(w)) total += 40;
    else if (rest.split(/[^a-z0-9]+/).some((x) => x.startsWith(w))) total += 20;
    else if (rest.includes(w)) total += 8;
    else return 0;
  }
  return total;
}

/** Le voci che rispondono, dalla migliore. A parità di punteggio resta l'ordine dato (sezioni prima delle spiegazioni). */
export function search<T extends PaletteItem>(items: T[], query: string, limit = 9): T[] {
  if (!query.trim()) return items.slice(0, limit);
  return items
    .map((it, i) => ({ it, i, s: score(it, query) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s || a.i - b.i)
    .slice(0, limit)
    .map((x) => x.it);
}
