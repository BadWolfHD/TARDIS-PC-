import { describe, expect, it } from "vitest";
import { alPct, cleanVoice, gamingVoice, maintVoice, monitorVoice, nvidiaVoice, optimizerVoice, storageVoice, updatesVoice } from "./pageVoice";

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

const gb = (n: number) => `${Math.round(n / 1e9)} GB`;

describe("storageVoice", () => {
  const v = (mount: string, total: number, free: number, removable = false) => ({ mount, total_bytes: total, free_bytes: free, removable });
  it("guarda il disco di sistema", () => {
    expect(storageVoice([v("D:", 1e12, 1e10), v("C:", 5e11, 2e11)], gb)).toEqual({ say: "Spazio a posto: 200 GB liberi su C:.", tone: "ok" });
  });
  it("quasi pieno o in riempimento → pulizia", () => {
    expect(storageVoice([v("C:", 5e11, 3e10)], gb)).toEqual({ say: "Il disco C: è quasi pieno: 30 GB liberi.", tone: "todo", primary: "clean" });
    expect(storageVoice([v("C:", 5e11, 6e10)], gb)).toEqual({ say: "Il disco C: si sta riempiendo: 60 GB liberi.", tone: "todo", primary: "clean" });
  });
  it("senza C: usa il primo disco fisso; senza dischi lo dice", () => {
    expect(storageVoice([v("E:", 1e11, 5e10, true), v("/", 1e11, 5e10)], gb).say).toBe("Spazio a posto: 50 GB liberi su /.");
    expect(storageVoice([], gb)).toEqual({ say: "Non vedo dischi da misurare.", tone: "idle" });
  });
});

describe("updatesVoice", () => {
  const it_ = (label: string, status: "ok" | "check" | "info" | "unknown") => ({ label, status });
  it("conta quelli da controllare", () => {
    expect(updatesVoice([it_("BIOS", "check"), it_("Scheda video", "ok")])).toEqual({ say: "Da controllare: BIOS.", tone: "todo" });
    expect(updatesVoice([it_("BIOS", "check"), it_("Chipset", "check"), it_("Audio", "check"), it_("Rete", "check")])).toEqual({ say: "4 cose da controllare.", note: "BIOS, Chipset, Audio e altro.", tone: "todo" });
  });
  it("niente da controllare, o niente leggibile", () => {
    expect(updatesVoice([it_("BIOS", "ok"), it_("Windows", "info")])).toEqual({ say: "Niente di vecchio, per quello che vedo.", tone: "ok" });
    expect(updatesVoice([it_("BIOS", "unknown")])).toEqual({ say: "Qui non riesco a leggere le versioni.", tone: "idle" });
    expect(updatesVoice([it_("BIOS", "unknown"), it_("Windows", "info")]).say).toBe("Qui non riesco a leggere le versioni.");
    expect(updatesVoice([]).say).toBe("Qui non riesco a leggere le versioni.");
  });
});

describe("maintVoice", () => {
  const m = (title: string, state: "never" | "ok" | "due") => ({ title, state });
  it("dice cosa è scaduto", () => {
    expect(maintVoice([m("Pulizia della polvere", "due"), m("Backup", "ok")])).toEqual({ say: "È ora di: pulizia della polvere.", tone: "todo" });
    expect(maintVoice([m("Pulizia della polvere", "due"), m("Backup", "due")])).toEqual({ say: "2 cose da fare.", note: "Pulizia della polvere, Backup.", tone: "todo" });
  });
  it("in regola, o mai segnato niente", () => {
    expect(maintVoice([m("Backup", "ok"), m("Pasta termica", "never")])).toEqual({ say: "Manutenzione in regola.", tone: "ok" });
    expect(maintVoice([m("Backup", "never")])).toEqual({ say: "Segna l'ultima volta: il resto lo ricordo io.", tone: "idle" });
  });
});

describe("nvidiaVoice", () => {
  const caps = { is_nvidia: true, dlss_sr: "yes", frame_generation: "no", reflex: "yes" } as const;
  it("dice cosa supporta la scheda e il driver", () => {
    expect(nvidiaVoice({ name: "NVIDIA GeForce RTX 4070", driver: "566.36", caps })).toEqual({ say: "La tua RTX 4070 supporta DLSS e Reflex.", note: "Driver 566.36", tone: "ok" });
  });
  it("senza tecnologie note o senza NVIDIA", () => {
    expect(nvidiaVoice({ name: "GeForce GTX 1060", driver: null, caps: { ...caps, dlss_sr: "no", reflex: "unknown" } })).toEqual({ say: "Ti dico cosa attivare nei giochi.", tone: "idle" });
    expect(nvidiaVoice({ name: "Radeon", driver: null, caps: { ...caps, is_nvidia: false } })).toEqual({ say: "Qui non c'è una scheda NVIDIA.", tone: "idle" });
  });
});
