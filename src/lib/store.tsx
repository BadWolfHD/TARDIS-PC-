import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { call, onSample } from "./api";
import type { AppInfo, Device, LiveSample } from "./types";

export type ToastKind = "ok" | "err" | "info";
/** Sezioni facoltative della Dashboard attive di default (la Dashboard è volutamente snella). */
export const DEFAULT_DASH = ["improve", "live", "disks", "procs", "unavail"];

export interface Toast { id: number; kind: ToastKind; text: string }

interface AppCtx {
  info: AppInfo | null;
  infoError: string | null;
  devices: Device[];
  deviceId: string;
  device: Device | undefined;
  isLocal: boolean;
  setDeviceId: (id: string) => void;
  refreshDevices: () => Promise<void>;
  refreshInfo: () => Promise<void>;
  /** Il tema in uso adesso (con «Segui Windows» è quello di Windows). */
  theme: "dark" | "light";
  /** La scelta dell'utente. */
  themeMode: ThemeMode;
  setTheme: (t: ThemeMode) => void;
  accent: Accent;
  setAccent: (a: Accent) => void;
  /** Intensità delle animazioni: «vivid» (predefinita) o «calm» (più sobrie). Con «riduci animazioni» di Windows restano comunque quasi ferme. */
  anim: "vivid" | "calm";
  setAnim: (a: "vivid" | "calm") => void;
  hints: boolean;
  setHints: (v: boolean) => void;
  /** Sezioni facoltative mostrate nella Dashboard (id: improve, live, disks, procs, unavail). */
  dashSections: string[];
  setDashSections: (v: string[]) => void;
  steamOptIn: boolean;
  setSteamOptIn: (v: boolean) => void;
  /** Tutorial a schermo intero: si apre da solo al primo avvio (una volta) o quando lo chiede l'utente. */
  tutorialOpen: boolean;
  openTutorial: () => void;
  /** Chiude il tutorial e lo segna come visto (salvato in locale, nella cartella dei dati). */
  closeTutorial: () => void;
  toast: (text: string, kind?: ToastKind) => void;
  toasts: Toast[];
  dismissToast: (id: number) => void;
  tzOffsetMin: number;
}
interface LiveCtx { live: LiveSample | null; buf: LiveSample[] }

const AppContext = createContext<AppCtx | null>(null);
const LiveContext = createContext<LiveCtx>({ live: null, buf: [] });

export const useApp = (): AppCtx => {
  const c = useContext(AppContext);
  if (!c) throw new Error("useApp fuori da AppProvider");
  return c;
};
export const useLive = (): LiveCtx => useContext(LiveContext);

export function lsGet(k: string): string | null {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
}
export function lsSet(k: string, v: string) {
  try {
    localStorage.setItem(k, v);
  } catch {
    /* l'archiviazione del browser può non essere disponibile */
  }
}
export const errText = (e: unknown): string => (e instanceof Error ? e.message : String(e));

export type ThemeMode = "dark" | "light" | "system";
export const ACCENTS = ["cobalto", "viola", "acqua", "rosa"] as const;
export type Accent = (typeof ACCENTS)[number];
const systemTheme = (): "dark" | "light" => (typeof window !== "undefined" && window.matchMedia?.("(prefers-color-scheme: light)").matches ? "light" : "dark");
const readMode = (): ThemeMode => {
  const m = lsGet("cobalto.theme.mode") ?? lsGet("cobalto.theme");
  return m === "light" || m === "system" ? m : "dark";
};

export function AppProvider({ children }: { children: ReactNode }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [infoError, setInfoError] = useState<string | null>(null);
  const [devices, setDevices] = useState<Device[]>([]);
  const [deviceId, setDeviceIdState] = useState<string>("");
  // «Segui Windows» e il colore d'accento restano in questo PC: il nucleo accetta per il tema solo scuro o chiaro.
  const [themeMode, setThemeState] = useState<ThemeMode>(readMode);
  const [sysTheme, setSysTheme] = useState<"dark" | "light">(systemTheme);
  const theme = themeMode === "system" ? sysTheme : themeMode;
  const [accent, setAccentState] = useState<Accent>(() => {
    const a = lsGet("cobalto.accent");
    return (ACCENTS as readonly string[]).includes(a ?? "") ? (a as Accent) : "cobalto";
  });
  const [anim, setAnimState] = useState<"vivid" | "calm">(lsGet("cobalto.anim") === "calm" ? "calm" : "vivid");
  const [hints, setHintsState] = useState(true);
  const [dashSections, setDashState] = useState<string[]>(DEFAULT_DASH);
  const [steamOptIn, setSteamState] = useState(false);
  // null = impostazioni non ancora lette: finché non si sa, il tutorial non compare.
  const [tutorialDone, setTutorialDone] = useState<boolean | null>(null);
  const [tutorialManual, setTutorialManual] = useState(false);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [live, setLive] = useState<LiveSample | null>(null);
  const bufRef = useRef<LiveSample[]>([]);
  const [buf, setBuf] = useState<LiveSample[]>([]);
  const toastId = useRef(1);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  useEffect(() => {
    if (themeMode !== "system" || !window.matchMedia) return;
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    const on = () => setSysTheme(mq.matches ? "light" : "dark");
    on();
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, [themeMode]);
  useEffect(() => {
    document.documentElement.dataset.accent = accent;
  }, [accent]);
  useEffect(() => {
    document.documentElement.dataset.anim = anim;
  }, [anim]);

  const refreshInfo = useCallback(async () => {
    try {
      const i = await call<AppInfo>("app_info");
      setInfo(i);
      setInfoError(null);
      setDeviceIdState((cur) => cur || lsGet("cobalto.device") || i.local_device_id);
    } catch (e) {
      setInfoError(errText(e));
    }
  }, []);
  const refreshDevices = useCallback(async () => {
    try {
      const d = await call<Device[]>("devices_list");
      setDevices(d);
      setDeviceIdState((cur) => (cur && d.some((x) => x.id === cur) ? cur : d.find((x) => x.is_local)?.id ?? d[0]?.id ?? cur));
    } catch {
      /* gestito da infoError */
    }
  }, []);

  useEffect(() => {
    void refreshInfo();
    void refreshDevices();
    call<Record<string, string>>("settings_get")
      .then((s) => {
        if ((s.theme === "light" || s.theme === "dark") && lsGet("cobalto.theme.mode") !== "system") setThemeState(s.theme);
        if (s.anim === "calm" || s.anim === "vivid") setAnimState(s.anim);
        setHintsState(s.learn_hints !== "0");
        if (s.dashboard_sections) setDashState(s.dashboard_sections === "none" ? [] : s.dashboard_sections.split(","));
        setSteamState(s.steam_requirements_optin === "1");
        setTutorialDone(s.tutorial_done === "1");
      })
      .catch(() => setTutorialDone(true));
  }, [refreshInfo, refreshDevices]);

  // Mentre una scansione di avvio è in corso l'informazione cambia: si aggiorna più spesso.
  useEffect(() => {
    const busy = info && Object.values(info.scan_state).some((v) => v === "running");
    const t = setInterval(() => {
      void refreshInfo();
      void refreshDevices();
    }, busy || !info ? 3000 : 30000);
    return () => clearInterval(t);
  }, [info, refreshInfo, refreshDevices]);

  useEffect(() => {
    return onSample((s) => {
      const b = bufRef.current;
      if (b.length && b[b.length - 1].ts_ms === s.ts_ms) return;
      b.push(s);
      if (b.length > 240) b.splice(0, b.length - 240);
      setLive(s);
      setBuf(b.slice());
    });
  }, []);

  const toast = useCallback((text: string, kind: ToastKind = "info") => {
    const id = toastId.current++;
    setToasts((t) => [...t.slice(-3), { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "err" ? 9000 : 5000);
  }, []);
  const dismissToast = useCallback((id: number) => setToasts((t) => t.filter((x) => x.id !== id)), []);

  const setDeviceId = useCallback((id: string) => {
    setDeviceIdState(id);
    lsSet("cobalto.device", id);
  }, []);
  const persist = useCallback((key: string, value: string) => {
    call("settings_set", { key, value }).catch((e) => toast(`Impostazione non salvata: ${errText(e)}`, "err"));
  }, [toast]);
  const setTheme = useCallback(
    (t: ThemeMode) => {
      setThemeState(t);
      lsSet("cobalto.theme.mode", t);
      if (t === "system") return;
      lsSet("cobalto.theme", t);
      persist("theme", t);
    },
    [persist],
  );
  const setAccent = useCallback((a: Accent) => {
    setAccentState(a);
    lsSet("cobalto.accent", a);
  }, []);
  const setAnim = useCallback(
    (a: "vivid" | "calm") => {
      setAnimState(a);
      lsSet("cobalto.anim", a);
      persist("anim", a);
    },
    [persist],
  );
  const setHints = useCallback(
    (v: boolean) => {
      setHintsState(v);
      persist("learn_hints", v ? "1" : "0");
    },
    [persist],
  );
  const setDashSections = useCallback(
    (v: string[]) => {
      setDashState(v);
      persist("dashboard_sections", v.length ? v.join(",") : "none");
    },
    [persist],
  );
  const setSteamOptIn = useCallback(
    (v: boolean) => {
      setSteamState(v);
      persist("steam_requirements_optin", v ? "1" : "0");
    },
    [persist],
  );

  const openTutorial = useCallback(() => setTutorialManual(true), []);
  const closeTutorial = useCallback(() => {
    setTutorialManual(false);
    setTutorialDone(true);
    persist("tutorial_done", "1");
  }, [persist]);
  const tutorialOpen = tutorialManual || tutorialDone === false;

  const device = devices.find((d) => d.id === deviceId);
  const isLocal = !!info && deviceId === info.local_device_id;
  const value = useMemo<AppCtx>(
    () => ({ info, infoError, devices, deviceId, device, isLocal, setDeviceId, refreshDevices, refreshInfo, theme, themeMode, setTheme, accent, setAccent, anim, setAnim, hints, setHints, dashSections, setDashSections, steamOptIn, setSteamOptIn, tutorialOpen, openTutorial, closeTutorial, toast, toasts, dismissToast, tzOffsetMin: -new Date().getTimezoneOffset() }),
    [info, infoError, devices, deviceId, device, isLocal, setDeviceId, refreshDevices, refreshInfo, theme, themeMode, setTheme, accent, setAccent, anim, setAnim, hints, setHints, dashSections, setDashSections, steamOptIn, setSteamOptIn, tutorialOpen, openTutorial, closeTutorial, toast, toasts, dismissToast],
  );
  const liveValue = useMemo(() => ({ live, buf }), [live, buf]);
  return (
    <AppContext.Provider value={value}>
      <LiveContext.Provider value={liveValue}>{children}</LiveContext.Provider>
    </AppContext.Provider>
  );
}

/** Carica un comando del nucleo e lo ricarica a richiesta o a intervalli. Tiene i dati precedenti durante il ricaricamento. */
export function useCall<T>(cmd: string | null, args: Record<string, unknown> = {}, opts: { every?: number } = {}) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(!!cmd);
  const seq = useRef(0);
  const key = JSON.stringify([cmd, args]);
  const argsRef = useRef(args);
  argsRef.current = args;

  const reload = useCallback(async () => {
    if (!cmd) return;
    const my = ++seq.current;
    setLoading(true);
    try {
      const r = await call<T>(cmd, argsRef.current);
      if (my === seq.current) {
        setData(r);
        setError(null);
      }
    } catch (e) {
      if (my === seq.current) setError(errText(e));
    } finally {
      if (my === seq.current) setLoading(false);
    }
  }, [cmd]);

  useEffect(() => {
    setData(null);
    setError(null);
    void reload();
    if (!opts.every) return;
    const t = setInterval(() => void reload(), opts.every);
    return () => clearInterval(t);
  }, [key, opts.every, reload]);

  return { data, error, loading, reload, setData };
}

/** Esegue un'azione con stato «occupato» e notifica d'errore. */
export function useAction() {
  const { toast } = useApp();
  const [busy, setBusy] = useState<string | null>(null);
  const run = useCallback(
    async <T,>(name: string, fn: () => Promise<T>, okMsg?: string | ((r: T) => string | undefined)): Promise<T | undefined> => {
      setBusy(name);
      try {
        const r = await fn();
        const m = typeof okMsg === "function" ? okMsg(r) : okMsg;
        if (m) toast(m, "ok");
        return r;
      } catch (e) {
        toast(errText(e), "err");
        return undefined;
      } finally {
        setBusy(null);
      }
    },
    [toast],
  );
  return { busy, run };
}

// ───────── router a hash ─────────
export function useRoute(): { page: string; param: string; query: URLSearchParams; go: (path: string) => void } {
  const read = () => {
    // «#/dashboard?scan=1»: la parte dopo «?» sono richieste una tantum (per esempio dall'icona vicino all'orologio).
    const [h, q = ""] = window.location.hash.replace(/^#\/?/, "").split("?");
    const [page, ...rest] = h.split("/");
    return { page: page || "dashboard", param: decodeURIComponent(rest.join("/")), query: new URLSearchParams(q) };
  };
  const [r, setR] = useState(read);
  useEffect(() => {
    const f = () => setR(read());
    window.addEventListener("hashchange", f);
    return () => window.removeEventListener("hashchange", f);
  }, []);
  const go = useCallback((path: string) => {
    window.location.hash = `#/${path}`;
  }, []);
  return { ...r, go };
}
