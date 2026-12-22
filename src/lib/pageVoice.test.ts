import { describe, expect, it } from "vitest";
import { alPct, cleanVoice, gamingVoice, monitorVoice, optimizerVoice } from "./pageVoice";

describe("gamingVoice", () => {
  it("durante la registrazione dice cosa misura e propone di terminare", () => {
    const v = gamingVoice({ windows: true, recording: { game: "Valorant", elapsed: "3 min", fps: 143.6 }, last: null });
    expect(v).toEqual({ say: "Sto misurando Valorant.", note: "3 min · 144 FPS", tone: "busy", primary: "stop" });
  });
  it("senza FPS misurati la riga sotto ha solo il tempo", () => {
    expect(gamingVoice({ windows: true, recording: { game: "X", elapsed: "10 s", fps: null }, last: null }).note).toBe("10 s");
  });
  it("con una partita registrata la riassume e la apre", () => {
    expect(gamingVoice({ windows: true, recording: null, last: { game: "LoL", avgFps: 201.4 } })).toEqual({ say: "Ultima partita: LoL, 201 FPS medi.", tone: "ok", primary: "openLast" });
    expect(gamingVoice({ windows: true, recording: null, last: { game: "LoL", avgFps: null } }).say).toBe("Ultima partita: LoL.");
  });
  it("senza partite porta al modulo; fuori da Windows lo dice e basta", () => {
    expect(gamingVoice({ windows: true, recording: null, last: null })).toEqual({ say: "Misura una partita: ti dico cosa la rallenta.", tone: "idle", primary: "form" });
    expect(gamingVoice({ windows: false, recording: null, last: null })).toEqual({ say: "La misura funziona solo su Windows.", tone: "idle" });
  });
});

describe("optimizerVoice", () => {
  it("conta le cose applicabili e propone la prima", () => {
    expect(optimizerVoice({ windows: true, loaded: true, applicable: 3 })).toEqual({ say: "Ho 3 cose da migliorare.", tone: "todo", primary: "first" });
    expect(optimizerVoice({ windows: true, loaded: true, applicable: 1 }).say).toBe("Ho 1 cosa da migliorare.");
  });
  it("niente da fare, in attesa, fuori da Windows", () => {
    expect(optimizerVoice({ windows: true, loaded: true, applicable: 0 })).toEqual({ say: "Non c'è niente da ottimizzare.", tone: "ok" });
    expect(optimizerVoice({ windows: true, loaded: false, applicable: 0 })).toEqual({ say: "Ricontrollo ogni voce…", tone: "busy" });
    expect(optimizerVoice({ windows: false, loaded: true, applicable: 2 })).toEqual({ say: "Gli interventi funzionano solo su Windows.", tone: "idle" });
  });
});

const calm = { cpu: 12, ram: 40, cpuTemp: 48.4, gpuTemp: 51, cpuHigh: 90, gpuHigh: 83 };

describe("monitorVoice", () => {
  it("tutto tranquillo con i numeri veri sotto", () => {
    const { voice, alert } = monitorVoice(calm, null);
    expect(voice).toEqual({ say: "Tutto tranquillo.", note: "CPU 12% · RAM 40% · 48 °C", tone: "ok" });
    expect(alert).toBeNull();
  });
  it("senza temperatura non la scrive", () => {
    expect(monitorVoice({ ...calm, cpuTemp: null }, null).voice.note).toBe("CPU 12% · RAM 40%");
  });
  it("senza dati non inventa", () => {
    expect(monitorVoice({ cpu: null, ram: null, cpuTemp: null, gpuTemp: null, cpuHigh: null, gpuHigh: null }, null).voice).toEqual({ say: "Leggo i sensori…", tone: "busy" });
  });
  it("CPU calda prima di tutto, con i programmi", () => {
    const { voice, alert } = monitorVoice({ ...calm, cpu: 95, cpuTemp: 91 }, null);
    expect(voice).toEqual({ say: "La CPU scalda: 91 °C.", note: "Vicino alla soglia alta di questo modello.", tone: "todo", primary: "procs" });
    expect(alert).toBe("cpuTemp");
  });
  it("scheda video calda: nessun pulsante, l'elenco non mostra la scheda video", () => {
    const { voice } = monitorVoice({ ...calm, gpuTemp: 85 }, null);
    expect(voice).toEqual({ say: "La scheda video scalda: 85 °C.", note: "Vicino alla soglia alta di questo modello.", tone: "todo" });
  });
  it("CPU piena e RAM piena", () => {
    expect(monitorVoice({ ...calm, cpu: 88 }, null).voice).toEqual({ say: "La CPU è all'88%.", tone: "todo", primary: "procs" });
    expect(monitorVoice({ ...calm, ram: 93 }, null).voice).toEqual({ say: "La memoria è piena al 93%.", tone: "todo", primary: "procs" });
  });
  it("l'articolo segue il numero", () => {
    expect([alPct(95), alPct(88), alPct(80), alPct(11), alPct(1), alPct(8), alPct(18)]).toEqual(["al 95%", "all'88%", "all'80%", "all'11%", "all'1%", "all'8%", "al 18%"]);
  });
  it("non rimbalza attorno alla soglia: resta finché non scende di 5 punti", () => {
    expect(monitorVoice({ ...calm, cpu: 82 }, "cpu").alert).toBe("cpu");
    expect(monitorVoice({ ...calm, cpu: 79 }, "cpu").alert).toBeNull();
    expect(monitorVoice({ ...calm, cpu: 82 }, null).alert).toBeNull();
  });
  it("senza soglia del modello la temperatura non diventa un avviso", () => {
    expect(monitorVoice({ ...calm, cpuTemp: 99, cpuHigh: null }, null).alert).toBeNull();
  });
});

describe("cleanVoice", () => {
  const base = { usable: 5, count: 3, total: 2_400_000_000, size: "2,2 GB", unknown: false, blocked: false };
  it("dice quanto libera e propone di pulire", () => {
    expect(cleanVoice(base)).toEqual({ say: "Posso liberare circa 2,2 GB.", note: "3 voci scelte qui sotto.", tone: "todo", primary: "clean" });
    expect(cleanVoice({ ...base, count: 1 }).note).toBe("1 voce scelta qui sotto.");
  });
  it("con voci non stimabili dice «almeno», o niente numero", () => {
    expect(cleanVoice({ ...base, unknown: true }).say).toBe("Posso liberare almeno 2,2 GB.");
    expect(cleanVoice({ ...base, unknown: true, total: 0, size: "0 B" }).say).toBe("Posso fare spazio: alcune voci non si stimano.");
  });
  it("bloccata, niente scelto, già pulito: nessun pulsante", () => {
    expect(cleanVoice({ ...base, blocked: true })).toEqual({ say: "Prima chiudi il gioco.", tone: "idle" });
    expect(cleanVoice({ ...base, count: 0 })).toEqual({ say: "Scegli cosa pulire qui sotto.", tone: "idle" });
    expect(cleanVoice({ ...base, usable: 0, count: 0 })).toEqual({ say: "Qui è già tutto pulito.", tone: "ok" });
  });
});
