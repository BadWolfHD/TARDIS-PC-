// Risposte composte dei comandi, scritte a mano. Le strutture del nucleo NON stanno qui: sono in bindings.ts, generato dal
// codice Rust (vedi crates/cobalto-core/src/bindings.rs), e si importano comunque da questo file.
// Un valore `null` significa «non disponibile»: l'interfaccia non deve mai trasformarlo in 0.
import type { CleanEntry, CleanItemResult, DiskVerdict, HealthReport, InstallResult, IntegrityOutcome, Inventory, LolReport, NvCaps, NvCard, NvManualSetting, RepairStep, RestoreOutcome, Sensor, SigItemInfo, ThermalProfile, TrendsData, TuneFile, TuneManual, TunePc, Verdict, VerdictCause } from "./bindings";

export type * from "./bindings";

export interface AppInfo {
  version: string;
  is_windows: boolean;
  is_admin: boolean;
  powershell: boolean;
  data_dir: string;
  local_device_id: string;
  scan_state: Record<string, string>;
  presentmon: { available: boolean; note: string };
  theme: string;
}

export interface InventoryResponse { inventory: Inventory | null; collected_ms?: number | null; remote: boolean; scan_state?: Record<string, string>; disk_verdicts?: DiskVerdict[] }

export interface HealthResponse { report: HealthReport | null; remote: boolean }

export interface OptHistoryRow { id: number; ts: number; action_id: string; title: string; status: string; backup_id: string | null; details: string }

export interface LolAnalysis { report: LolReport; processes: { running: [string, number][]; notes: string[] }; plan: RepairStep[]; running: boolean }

export interface SensorsStatusResp { status: { probe_running: boolean; nvidia_smi: boolean; lhm_wmi: string | null; sidecar_connected: boolean; pawnio: boolean | null; thermal_zone_available: boolean }; cpu_profile: ThermalProfile | null; gpu_profile: ThermalProfile | null; cpu_temp: Sensor | null }
export interface ScriptInfo { name: string; description: string; body: string; modifies_system: boolean }

// ───────── pulizia profonda, punto di ripristino, arresti anomali, controlli ─────────
export interface CleanScan { entries: CleanEntry[]; is_admin: boolean; scanned_ms: number; from_cache: boolean }
export interface CleanRun { results: CleanItemResult[]; freed_bytes: number; failed: number; restore?: RestoreOutcome | null }
export interface CleanGame { id: string; name: string; install_dir: string; launcher: string; custom: boolean; usable: boolean; running: boolean; tuned: boolean }
export interface CleanGameScan { game: { id: string; name: string; install_dir: string }; entries: CleanEntry[]; running: string | null }

// ───────── impostazioni consigliate per gioco ─────────
export interface TunePlan {
  game: { id: string; name: string; install_dir: string; launcher: string; usable: boolean };
  running: string | null; goal: string; pc: TunePc; gpus: { name: string; integrated: boolean | null }[];
  displays: { device: string; name: string; w: number; h: number; hz: number; rates: number[]; max_any: number }[]; display_error: string | null;
  targets: { width: number; height: number; fps_cap: number; vsync: boolean; gpu_level: number; cpu_level: number; tex_level: number; reasons: { topic: string; text: string }[] };
  plan: { files: TuneFile[]; manual: TuneManual[]; notes: string[] };
  nvidia: { is_nvidia: boolean; settings: NvManualSetting[] };
  gpu_pref: { eligible: boolean; reason: string | null; items: { path: string; rel: string; current: number | null; raw: string | null }[] };
  history: { id: string; ts: number; kind: string; title: string; rescue: boolean }[];
  can_restore_all: boolean;
  nv_tech: NvTech;
}
export interface TuneApplyResult { backup_id: string; files: { path: string; adapter: string; changed: number }[]; restore?: RestoreOutcome | null }

export interface RestoreAllResult { ok: boolean; steps: { what: string; ok: boolean; message: string }[]; restored: number; rescue_backup_id: string | null }

// ───────── tecnologie NVIDIA ─────────
export type NvStatus = NvCard["status"];
export interface NvSources { reflex_url: string; reflex_date: string; dlss_url: string }
export interface NvTech { caps: NvCaps; cards: NvCard[]; scan: { done: boolean; truncated: boolean; visited: number }; sources: NvSources }
export interface NvOverview { gpu: { name: string; vendor: string; vram_gb: number | null; driver_version: string | null; driver_public: string | null; driver_date_ms: number | null }; caps: NvCaps; cards: NvCard[]; sources: NvSources }
export interface NvGames { nvidia: boolean; games: { id: string; name: string; launcher: string; scanned: boolean; truncated: boolean; found: string[]; listed: string[] }[] }

// ───────── Diagnosi («perché il PC laggia?») ─────────
export type CauseStatus = VerdictCause["status"];
export type VerdictKind = Verdict["kind"];

// ───────── Nel tempo, Controlli di Windows, Fai spazio, guide di cura ─────────
export type Trends = TrendsData & { monitor_running_ms: number };

export type IntegrityLast = IntegrityOutcome & { finished_ms: number };
export interface IntegrityOp { id: string; title: string; blurb: string; how_long: string; repair: boolean; running_since_ms: number | null; last: IntegrityLast | null }
export interface IntegrityState { ops: IntegrityOp[]; is_admin: boolean; available: boolean }

// Installazione degli aggiornamenti scelti (Windows Update)
export type InstallOutcome = InstallResult & { finished_ms?: number };
export interface InstallState { running_since_ms: number | null; busy_with_other: boolean; last: InstallOutcome | null; is_admin: boolean; available: boolean }

export interface TidyApp { name: string; publisher: string; version: string; bytes: number; installed: string | null }
export interface TidyHidden { id: string; title: string; bytes: number | null; detail: string; action: string | null }
export interface TidyExtras { apps: TidyApp[] | null; apps_available: boolean; hidden: TidyHidden[] }
export interface TidyTrashResult { moved: number; moved_bytes: number; failed: { name: string; error: string }[]; note: string }

export interface StartupSigs { items: SigItemInfo[]; checked_ms: number | null }

// Indicatore in gioco: risposta del guscio dell'app (src-tauri), non del nucleo.
export interface OverlayStatus { enabled: boolean; corner: "tl" | "tr" | "bl" | "br"; hotkey: string | null; hotkey_error: string | null }
