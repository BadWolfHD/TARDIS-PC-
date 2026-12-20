import { describe, expect, it } from "vitest";
import { greeting, scoreWords } from "./greeting";

describe("saluto", () => {
  it("segue l'ora del giorno", () => {
    expect(greeting(5)).toBe("Buongiorno");
    expect(greeting(12)).toBe("Buongiorno");
    expect(greeting(13)).toBe("Buon pomeriggio");
    expect(greeting(17)).toBe("Buon pomeriggio");
    expect(greeting(18)).toBe("Buonasera");
    expect(greeting(21)).toBe("Buonasera");
    expect(greeting(22)).toBe("Ciao");
    expect(greeting(0)).toBe("Ciao");
    expect(greeting(4)).toBe("Ciao");
  });
  it("non si rompe con valori strani", () => {
    expect(greeting(Number.NaN)).toBe("Ciao");
    expect(greeting(26)).toBe("Ciao");
    expect(greeting(-3)).toBe("Buonasera"); // -3 → 21
  });
});

describe("parole per il voto", () => {
  it("non inventa un voto che manca", () => {
    expect(scoreWords(null)).toContain("non lo inventa");
  });
  it("sceglie la frase giusta per fascia", () => {
    expect(scoreWords(95)).toContain("ottima");
    expect(scoreWords(80)).toContain("buon voto");
    expect(scoreWords(60)).toContain("medio");
    expect(scoreWords(30)).toContain("basso");
  });
});
