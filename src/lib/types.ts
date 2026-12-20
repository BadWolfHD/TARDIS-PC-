// Tipi che rispecchiano ESATTAMENTE le strutture JSON prodotte da crates/cobalto-core.
// Un valore `null` significa «non disponibile»: l'interfaccia non deve mai trasformarlo in 0.

export type Confidence = "high" | "medium" | "low";
export interface Sensor {
  value: number | null;
  source: string | null;
  confidence: Confidence | null;
  note: string | null;
}

export interface Device {
  id: string;
  name: string;
  hostname: string;
  is_local: boolean;
  created_ms: number;
  last_check_ms: number | null;
  last_health: number | null;
  imported_ms: number | null;
  psu_model: string;
  psu_watts: number | null;
  notes: string;
}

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

export interface OsInfo { caption: string; version: string; build: string; arch: string; hostname: string; user: string; last_boot_ms: number | null; install_ms: number | null; manufacturer: string; model: string; is_laptop: boolean | null }
export interface CpuInfo { name: string; manufacturer: string; cores: number | null; threads: number | null; max_mhz: number | null; l2_kb: number | null; l3_kb: number | null; socket: string; arch_code: number | null; virtualization: boolean | null; sockets: number | null }
export interface GpuInfo { name: string; vendor: string; driver_version: string; driver_date_ms: number | null; vram_bytes: number | null; adapter_ram: number | null; h_res: number | null; v_res: number | null; refresh_hz: number | null; pnp: string; status: string; is_integrated: boolean | null }
export interface RamModule { slot: string; bank: string; capacity: number | null; speed: number | null; configured: number | null; manufacturer: string; part: string; smbios_type: number | null; form: number | null }
export interface MemoryInfo { modules: RamModule[]; slots: number | null; max_kb: number | null; total_bytes: number }
export interface PhysicalDisk { number: string; name: string; media: string; bus: string; size: number | null; health: string; op: string; firmware: string; temp: number | null; temp_max: number | null; wear: number | null; poh: number | null; read_err: number | null; write_err: number | null; reliability_error: string }
export interface Volume { mount: string; label: string; fs: string; total_bytes: number; free_bytes: number; removable: boolean; kind: string; disk_number: number | null }
export interface BoardInfo { manufacturer: string; product: string; version: string; bios_vendor: string; bios_version: string; bios_date_ms: number | null; bios_name: string; smbios: string }
export interface NetAdapter { name: string; desc: string; speed_bps: number | null; media: string; status: string }
export interface DefenderStatus { enabled: boolean | null; realtime: boolean | null; sig_age_days: number | null; sig_updated_ms: number | null; tamper: boolean | null }
export interface SecurityInfo { defender: DefenderStatus | null; defender_error: string; av_products: { name: string; state: number | null }[]; firewall: { name: string; enabled: boolean | null }[]; uac: number | null; secure_boot: boolean | null; secure_boot_error: string; reboot_pending: boolean | null; last_update_ms: number | null }
export interface PowerInfo { active_guid: string; active_name: string; plans: { guid: string; name: string }[]; has_battery: boolean | null }
export interface GamingSettings { game_mode_auto: number | null; game_mode_allow: number | null; dvr_enabled: number | null; app_capture: number | null; hags: number | null }
export interface Inventory {
  collected_ms: number; is_windows: boolean; is_admin: boolean;
  os: OsInfo; cpu: CpuInfo; gpus: GpuInfo[]; memory: MemoryInfo; disks: PhysicalDisk[];
  predict_failure: { instance: string; predict: boolean | null }[]; predict_error: string;
  volumes: Volume[]; board: BoardInfo; network: NetAdapter[]; security: SecurityInfo; power: PowerInfo; gaming: GamingSettings;
  notes: { section: string; message: string }[];
}
export interface DiskVerdict { number: string; name: string; level: "ok" | "warn" | "crit" | "unknown"; sentence: string; reasons: string[]; not_reported: string[] }
export interface InventoryResponse { inventory: Inventory | null; collected_ms?: number | null; remote: boolean; scan_state?: Record<string, string>; disk_verdicts?: DiskVerdict[] }

export interface GpuLive { name: string; vendor: string; util_pct: number | null; temp_c: number | null; mem_used_mb: number | null; mem_total_mb: number | null; core_mhz: number | null; power_w: number | null; fan_pct: number | null; temp_slowdown_c: number | null; temp_max_operating_c: number | null; throttle_reasons: string[]; source: string; note: string | null }
export interface LiveSample {
  ts_ms: number; cpu_pct: number; cpu_max_core_pct: number; cpu_per_core: number[];
  cpu_freq_mhz: Sensor; cpu_temp_c: Sensor; cpu_power_w: Sensor;
  mem_used_mb: number; mem_total_mb: number; mem_avail_mb: number; swap_used_mb: number; swap_total_mb: number;
  gpus: GpuLive[]; net_rx_bps: number; net_tx_bps: number; disk_read_bps: number; disk_write_bps: number;
}
export interface HistPoint { ts_ms: number; cpu_pct: number; cpu_temp: number | null; cpu_freq: number | null; cpu_power: number | null; mem_pct: number; mem_used_mb: number; swap_used_mb: number; gpu_util: number | null; gpu_temp: number | null; gpu_mem_pct: number | null; gpu_power: number | null; gpu_clock: number | null; net_rx: number; net_tx: number; disk_r: number; disk_w: number }
export interface LiveStats { samples: number; window_secs: number; cpu_avg: number; cpu_p90: number; cpu_peak: number; cpu_max_core_peak: number; mem_pct_avg: number; mem_pct_peak: number; mem_avail_min_mb: number; swap_peak_mb: number; cpu_temp_peak: number | null; cpu_temp_p90: number | null; cpu_temp_confidence: Confidence | null; gpu_temp_peak: number | null; gpu_temp_p90: number | null; gpu_util_avg: number | null; gpu_util_p90: number | null; gpu_throttle_seen: string[] }
export interface ProcInfo { name: string; count: number; pids: number[]; cpu_pct: number; mem_mb: number; exe: string | null; class: string; note: string; closable: boolean }

export type CheckStatus = "ok" | "info" | "warning" | "critical" | "unavailable";
export type CheckClass = "real" | "possible" | "unavailable";
export interface Check { id: string; category: string; title: string; status: CheckStatus; class: CheckClass; summary: string; evidence: string[]; penalty: number; learn_id: string | null; fix_hint: string | null }
export interface CategoryScore { id: string; name: string; weight: number; score: number | null; checks_available: number; checks_total: number; note: string | null; checks: Check[] }
export interface Factor { check_id: string; title: string; category: string; status: CheckStatus; class: CheckClass; points_lost: number; summary: string }
export interface Weights { hardware: number; temperature: number; performance: number; storage: number; software: number; security: number }
export interface Thresholds { disk_free_warn_pct: number; disk_free_crit_pct: number; ram_warn_pct: number; ram_crit_pct: number; cpu_avg_warn_pct: number; ssd_wear_warn_pct: number; ssd_wear_crit_pct: number; gpu_driver_age_warn_days: number; update_age_warn_days: number; update_age_crit_days: number; av_signature_warn_days: number; uptime_info_days: number; stability_warn_events: number; stability_crit_events: number }
export interface HealthConfig { weights: Weights; thresholds: Thresholds; penalty_warning: number; penalty_critical: number; possible_factor: number }
export interface HealthReport { generated_ms: number; total: number | null; label: string; coverage_pct: number; categories: CategoryScore[]; factors: Factor[]; config: HealthConfig; method: string }
export interface HealthResponse { report: HealthReport | null; remote: boolean }
export interface AnalysisRow { ts: number; health_total: number | null; report: HealthReport }

export interface ActionInfo {
  id: string; target: string | null; title: string; tier: "A" | "B" | "C" | "D"; category: string;
  problem: string; why: string; changes: string; benefits: string; risks: string; restore: string;
  reversible: boolean; requires_admin: boolean; requires_restart: boolean;
  state: "applicable" | "already_applied" | "info" | "unavailable"; state_reason: string; evidence: string[]; estimated_bytes: number | null;
}
export interface ScanOutput { actions: ActionInfo[]; notes: string[]; is_admin: boolean }
export interface ApplyOutcome { ok: boolean; action_id: string; title: string; message: string; backup_id: string | null; freed_bytes: number | null; requires_restart: boolean; details: string[] }
export interface BackupRecord { id: string; device_id: string; ts: number; action_id: string; title: string; payload: unknown; restored_ms: number | null }
export interface OptHistoryRow { id: number; ts: number; action_id: string; title: string; status: string; backup_id: string | null; details: string }

export interface StartupEntry { id: string; name: string; command: string; exe: string; scope: string; location: string; approved_path: string; enabled: boolean | null; publisher: string; exists: boolean | null; size: number | null; kind: string; class: string; class_label: string; note: string; candidate: boolean; candidate_reason: string; requires_admin: boolean }
export interface ServiceInfo { name: string; display: string; state: string; start_mode: string; path: string; account: string; pid: number | null; delayed: boolean | null; vendor_class: string; third_party: boolean; candidate: boolean; reason: string }
export interface AppEntry { name: string; version: string; publisher: string; install_date: string; size_kb: number | null; location: string }

export interface StorageEntry { name: string; path: string; is_dir: boolean; bytes: number | null; files: number }
export interface StorageScan { path: string; entries: StorageEntry[]; big_files: { path: string; bytes: number }[]; total_bytes: number; partial: boolean; scanned_files: number; elapsed_ms: number }

export interface DriverEntry { name: string; class: string; version: string; date_ms: number | null; manufacturer: string; provider: string; inf: string; signed: boolean | null; device_id: string }
export interface ProblemDevice { name: string; class: string; code: number | null; status: string; device_id: string; explanation: string; is_real_problem: boolean }
export interface DriverScan { scanned_ms: number; categories: { id: string; label: string; entries: DriverEntry[] }[]; problems: ProblemDevice[]; sources: { label: string; vendor: string; url: string; note: string }[]; total_drivers: number; notes: string[] }
export interface UpdateScan { scanned_ms: number; items: { id: string; title: string; kind: string; categories: string; reboot: boolean | null; kb: string; driver_manufacturer: string; driver_model: string; severity: string }[]; error: string | null; verified_by: string }
export interface EventCount { count: number | null; last_ms: number | null; sample: string }
export interface StabilityReport { scanned_ms: number; days: number; whea: EventCount | null; disk: EventCount | null; ntfs: EventCount | null; kernel_power: EventCount | null; bugcheck: EventCount | null; display_tdr: EventCount | null; errors: [string, string][] }

export interface Game { id: string; name: string; launcher: string; install_dir: string; process_names: string[]; size_bytes: number | null; app_id: string | null }
export interface Requirements { minimum: string; recommended: string; source: string }

export interface SeriesPoint { t: number; fps: number | null; ft_avg: number | null; ft_max: number | null; cpu: number; cpu_core_max: number; gpu_util: number | null; ram_pct: number; cpu_temp: number | null; gpu_temp: number | null; cpu_freq: number | null }
export interface FpsDrop { start_s: number; duration_s: number; min_fps: number; baseline_fps: number; cpu: number; gpu_util: number | null; cpu_temp: number | null; gpu_temp: number | null; ram_pct: number }
export interface SessionSummary {
  duration_s: number; fps_available: boolean; fps_note: string; frames: number;
  avg_fps: number | null; min_fps: number | null; low1_fps: number | null; low01_fps?: number | null;
  frametime_avg_ms: number | null; frametime_p99_ms: number | null; frametime_max_ms: number | null; stutters: number; stutter_share_pct?: number | null;
  cpu_avg: number; cpu_max: number; cpu_core_max_avg: number; gpu_util_avg: number | null; gpu_util_max: number | null;
  ram_pct_avg: number; ram_pct_max: number; swap_peak_mb: number; cpu_temp_max: number | null; gpu_temp_max: number | null; cpu_freq_avg: number | null;
  gpu_throttle: string[]; gpu_slowdown_c: number | null; gpu_max_operating_c: number | null; drops: FpsDrop[]; anomalies: string[];
}
export interface GameSession { id: string; game: string; process: string; label: string; started_ms: number; ended_ms: number; summary: SessionSummary; series: SeriesPoint[] }
export interface RecorderStatus { active: boolean; id: string; game: string; process: string; elapsed_s: number; game_seen: boolean; fps_available: boolean; fps_note: string; last_fps: number | null; frames: number }
export interface Hypothesis { id: string; label: string; status: "supported" | "not_supported" | "unknown"; evidence: string[]; what_to_do: string[] }
export interface Diagnosis { hypotheses: Hypothesis[]; verdict: string }

export interface LolSettings { rows: { source: string; section: string; name: string; value: string }[]; width: number | null; height: number | null; window_mode: number | null; window_mode_label: string | null; vsync: boolean | null; frame_cap_raw: string | null; sources_found: string[]; parse_errors: string[] }
export interface LolReport { found: boolean; install_dir: string; game_exe: string | null; client_exe: string | null; settings: LolSettings; log_files_scanned: number; log_findings: { id: string; meaning: string; count: number; sample: string; file: string }[]; integrity: { checked: number; problems: string[]; missing_key_files: string[]; truncated: boolean; note: string }; logs_size_bytes: number; old_logs_bytes: number; notes: string[] }
export interface RepairStep { id: string; title: string; status: string; detail: string; in_app_action: string | null; next: boolean }
export interface LolAnalysis { report: LolReport; processes: { running: [string, number][]; notes: string[] }; plan: RepairStep[]; running: boolean }

export interface SensorsStatusResp { status: { probe_running: boolean; nvidia_smi: boolean; lhm_wmi: string | null; sidecar_connected: boolean; pawnio: boolean | null; thermal_zone_available: boolean }; cpu_profile: ThermalProfile | null; gpu_profile: ThermalProfile | null; cpu_temp: Sensor | null }
export interface ThermalProfile { tmax: number; bands: { warm: number; high: number; critical: number }; confidence: Confidence; source: string; verify_url: string }
export interface LogEntry { id: number; ts: number; level: string; kind: string; message: string; details: string }
export interface ScriptInfo { name: string; description: string; body: string; modifies_system: boolean }

// ───────── pulizia profonda, punto di ripristino, arresti anomali, controlli ─────────
export interface CleanEntry { id: string; group: string; label: string; note: string; caution: string | null; needs_admin: boolean; tier: string; selected: boolean; available: boolean; reason: string; bytes: number | null; files: number; truncated: boolean; paths: string[]; long_running: boolean }
export interface CleanScan { entries: CleanEntry[]; is_admin: boolean; scanned_ms: number; from_cache: boolean }
export interface CleanItemResult { id: string; label: string; ok: boolean; freed_bytes: number; deleted_files: number; skipped_files: number; message: string; details: string[] }
export interface RestoreStatus { readable: boolean; last_ms: number | null; last_desc: string; count: number | null; error: string | null }
export interface RestoreOutcome { created: boolean; already_recent: boolean; last_ms: number | null; message: string }
export interface CleanRun { results: CleanItemResult[]; freed_bytes: number; failed: number; restore?: RestoreOutcome | null }
export interface CleanGame { id: string; name: string; install_dir: string; launcher: string; custom: boolean; usable: boolean; running: boolean; tuned: boolean }
export interface CleanGameScan { game: { id: string; name: string; install_dir: string }; entries: CleanEntry[]; running: string | null }
export interface Bugcheck { ms: number | null; code: string; params: string[]; name: string; meaning: string; area: string; dump: string }
export interface FixAction { kind: "route" | "setting" | "elevate" | "winupdate" | "sfc" | "power_plan"; target: string; label: string }
export interface FixStep { id: string; kind: "subito" | "manutenzione" | "hardware"; title: string; why: string; how: string[]; caution: string | null; action: FixAction | null }
export interface FixPlan { steps: FixStep[]; suspects: { area: string; count: number }[]; caveat: string }
export interface CrashReport { scanned_ms: number; days: number; bugchecks: Bugcheck[]; power_losses: number[]; display_resets: number[]; minidumps: { name: string; size: number; ms: number | null }[]; summary: string; note: string; errors: [string, string][]; plan?: FixPlan | null }
export interface TuneItem { id: string; title: string; state: "ok" | "suggest" | "info" | "unavailable"; summary: string; evidence: string[]; steps: string[]; setting: string | null }

// ───────── impostazioni consigliate per gioco ─────────
export interface TuneChange { id: string; key: string; label: string; current: string | null; recommended: string; reason: string; selected: boolean }
export interface TuneFile { id: string; adapter: string; adapter_label: string; path: string; changes: TuneChange[]; unchanged: number; notes: string[]; blocked: string | null }
export interface TuneManual { label: string; value: string; why: string }
export interface TunePc { gpu_name: string; gpu_vendor: string; vram_gb: number | null; integrated: boolean; gpu_count: number; cpu_threads: number | null; ram_gb: number | null; laptop: boolean | null; width: number; height: number; hz: number; hz_current: number; display_name: string; display_device: string }
export interface NvManualSetting { key: string; name: string; value: string; why: string; caution: string | null; selected: boolean }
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
export type Tri = "yes" | "no" | "unknown";
export interface NvCaps { is_nvidia: boolean; generation: string | null; series: number | null; rtx: Tri; dlss_sr: Tri; dlaa: Tri; ray_reconstruction: Tri; frame_generation: Tri; multi_frame_generation: Tri; reflex: Tri }
export type NvStatus = "gpu_no" | "present" | "listed" | "maybe" | "not_found" | "info";
export interface NvCard { id: string; name: string; what: string; requirement: string; gpu: Tri; status: NvStatus; evidence: string[]; model: "transformer" | "cnn" | null; advice: { value: string; why: string } | null; where_to_set: string }
export interface NvSources { reflex_url: string; reflex_date: string; dlss_url: string }
export interface NvTech { caps: NvCaps; cards: NvCard[]; scan: { done: boolean; truncated: boolean; visited: number }; sources: NvSources }
export interface NvOverview { gpu: { name: string; vendor: string; vram_gb: number | null; driver_version: string | null; driver_public: string | null; driver_date_ms: number | null }; caps: NvCaps; cards: NvCard[]; sources: NvSources }
export interface NvGames { nvidia: boolean; games: { id: string; name: string; launcher: string; scanned: boolean; truncated: boolean; found: string[]; listed: string[] }[] }

// ───────── Diagnosi («perché il PC laggia?») ─────────
export type CauseStatus = "supported" | "possible" | "not_supported" | "unknown";
export interface VerdictFinding { id: string; title: string; summary: string; severity: "critical" | "warning" | "info"; real: boolean; evidence: string[]; todo: string[]; source: "salute" | "partita" | "hardware" }
export interface VerdictCause { id: "wear" | "limit" | "fixable"; label: string; question: string; status: CauseStatus; summary: string; findings: VerdictFinding[]; ok: string[]; missing: string[] }
export interface VerdictComponent { kind: "cpu" | "gpu" | "ram" | "disk" | "board"; name: string; details: string[]; age_label: string | null; year: number | null; years_old: number | null }
export interface VerdictSession { id: string; game: string; ended_ms: number; duration_s: number; avg_fps: number | null; fps_available: boolean; used: boolean }
export type VerdictKind = "fault" | "mixed" | "limit" | "fixable" | "check" | "fine" | "unknown";
export interface Verdict { kind: VerdictKind; headline: string; detail: string; causes: VerdictCause[]; components: VerdictComponent[]; session: VerdictSession | null; notes: string[]; actions: ("stability_scan" | "record_session")[]; solutions: Solution[]; generated_ms: number }

// ───────── Cosa fare, Aggiornamenti, Manutenzione ─────────
export interface Solution { id: string; kind: "subito" | "manutenzione" | "hardware"; title: string; why: string; details: string[]; route: string | null; route_label: string | null; severity: "critical" | "warning" | "info"; real: boolean; basis: string[] }
export interface OverviewItem { id: "bios" | "cpu" | "gpu" | "chipset" | "audio" | "network" | "windows"; label: string; value: string; date_ms: number | null; age_years: number | null; status: "ok" | "check" | "info" | "unknown"; note: string; details: string[] }
export interface OfficialSource { label: string; vendor: string; url: string; note: string }
export interface UpdatesOverview { items: OverviewItem[]; model: string; official: OfficialSource | null; gpu_sources: OfficialSource[]; bios_precautions: string[]; drivers_scanned_ms: number | null; generated_ms: number }
export interface MaintItem { id: "dust" | "paste" | "backup" | "updates" | "battery"; title: string; hint: string; months: number; last_ms: number | null; due_ms: number | null; months_ago: number | null; state: "never" | "ok" | "due" }

// ───────── Nel tempo, Controlli di Windows, Fai spazio, guide di cura ─────────
export interface TrendPoint { ts: number; v: number }
export interface TrendMetric {
  id: string;
  title: string;
  unit: string;
  points: TrendPoint[];
  latest: number | null;
  /** "ok" a posto · "watch" da guardare · "waiting" pochi dati, nessun giudizio · "info" solo l'ultimo valore */
  state: "ok" | "watch" | "waiting" | "info";
  summary: string;
  caveat: string | null;
}
export interface Trends { metrics: TrendMetric[]; missing: string[]; first_ms: number | null; generated_ms: number; monitor_running_ms: number }

export interface IntegrityLast {
  op: string;
  state: "ok" | "problem" | "unknown" | "need_admin" | "error";
  headline: string;
  advice: string | null;
  windows_text: string;
  code: number | null;
  /** id della riparazione proponibile (solo se il controllo ha trovato qualcosa) */
  repair: string | null;
  finished_ms: number;
}
export interface IntegrityOp { id: string; title: string; blurb: string; how_long: string; repair: boolean; running_since_ms: number | null; last: IntegrityLast | null }
export interface IntegrityState { ops: IntegrityOp[]; is_admin: boolean; available: boolean }

// Installazione degli aggiornamenti scelti (Windows Update)
export interface InstallItem { id: string; title: string; state: "ok" | "partial" | "failed" | "aborted" | "unknown" }
export interface InstallOutcome { state: "ok" | "problem" | "need_admin" | "error"; headline: string; advice: string | null; items: InstallItem[]; reboot_required: boolean; windows_text: string; finished_ms?: number }
export interface InstallState { running_since_ms: number | null; busy_with_other: boolean; last: InstallOutcome | null; is_admin: boolean; available: boolean }

export interface TidyFile { id: string; name: string; folder: string; size: number; modified_ms: number; age_days: number; ext: string }
export interface TidyGroup { id: string; size: number; files: TidyFile[]; reclaimable: number }
export interface TidyScan { big: TidyFile[]; groups: TidyGroup[]; reclaimable_bytes: number; partial: boolean; scanned_files: number; elapsed_ms: number; folders: string[] }
export interface TidyApp { name: string; publisher: string; version: string; bytes: number; installed: string | null }
export interface TidyHidden { id: string; title: string; bytes: number | null; detail: string; action: string | null }
export interface TidyExtras { apps: TidyApp[] | null; apps_available: boolean; hidden: TidyHidden[] }
export interface TidyTrashResult { moved: number; moved_bytes: number; failed: { name: string; error: string }[]; note: string }

export interface CareGuide {
  id: string;
  title: string;
  summary: string;
  when: string;
  how: string[];
  helps: string;
  evidence: "solida" | "ragionevole" | "limitata";
  cobalto: string;
  link_page: string | null;
  reminder: string | null;
  laptop_only: boolean;
}

export interface Extreme { id: string; label: string; unit: string; min: number; max: number; avg: number; min_ts: number; max_ts: number; n: number }
export interface Extremes { samples: number; first_ms: number | null; last_ms: number | null; items: Extreme[]; missing: string[] }

export interface ReliabilityDay { date: string; ts: number; index: number | null; app: number; windows: number; installs: number }
export interface ReliabilityEvent { ts: number; date: string; kind: "app" | "windows" | "install" | "altro"; source: string; product: string; summary: string }
export interface ReliabilityReport { available: boolean; reason: string | null; window_days: number; days: ReliabilityDay[]; events: ReliabilityEvent[]; latest_index: number | null; lowest_index: number | null; lowest_date: string | null; days_with_app_failures: number; days_with_windows_failures: number; coincidences: string[]; summary: string; generated_ms: number }
export interface BootCulprit { file: string; friendly: string; kind: "app" | "driver" | "service"; kind_label: string; times: number; avg_lost_s: number; max_lost_s: number; last_ms: number }
export interface BootSlowReport { available: boolean; reason: string | null; window_days: number; reports: number; culprits: BootCulprit[]; summary: string; generated_ms: number }
export interface SigItemInfo { path: string; status: "valid" | "unsigned" | "invalid" | "unknown" | "missing"; signer: string; detail: string }
export interface StartupSigs { items: SigItemInfo[]; checked_ms: number | null }
