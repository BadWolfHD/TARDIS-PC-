/** Mappa a blocchi (treemap «squarified»): l'area di ogni blocco è proporzionale al peso reale. Nessun valore inventato. */
export interface TmRect<T> { item: T; x: number; y: number; w: number; h: number }

export function squarify<T extends { value: number }>(input: T[], width: number, height: number): TmRect<T>[] {
  const items = input.filter((i) => Number.isFinite(i.value) && i.value > 0).sort((a, b) => b.value - a.value);
  const total = items.reduce((s, i) => s + i.value, 0);
  if (!items.length || total <= 0 || width <= 0 || height <= 0) return [];
  const scale = (width * height) / total;
  const out: TmRect<T>[] = [];
  let x = 0, y = 0, w = width, h = height;
  let row: { item: T; area: number }[] = [];

  const worst = (r: { area: number }[], side: number) => {
    const s = r.reduce((a, b) => a + b.area, 0);
    const mx = Math.max(...r.map((q) => q.area));
    const mn = Math.min(...r.map((q) => q.area));
    return Math.max((side * side * mx) / (s * s), (s * s) / (side * side * mn));
  };
  const flush = () => {
    if (!row.length) return;
    const s = row.reduce((a, b) => a + b.area, 0);
    if (w >= h) {
      const rw = s / h; // colonna a sinistra, larga rw
      let cy = y;
      for (const r of row) { const rh = r.area / rw; out.push({ item: r.item, x, y: cy, w: rw, h: rh }); cy += rh; }
      x += rw; w -= rw;
    } else {
      const rh = s / w; // riga in alto, alta rh
      let cx = x;
      for (const r of row) { const rw = r.area / rh; out.push({ item: r.item, x: cx, y, w: rw, h: rh }); cx += rw; }
      y += rh; h -= rh;
    }
    row = [];
  };

  for (const it of items) {
    const cell = { item: it, area: it.value * scale };
    const side = Math.min(w, h);
    if (!row.length || worst([...row, cell], side) <= worst(row, side)) row.push(cell);
    else { flush(); row.push(cell); }
  }
  flush();
  return out;
}
