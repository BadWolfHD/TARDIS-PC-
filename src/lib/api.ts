// Unico punto di contatto con il nucleo Rust.
// - Nell'app installata: comando Tauri `cobalto_call`.
// - In sviluppo nel browser: ponte HTTP locale (examples/devbridge.rs), mai incluso nell'installer.

import { FREED_CMDS, recordFreed } from "./savings";

export class CoreError extends Error {}

const BRIDGE = (import.meta.env.VITE_BRIDGE as string | undefined) ?? "http://127.0.0.1:1421";

export const inTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function call<T = unknown>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const r = await rawCall<T>(cmd, args);
  if (FREED_CMDS.includes(cmd)) recordFreed(cmd, r);
  return r;
}

async function rawCall<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  if (inTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      return (await invoke("cobalto_call", { cmd, args })) as T;
    } catch (e) {
      throw new CoreError(typeof e === "string" ? e : (e as Error)?.message ?? "Errore sconosciuto");
    }
  }
  let res: Response;
  try {
    res = await fetch(`${BRIDGE}/api/${cmd}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(args) });
  } catch {
    throw new CoreError("Il nucleo di Cobalto non risponde (ponte di sviluppo non avviato).");
  }
  const j = (await res.json()) as { ok: boolean; data?: T; error?: string };
  if (!j.ok) throw new CoreError(j.error ?? "Errore sconosciuto");
  return j.data as T;
}

/** Richieste di aprire una pagina che arrivano dall'icona vicino all'orologio o da un avviso (solo nell'app installata). */
export function onNavigate(cb: (hash: string) => void): () => void {
  if (!inTauri()) return () => {};
  let stopped = false;
  let unlisten: (() => void) | null = null;
  import("@tauri-apps/api/event").then(async ({ listen }) => {
    const u = await listen<{ hash: string }>("cobalto://navigate", (e) => {
      const h = e.payload?.hash;
      if (!stopped && typeof h === "string" && h.startsWith("#/")) cb(h);
    });
    if (stopped) u();
    else unlisten = u;
  }).catch((e) => console.error("Navigazione dall'icona non disponibile:", e));
  return () => {
    stopped = true;
    unlisten?.();
  };
}

/** Ascolta i campioni dal vivo. Nel browser di sviluppo usa il polling. Restituisce la funzione per annullare. */
export function onSample(cb: (s: import("./types").LiveSample) => void): () => void {
  let stopped = false;
  let unlisten: (() => void) | null = null;
  let timer: ReturnType<typeof setInterval> | null = null;
  const poll = async () => {
    try {
      const s = await call<import("./types").LiveSample | null>("live_latest");
      if (s && !stopped) cb(s);
    } catch {
      /* il nucleo può non essere pronto: si riprova al giro dopo */
    }
  };
  if (inTauri()) {
    import("@tauri-apps/api/event").then(async ({ listen }) => {
      const u = await listen<import("./types").LiveSample>("cobalto://sample", (e) => !stopped && cb(e.payload));
      if (stopped) u();
      else unlisten = u;
    }).catch((e) => console.error("Campioni dal vivo non disponibili:", e));
    void poll();
  } else {
    void poll();
    timer = setInterval(() => void poll(), 1000);
  }
  return () => {
    stopped = true;
    unlisten?.();
    if (timer) clearInterval(timer);
  };
}
