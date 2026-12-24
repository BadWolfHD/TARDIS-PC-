import { describe, expect, it } from "vitest";
import { doneTimeline, freedSince, monthStats, recordFreed, type KV } from "./savings";
import type { OptHistoryRow } from "./types";

const mem = (): KV => {
  const m = new Map<string, string>();
  return { get: (k) => m.get(k) ?? null, set: (k, v) => void m.set(k, v) };
};
const DEC = Date.UTC(2026, 11, 21, 12);
const row = (ts: number, status = "applicata"): OptHistoryRow => ({ id: ts, ts, action_id: "x", title: "x", status, backup_id: null, details: "" });

describe("spazio liberato", () => {
  it("non registra pulizie che non liberano niente o comandi che non sono pulizie", () => {
    const kv = mem();
    recordFreed("clean_run", { freed_bytes: 0 }, DEC, kv);
    recordFreed("inventory_get", { freed_bytes: 5 }, DEC, kv);
    recordFreed("clean_run", null, DEC, kv);
    recordFreed("optimizer_apply", { freed_bytes: null }, DEC, kv);
    expect(freedSince(0, kv)).toBe(0);
  });
  it("somma le pulizie vere", () => {
    const kv = mem();
    recordFreed("clean_run", { freed_bytes: 1e9 }, DEC, kv);
    recordFreed("optimizer_apply", { freed_bytes: 2e9 }, DEC + 1, kv);
    expect(freedSince(0, kv)).toBe(3e9);
    expect(freedSince(DEC + 1, kv)).toBe(2e9);
  });
  it("non si rompe con dati salvati rovinati", () => {
    const kv = mem();
    kv.set("cobalto.freed", "{non json");
    expect(freedSince(0, kv)).toBe(0);
    recordFreed("clean_run", { freed_bytes: 10 }, DEC, kv);
    expect(freedSince(0, kv)).toBe(10);
  });
});

describe("questo mese", () => {
  it("conta solo gli interventi applicati nel mese in corso", () => {
    const kv = mem();
    const lastMonth = Date.UTC(2026, 10, 28);
    const s = monthStats([row(DEC - 3600e3), row(DEC - 7200e3, "fallita"), row(lastMonth)], DEC, kv);
    expect(s.applied).toBe(1);
    const close = { ...row(DEC - 60e3), action_id: "close_process" };
    expect(monthStats([close], DEC, kv).applied).toBe(0); // chiudere un programma non è un intervento sul PC
  });
  it("spazio del mese e da quando si conta", () => {
    const kv = mem();
    recordFreed("clean_run", { freed_bytes: 7 }, Date.UTC(2026, 10, 30), kv);
    recordFreed("clean_run", { freed_bytes: 5 }, DEC - 1000, kv);
    const s = monthStats([], DEC, kv);
    expect(s.freed).toBe(5);
    expect(s.since).toBeNull(); // si contava già prima dell'inizio del mese
    const kv2 = mem();
    recordFreed("clean_run", { freed_bytes: 5 }, DEC - 1000, kv2);
    expect(monthStats([], DEC, kv2).since).toBe(DEC - 1000);
  });
});

describe("cosa ho fatto per te", () => {
  const NOW = new Date(2026, 11, 22, 15, 0).getTime();
  const at = (d: number, h: number) => new Date(2026, 11, d, h).getTime();
  const hist = (ts: number, title: string, status: string, action_id = "a"): OptHistoryRow => ({ id: ts, ts, action_id, title, status, backup_id: null, details: "" });

  it("raggruppa per giorno, dal più recente, con Oggi e Ieri", () => {
    const kv = mem();
    recordFreed("clean_run", { freed_bytes: 2e9 }, at(22, 10), kv);
    const days = doneTimeline([hist(at(21, 9), "Avvio più leggero", "applicata"), hist(at(15, 9), "Piano energetico", "ripristinata")], NOW, kv);
    expect(days.map((d) => d.label)).toEqual(["Oggi", "Ieri", "martedì 15 dicembre"]);
    expect(days[0].items).toEqual([{ ts: at(22, 10), kind: "clean", title: "Pulizia profonda di Windows", bytes: 2e9 }]);
    expect(days[1].items[0]).toMatchObject({ kind: "applied", title: "Avvio più leggero" });
    expect(days[2].items[0]).toMatchObject({ kind: "restored", title: "Piano energetico" });
  });
  it("lo spazio di un intervento va sulla sua riga, non su una riga di pulizia in più", () => {
    const kv = mem();
    recordFreed("optimizer_apply", { freed_bytes: 5e8 }, at(22, 10) + 400, kv);
    const days = doneTimeline([hist(at(22, 10), "Svuota la cache degli shader", "applicata")], NOW, kv);
    expect(days[0].items).toEqual([{ ts: at(22, 10), kind: "applied", title: "Svuota la cache degli shader", bytes: 5e8 }]);
  });
  it("nomi per ogni tipo di pulizia, anche quelle annotate prima di questa versione", () => {
    const kv = mem();
    kv.set("cobalto.freed", JSON.stringify([{ ts: at(22, 8), bytes: 1e6 }]));
    recordFreed("clean_game_run", { freed_bytes: 1e6 }, at(22, 9), kv);
    recordFreed("lol_clean_logs", { freed_bytes: 1e6 }, at(22, 10), kv);
    expect(doneTimeline([], NOW, kv)[0].items.map((i) => i.title)).toEqual(["Pulizia dei log di League of Legends", "Pulizia di un gioco", "Pulizia"]);
  });
  it("quelle non riuscite restano, segnate; niente oltre 60 giorni", () => {
    const kv = mem();
    const days = doneTimeline([hist(at(22, 9), "Servizio in manuale", "fallita"), hist(NOW - 61 * 864e5, "Vecchia", "applicata")], NOW, kv);
    expect(days).toHaveLength(1);
    expect(days[0].items[0].kind).toBe("failed");
  });
  it("vuota senza niente", () => {
    expect(doneTimeline([], NOW, mem())).toEqual([]);
  });
});
