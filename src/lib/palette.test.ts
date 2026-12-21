import { describe, expect, it } from "vitest";
import { fold, score, search, type PaletteItem } from "./palette";

const items: PaletteItem[] = [
  { id: "hardware", label: "Hardware", sub: "Cosa c'è dentro il tuo PC", group: "Il mio PC", keys: "cpu processore ram" },
  { id: "monitor", label: "Monitoraggio", sub: "Uso e temperature dal vivo", group: "Il mio PC", keys: "cpu temperature" },
  { id: "diagnosis", label: "Diagnosi", sub: "Perché i giochi laggano", group: "Home", keys: "lag lento" },
  { id: "storage", label: "Archiviazione", sub: "Dischi e pulizia profonda", group: "Il mio PC", keys: "ssd spazio" },
];

describe("ricerca rapida", () => {
  it("ignora maiuscole e accenti", () => {
    expect(fold("Perché È")).toBe("perche e");
    expect(search(items, "perche").map((x) => x.id)).toEqual(["diagnosis"]);
  });

  it("mette prima chi comincia con le lettere scritte", () => {
    expect(search(items, "mon")[0].id).toBe("monitor");
    expect(search(items, "dia")[0].id).toBe("diagnosis");
  });

  it("trova anche i sinonimi, dopo i nomi", () => {
    expect(search(items, "ssd").map((x) => x.id)).toEqual(["storage"]);
    const cpu = search(items, "cpu").map((x) => x.id);
    expect(cpu).toEqual(["hardware", "monitor"]);
  });

  it("richiede che ogni parola si trovi", () => {
    expect(search(items, "cpu temperature").map((x) => x.id)).toEqual(["monitor"]);
    expect(score(items[0], "hardware zzz")).toBe(0);
  });

  it("senza ricerca mostra le prime voci nell'ordine dato", () => {
    expect(search(items, "  ", 2).map((x) => x.id)).toEqual(["hardware", "monitor"]);
  });
});
