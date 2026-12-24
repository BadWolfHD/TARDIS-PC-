// GENERATO da crates/cobalto-core/src/bindings.rs: non modificare a mano.
// Un valore `null` significa «non disponibile»: l'interfaccia non deve mai trasformarlo in 0.

export type ActionInfo = { id: string, target: string | null, title: string, 
/**
 * "A" sicura · "B" consigliata · "C" avanzata · "D" rischiosa
 */
tier: "A" | "B" | "C" | "D", category: string, problem: string, why: string, changes: string, benefits: string, risks: string, restore: string, reversible: boolean, requires_admin: boolean, requires_restart: boolean, 
/**
 * "applicable" | "already_applied" | "info" | "unavailable"
 */
state: "applicable" | "already_applied" | "info" | "unavailable", state_reason: string, evidence: Array<string>, 
/**
 * Per le pulizie: byte stimati liberabili.
 */
estimated_bytes: number | null, };
export type AnalysisRow = { ts: number, health_total: number | null, report: unknown, };
export type AppEntry = { name: string, version: string, publisher: string, install_date: string, size_kb: number | null, location: string, };
export type ApplyOutcome = { ok: boolean, action_id: string, title: string, message: string, backup_id: string | null, freed_bytes: number | null, requires_restart: boolean, details: Array<string>, };
export type AutoCheckConfig = { enabled: boolean, 
/**
 * Come `Date.getDay()`: 0 = domenica … 6 = sabato.
 */
weekday: number, 
/**
 * Ora locale, 0–23.
 */
hour: number, };
export type AutoCheckInfo = { config: AutoCheckConfig, last: AutoCheckLast | null, };
export type AutoCheckLast = { ts: number, total: number | null, 
/**
 * Controlli da guardare, promemoria scaduti e pulizia utile (da mezzo GB in su).
 */
todo: number, 
/**
 * `null` = non misurabile qui.
 */
freeable_bytes: number | null, };
export type AvProduct = { name: string, state: number | null, };
export type BackupRecord = { id: string, device_id: string, ts: number, action_id: string, title: string, payload: unknown, restored_ms: number | null, };
export type Bands = { 
/**
 * Da qui in su: "caldo ma normale sotto carico".
 */
warm: number, 
/**
 * Da qui in su (se sostenuta): "alta, verifica il raffreddamento".
 */
high: number, 
/**
 * Da qui in su: "vicino al limite, throttling probabile".
 */
critical: number, };
export type BigFile = { path: string, bytes: number, };
export type BoardInfo = { manufacturer: string, product: string, version: string, bios_vendor: string, bios_version: string, bios_date_ms: number | null, bios_name: string, smbios: string, };
export type BootCulprit = { 
/**
 * Nome del file (es. `mssmbios` o `Programma.exe`).
 */
file: string, friendly: string, 
/**
 * "app" | "driver" | "service"
 */
kind: "app" | "driver" | "service", kind_label: string, times: number, 
/**
 * Tempo medio perso per segnalazione, in secondi, oltre il normale.
 */
avg_lost_s: number, max_lost_s: number, last_ms: number, };
export type BootSlowReport = { available: boolean, reason: string | null, window_days: number, reports: number, culprits: Array<BootCulprit>, summary: string, generated_ms: number, };
export type Bugcheck = { ms: number | null, 
/**
 * Es. «0x00000133».
 */
code: string, params: Array<string>, name: string, meaning: string, area: string, dump: string, };
export type CareGuide = { id: string, title: string, 
/**
 * Una frase: di cosa si tratta.
 */
summary: string, when: string, how: Array<string>, 
/**
 * Aiuta davvero? Onesto, con i limiti.
 */
helps: string, 
/**
 * "solida" (fisica o prove solide) | "ragionevole" (pratica comune dei produttori) | "limitata" (regola pratica, dipende)
 */
evidence: "solida" | "ragionevole" | "limitata", 
/**
 * Cosa può e cosa non può fare Cobalto per questa cosa.
 */
cobalto: string, 
/**
 * Pagina di Cobalto collegata, se c'è.
 */
link_page: string | null, 
/**
 * Promemoria di «Manutenzione» collegato, se c'è.
 */
reminder: string | null, laptop_only: boolean, };
export type CategoryScore = { id: string, name: string, weight: number, score: number | null, checks_available: number, checks_total: number, note: string | null, checks: Array<Check>, };
export type Check = { id: string, category: string, title: string, status: CheckStatus, class: CheckClass, summary: string, evidence: Array<string>, 
/**
 * Punti tolti alla categoria (già scalati per `possible_factor`).
 */
penalty: number, learn_id: string | null, fix_hint: string | null, };
export type CheckClass = "real" | "possible" | "unavailable";
export type CheckStatus = "ok" | "info" | "warning" | "critical" | "unavailable";
export type CleanEntry = { id: string, group: string, label: string, note: string, caution: string | null, needs_admin: boolean, tier: string, selected: boolean, available: boolean, reason: string, 
/**
 * `None` = dimensione non stimabile (es. archivio componenti di Windows).
 */
bytes: number | null, files: number, truncated: boolean, paths: Array<string>, long_running: boolean, };
export type CleanItemResult = { id: string, label: string, ok: boolean, freed_bytes: number, deleted_files: number, skipped_files: number, message: string, details: Array<string>, };
export type CollectionNote = { section: string, message: string, };
export type Confidence = "high" | "medium" | "low";
export type CpuInfo = { name: string, manufacturer: string, cores: number | null, threads: number | null, 
/**
 * Frequenza massima dichiarata dal firmware (Win32_Processor.MaxClockSpeed).
 */
max_mhz: number | null, l2_kb: number | null, l3_kb: number | null, socket: string, arch_code: number | null, virtualization: boolean | null, sockets: number | null, 
/**
 * Revisione del microcode letta dal registro di Windows (testo esadecimale); vuota se non leggibile.
 */
microcode: string, };
export type CrashReport = { scanned_ms: number, days: number, bugchecks: Array<Bugcheck>, 
/**
 * Riavvii imprevisti senza schermata blu (alimentazione, blocco totale, reset forzato).
 */
power_losses: Array<number>, display_resets: Array<number>, minidumps: Array<DumpFile>, summary: string, note: string, errors: Array<[string, string]>, 
/**
 * Passi per risolvere, nell'ordine in cui conviene farli (calcolati dai dati sopra).
 */
plan: FixPlan | null, };
export type DefenderStatus = { enabled: boolean | null, realtime: boolean | null, sig_age_days: number | null, sig_updated_ms: number | null, tamper: boolean | null, };
export type Device = { id: string, name: string, hostname: string, is_local: boolean, created_ms: number, last_check_ms: number | null, last_health: number | null, imported_ms: number | null, 
/**
 * Dati inseriti a mano (es. alimentatore non rilevabile via software).
 */
psu_model: string, psu_watts: number | null, notes: string, };
export type Diagnosis = { hypotheses: Array<Hypothesis>, verdict: string, };
export type DiskVerdict = { number: string, name: string, 
/**
 * "ok" | "warn" | "crit" | "unknown"
 */
level: "ok" | "warn" | "crit" | "unknown", 
/**
 * Una frase, in italiano semplice.
 */
sentence: string, 
/**
 * Le misure che hanno deciso il colore (vuote se "ok" o "unknown").
 */
reasons: Array<string>, 
/**
 * Cosa il disco non ha comunicato: non è un problema, ma è giusto dirlo.
 */
not_reported: Array<string>, };
export type DriverCategory = { id: string, label: string, entries: Array<DriverEntry>, };
export type DriverEntry = { name: string, class: string, version: string, date_ms: number | null, manufacturer: string, provider: string, inf: string, signed: boolean | null, device_id: string, };
export type DriverScan = { scanned_ms: number, categories: Array<DriverCategory>, problems: Array<ProblemDevice>, sources: Array<OfficialSource>, total_drivers: number, notes: Array<string>, };
export type DumpFile = { name: string, size: number, ms: number | null, };
export type EventCount = { count: number | null, last_ms: number | null, sample: string, };
export type Extreme = { id: string, label: string, unit: string, min: number, max: number, avg: number, min_ts: number, max_ts: number, 
/**
 * Quante misure vere ci sono (i secondi senza sensore non contano).
 */
n: number, };
export type Extremes = { samples: number, first_ms: number | null, last_ms: number | null, items: Array<Extreme>, 
/**
 * Misure che in questa finestra non sono arrivate (sensore assente): non sono zeri.
 */
missing: Array<string>, };
export type Factor = { check_id: string, title: string, category: string, status: CheckStatus, class: CheckClass, 
/**
 * Punti persi sul totale (0–100) a causa di questo fattore.
 */
points_lost: number, summary: string, };
export type FirewallProfile = { name: string, enabled: boolean | null, };
export type FixAction = { 
/**
 * "route" (pagina di Cobalto, `#/…`) | "setting" (strumento di Windows, id di `open_windows_setting`) | "elevate" (riavvio come amministratore)
 * | "winupdate" · "sfc" · "power_plan" (interventi che Cobalto esegue da sé dalla guida, ognuno con conferma)
 */
kind: "route" | "setting" | "elevate" | "winupdate" | "sfc" | "power_plan", target: string, label: string, };
export type FixPlan = { steps: Array<FixStep>, suspects: Array<Suspect>, caveat: string, };
export type FixStep = { id: string, 
/**
 * "subito" | "manutenzione" | "hardware"
 */
kind: "subito" | "manutenzione" | "hardware", title: string, 
/**
 * Perché è nell'elenco, con i numeri dei tuoi dati.
 */
why: string, how: Array<string>, caution: string | null, action: FixAction | null, };
export type FpsDrop = { start_s: number, duration_s: number, min_fps: number, baseline_fps: number, cpu: number, gpu_util: number | null, cpu_temp: number | null, gpu_temp: number | null, ram_pct: number, };
export type Game = { id: string, name: string, 
/**
 * "steam" | "epic" | "riot"
 */
launcher: string, install_dir: string, 
/**
 * Eseguibili candidati (nome file) da usare per riconoscere il processo del gioco.
 */
process_names: Array<string>, size_bytes: number | null, app_id: string | null, };
export type GameModePlan = { current: string, target: string, };
export type GameModePreview = { close: Array<GameModeProc>, power_plan: GameModePlan | null, 
/**
 * Perché il piano non si può cambiare, quando `power_plan` è `null`.
 */
power_plan_note: string | null, };
export type GameModeProc = { name: string, class: string, count: number, cpu_pct: number, mem_mb: number, 
/**
 * Già spuntato nella proposta.
 */
suggested: boolean, 
/**
 * Cosa si perde chiudendolo: va mostrato accanto alla voce.
 */
warning: string | null, };
export type GameModeStart = { 
/**
 * Quanti programmi sono stati chiusi (non quanti processi).
 */
closed: number, failed: Array<string>, power_plan_changed: boolean, 
/**
 * Se il cambio di piano era richiesto e non è riuscito.
 */
power_plan_error: string | null, started_ms: number, };
export type GameModeStatus = { active: boolean, started_ms: number | null, closed: Array<string>, power_plan_changed: boolean, };
export type GameModeStop = { restored_power_plan: boolean, message: string, };
export type GameSession = { id: string, game: string, process: string, label: string, started_ms: number, ended_ms: number, summary: SessionSummary, series: Array<SeriesPoint>, };
export type GamingSettings = { game_mode_auto: number | null, game_mode_allow: number | null, dvr_enabled: number | null, app_capture: number | null, hags: number | null, };
export type GpuInfo = { name: string, vendor: string, driver_version: string, driver_date_ms: number | null, 
/**
 * VRAM da registro (qwMemorySize): affidabile oltre i 4 GB.
 */
vram_bytes: number | null, 
/**
 * Valore WMI AdapterRAM: saturato a 4 GB, usato solo come ripiego.
 */
adapter_ram: number | null, h_res: number | null, v_res: number | null, refresh_hz: number | null, pnp: string, status: string, 
/**
 * Dedotto dal nome (Intel UHD/Iris/Radeon Graphics...). `None` se incerto.
 */
is_integrated: boolean | null, };
export type GpuLive = { name: string, vendor: string, util_pct: number | null, temp_c: number | null, mem_used_mb: number | null, mem_total_mb: number | null, core_mhz: number | null, power_w: number | null, fan_pct: number | null, 
/**
 * Soglie dichiarate dal driver (nvidia-smi): slowdown / max operativa.
 */
temp_slowdown_c: number | null, temp_max_operating_c: number | null, throttle_reasons: Array<string>, source: string, note: string | null, };
export type HealthConfig = { weights: Weights, thresholds: Thresholds, penalty_warning: number, penalty_critical: number, possible_factor: number, };
export type HealthReport = { generated_ms: number, total: number | null, label: string, coverage_pct: number, categories: Array<CategoryScore>, factors: Array<Factor>, config: HealthConfig, method: string, };
export type HistPoint = { ts_ms: number, cpu_pct: number, cpu_temp: number | null, cpu_freq: number | null, cpu_power: number | null, mem_pct: number, mem_used_mb: number, swap_used_mb: number, gpu_util: number | null, gpu_temp: number | null, gpu_mem_pct: number | null, gpu_power: number | null, gpu_clock: number | null, net_rx: number, net_tx: number, disk_r: number, disk_w: number, };
export type Hypothesis = { id: string, label: string, 
/**
 * "supported" | "not_supported" | "unknown"
 */
status: "supported" | "not_supported" | "unknown", evidence: Array<string>, what_to_do: Array<string>, };
export type InstallItem = { id: string, title: string, 
/**
 * "ok" | "partial" | "failed" | "aborted" | "unknown"
 */
state: "ok" | "partial" | "failed" | "aborted" | "unknown", };
export type InstallResult = { 
/**
 * "ok" | "problem" | "need_admin" | "error"
 */
state: "ok" | "problem" | "need_admin" | "error", headline: string, advice: string | null, items: Array<InstallItem>, reboot_required: boolean, 
/**
 * Testo grezzo dell'errore, se Windows ne ha dato uno.
 */
windows_text: string, };
export type IntegrityOutcome = { op: string, 
/**
 * "ok" | "problem" | "unknown" (da leggere) | "need_admin" | "error"
 */
state: "ok" | "problem" | "unknown" | "need_admin" | "error", headline: string, 
/**
 * Cosa fare adesso, in italiano semplice.
 */
advice: string | null, 
/**
 * Testo di Windows, com'è (può essere in un'altra lingua o vuoto).
 */
windows_text: string, code: number | null, 
/**
 * Si può proporre la riparazione corrispondente.
 */
repair: string | null, };
export type Inventory = { collected_ms: number, is_windows: boolean, is_admin: boolean, os: OsInfo, cpu: CpuInfo, gpus: Array<GpuInfo>, memory: MemoryInfo, disks: Array<PhysicalDisk>, predict_failure: Array<PredictFailure>, predict_error: string, volumes: Array<Volume>, board: BoardInfo, network: Array<NetAdapter>, security: SecurityInfo, power: PowerInfo, gaming: GamingSettings, 
/**
 * Perché una sezione manca (servizio non disponibile, permessi, sistema non Windows...).
 */
notes: Array<CollectionNote>, };
export type LiveSample = { ts_ms: number, cpu_pct: number, cpu_max_core_pct: number, cpu_per_core: Array<number>, cpu_freq_mhz: Sensor, cpu_temp_c: Sensor, cpu_power_w: Sensor, mem_used_mb: number, mem_total_mb: number, mem_avail_mb: number, swap_used_mb: number, swap_total_mb: number, gpus: Array<GpuLive>, net_rx_bps: number, net_tx_bps: number, disk_read_bps: number, disk_write_bps: number, };
export type LiveStats = { samples: number, window_secs: number, cpu_avg: number, cpu_p90: number, cpu_peak: number, cpu_max_core_peak: number, mem_pct_avg: number, mem_pct_peak: number, mem_avail_min_mb: number, swap_peak_mb: number, cpu_temp_peak: number | null, cpu_temp_p90: number | null, cpu_temp_confidence: Confidence | null, gpu_temp_peak: number | null, gpu_temp_p90: number | null, gpu_util_avg: number | null, gpu_util_p90: number | null, gpu_throttle_seen: Array<string>, };
export type LogEntry = { id: number, ts: number, level: string, kind: string, message: string, details: string, };
export type LogFinding = { id: string, meaning: string, count: number, sample: string, file: string, };
export type LolIntegrity = { checked: number, problems: Array<string>, missing_key_files: Array<string>, truncated: boolean, note: string, };
export type LolReport = { found: boolean, install_dir: string, game_exe: string | null, client_exe: string | null, settings: LolSettings, log_files_scanned: number, log_findings: Array<LogFinding>, integrity: LolIntegrity, logs_size_bytes: number, old_logs_bytes: number, notes: Array<string>, };
export type LolSettings = { rows: Array<SettingRow>, width: number | null, height: number | null, 
/**
 * 0 = schermo intero, 1 = finestra, 2 = senza bordi
 */
window_mode: number | null, window_mode_label: string | null, vsync: boolean | null, 
/**
 * Valore grezzo: il significato esatto dei codici non è documentato, quindi non si interpreta.
 */
frame_cap_raw: string | null, sources_found: Array<string>, parse_errors: Array<string>, };
export type MaintItem = { id: "dust" | "paste" | "backup" | "updates" | "battery", title: string, hint: string, 
/**
 * Dopo quanti mesi dall'ultima volta compare il promemoria.
 */
months: number, last_ms: number | null, 
/**
 * Quando scade il promemoria (solo se hai segnato una data).
 */
due_ms: number | null, 
/**
 * Mesi passati dall'ultima volta.
 */
months_ago: number | null, 
/**
 * "never" (mai segnata: nessun promemoria) | "ok" | "due"
 */
state: "never" | "ok" | "due", };
export type MemoryInfo = { modules: Array<RamModule>, slots: number | null, max_kb: number | null, 
/**
 * Compilato dal core con sysinfo.
 */
total_bytes: number, };
export type NetAdapter = { name: string, desc: string, speed_bps: number | null, media: string, status: string, };
export type NvAdvice = { value: string, why: string, };
export type NvCaps = { is_nvidia: boolean, generation: string | null, series: number | null, rtx: Tri, dlss_sr: Tri, dlaa: Tri, ray_reconstruction: Tri, frame_generation: Tri, multi_frame_generation: Tri, reflex: Tri, };
export type NvCard = { id: string, name: string, what: string, requirement: string, gpu: Tri, 
/**
 * `gpu_no` | `present` | `listed` | `maybe` | `not_found` | `info` (nessun gioco scelto)
 */
status: "gpu_no" | "present" | "listed" | "maybe" | "not_found" | "info", evidence: Array<string>, model: "transformer" | "cnn" | null, advice: NvAdvice | null, where_to_set: string, };
export type NvManualSetting = { key: string, 
/**
 * Nome della voce come compare nell'app NVIDIA (Grafica → Impostazioni programma → Impostazioni driver).
 */
name: string, value: string, why: string, caution: string | null, selected: boolean, };
export type OfficialSource = { label: string, vendor: string, url: string, note: string, };
export type OsInfo = { caption: string, version: string, build: string, arch: string, hostname: string, user: string, last_boot_ms: number | null, install_ms: number | null, manufacturer: string, model: string, is_laptop: boolean | null, };
export type OverviewItem = { 
/**
 * "bios" | "cpu" | "gpu" | "chipset" | "audio" | "network" | "windows"
 */
id: "bios" | "cpu" | "gpu" | "chipset" | "audio" | "network" | "windows", label: string, 
/**
 * Valore principale (versione o nome).
 */
value: string, date_ms: number | null, age_years: number | null, 
/**
 * "ok" | "check" | "info" | "unknown"
 */
status: "ok" | "check" | "info" | "unknown", 
/**
 * Una sola frase.
 */
note: string, 
/**
 * Dettagli, mostrati solo su richiesta.
 */
details: Array<string>, };
export type PhysicalDisk = { number: string, name: string, media: string, bus: string, size: number | null, health: string, op: string, firmware: string, temp: number | null, temp_max: number | null, wear: number | null, poh: number | null, read_err: number | null, write_err: number | null, reliability_error: string, };
export type PowerInfo = { active_guid: string, active_name: string, plans: Array<PowerPlan>, has_battery: boolean | null, };
export type PowerPlan = { guid: string, name: string, };
export type PredictFailure = { instance: string, predict: boolean | null, };
export type ProblemDevice = { name: string, class: string, code: number | null, status: string, device_id: string, 
/**
 * Compilato dal core.
 */
explanation: string, is_real_problem: boolean, };
export type ProcInfo = { name: string, count: number, pids: Array<number>, 
/**
 * % della capacità totale della CPU (0–100), somma dei processi del gruppo.
 */
cpu_pct: number, mem_mb: number, exe: string | null, 
/**
 * Classificazione informativa (vedi `processes.rs`).
 */
class: string, note: string, closable: boolean, };
export type RamModule = { slot: string, bank: string, capacity: number | null, speed: number | null, configured: number | null, manufacturer: string, part: string, smbios_type: number | null, form: number | null, };
export type RecorderStatus = { active: boolean, id: string, game: string, process: string, elapsed_s: number, game_seen: boolean, fps_available: boolean, fps_note: string, last_fps: number | null, frames: number, };
export type ReliabilityDay = { 
/**
 * Giorno locale, «AAAA-MM-GG».
 */
date: string, ts: number, 
/**
 * Indice di stabilità di Windows alla fine del giorno (1–10). `None` = Windows non l'ha misurato quel giorno.
 */
index: number | null, app: number, windows: number, installs: number, };
export type ReliabilityEvent = { ts: number, date: string, kind: ReliabilityKind, source: string, product: string, summary: string, };
export type ReliabilityKind = "app" | "windows" | "install" | "altro";
export type ReliabilityReport = { available: boolean, 
/**
 * Perché non ci sono dati (solo se `available` è falso).
 */
reason: string | null, window_days: number, days: Array<ReliabilityDay>, 
/**
 * Guasti e installazioni, dal più recente (al massimo 80).
 */
events: Array<ReliabilityEvent>, latest_index: number | null, lowest_index: number | null, lowest_date: string | null, days_with_app_failures: number, days_with_windows_failures: number, 
/**
 * Giorni in cui sono capitati sia un guasto sia un'installazione (al massimo 5, i più recenti).
 */
coincidences: Array<string>, summary: string, generated_ms: number, };
export type RepairStep = { id: string, title: string, 
/**
 * "ok" | "attention" | "unknown" | "manual"
 */
status: string, detail: string, 
/**
 * Se Cobalto può eseguire il passo da solo (con conferma).
 */
in_app_action: string | null, next: boolean, };
export type Requirements = { minimum: string, recommended: string, source: string, };
export type RestoreOutcome = { 
/**
 * `true` se è stato creato un punto nuovo.
 */
created: boolean, 
/**
 * `true` se Windows ha rifiutato perché ne esiste uno recente (limite di 24 ore): la protezione c'è comunque.
 */
already_recent: boolean, last_ms: number | null, message: string, };
export type RestoreStatus = { readable: boolean, last_ms: number | null, last_desc: string, count: number | null, error: string | null, };
export type ScanOutput = { actions: Array<ActionInfo>, notes: Array<string>, is_admin: boolean, };
export type SecurityInfo = { defender: DefenderStatus | null, defender_error: string, av_products: Array<AvProduct>, firewall: Array<FirewallProfile>, uac: number | null, secure_boot: boolean | null, secure_boot_error: string, reboot_pending: boolean | null, last_update_ms: number | null, };
export type Sensor = { value: number | null, source: string | null, confidence: Confidence | null, note: string | null, };
export type SeriesPoint = { t: number, fps: number | null, ft_avg: number | null, ft_max: number | null, cpu: number, cpu_core_max: number, gpu_util: number | null, ram_pct: number, cpu_temp: number | null, gpu_temp: number | null, cpu_freq: number | null, };
export type ServiceInfo = { name: string, display: string, state: string, start_mode: string, path: string, account: string, pid: number | null, delayed: boolean | null, vendor_class: string, third_party: boolean, candidate: boolean, reason: string, };
export type SessionSummary = { duration_s: number, fps_available: boolean, fps_note: string, frames: number, avg_fps: number | null, 
/**
 * FPS del secondo peggiore.
 */
min_fps: number | null, 
/**
 * 1% low = 1000 / (99° percentile dei tempi di frame)
 */
low1_fps: number | null, 
/**
 * 0,1% low = 1000 / (99,9° percentile dei tempi di frame). Solo con almeno 1000 frame: con meno, il valore
 * dipenderebbe da uno o due frame e non direbbe nulla.
 */
low01_fps: number | null, frametime_avg_ms: number | null, frametime_p99_ms: number | null, frametime_max_ms: number | null, 
/**
 * Frame più lenti di max(3 × mediana, 50 ms): scatti visibili.
 */
stutters: number, 
/**
 * Quota di frame che sono scatti, in percentuale dei frame totali.
 */
stutter_share_pct: number | null, cpu_avg: number, cpu_max: number, cpu_core_max_avg: number, gpu_util_avg: number | null, gpu_util_max: number | null, ram_pct_avg: number, ram_pct_max: number, swap_peak_mb: number, cpu_temp_max: number | null, gpu_temp_max: number | null, cpu_freq_avg: number | null, gpu_throttle: Array<string>, gpu_slowdown_c: number | null, gpu_max_operating_c: number | null, drops: Array<FpsDrop>, anomalies: Array<string>, };
export type SettingRow = { source: string, section: string, name: string, value: string, };
export type SigItemInfo = { path: string, 
/**
 * "valid" | "unsigned" | "invalid" | "unknown" | "missing"
 */
status: "valid" | "unsigned" | "invalid" | "unknown" | "missing", signer: string, detail: string, };
export type Solution = { id: string, 
/**
 * "subito" | "manutenzione" | "hardware"
 */
kind: "subito" | "manutenzione" | "hardware", title: string, 
/**
 * Una sola frase: perché si propone.
 */
why: string, 
/**
 * Le prove e i dettagli, mostrati solo su richiesta.
 */
details: Array<string>, 
/**
 * Pagina dell'app che aiuta a farlo (`#/…`), se esiste.
 */
route: string | null, route_label: string | null, 
/**
 * "critical" | "warning" | "info"
 */
severity: "critical" | "warning" | "info", 
/**
 * `true`: prova misurata o dichiarata da Windows. `false`: indizio da verificare.
 */
real: boolean, 
/**
 * Id dei controlli di salute su cui si basa (per non ripetere lo stesso avviso altrove).
 */
basis: Array<string>, };
export type StabilityReport = { scanned_ms: number, days: number, whea: EventCount | null, disk: EventCount | null, ntfs: EventCount | null, kernel_power: EventCount | null, bugcheck: EventCount | null, display_tdr: EventCount | null, 
/**
 * Categorie che non si sono potute leggere, con il motivo.
 */
errors: Array<[string, string]>, };
export type StartupEntry = { id: string, name: string, command: string, exe: string, scope: string, location: string, approved_path: string, enabled: boolean | null, publisher: string, exists: boolean | null, size: number | null, kind: string, class: string, class_label: string, note: string, candidate: boolean, candidate_reason: string, requires_admin: boolean, };
export type StorageEntry = { name: string, path: string, is_dir: boolean, 
/**
 * `None` = non calcolata entro il limite di tempo.
 */
bytes: number | null, files: number, };
export type StorageScan = { path: string, entries: Array<StorageEntry>, big_files: Array<BigFile>, total_bytes: number, partial: boolean, scanned_files: number, elapsed_ms: number, };
export type Suspect = { area: string, count: number, };
export type ThermalProfile = { 
/**
 * Temperatura massima di riferimento (°C).
 */
tmax: number, bands: Bands, confidence: Confidence, 
/**
 * Da dove viene il numero, in italiano semplice.
 */
source: string, 
/**
 * Pagina ufficiale dove verificare lo SKU esatto.
 */
verify_url: string, };
export type Thresholds = { disk_free_warn_pct: number, disk_free_crit_pct: number, ram_warn_pct: number, ram_crit_pct: number, cpu_avg_warn_pct: number, ssd_wear_warn_pct: number, ssd_wear_crit_pct: number, gpu_driver_age_warn_days: number, update_age_warn_days: number, update_age_crit_days: number, av_signature_warn_days: number, uptime_info_days: number, stability_warn_events: number, stability_crit_events: number, };
export type TidyFile = { id: string, name: string, folder: string, size: number, modified_ms: number, age_days: number, ext: string, };
export type TidyGroup = { id: string, size: number, files: Array<TidyFile>, 
/**
 * Quanto si libererebbe tenendo una sola copia.
 */
reclaimable: number, };
export type TidyScan = { big: Array<TidyFile>, groups: Array<TidyGroup>, reclaimable_bytes: number, 
/**
 * La ricerca si è fermata per tempo o numero di file: potrebbero mancare dei risultati.
 */
partial: boolean, scanned_files: number, elapsed_ms: number, folders: Array<string>, };
export type TrendMetric = { id: string, title: string, unit: string, points: Array<TrendPoint>, latest: number | null, 
/**
 * "ok" | "watch" | "waiting" (pochi dati: nessun giudizio) | "info"
 */
state: "ok" | "watch" | "waiting" | "info", summary: string, caveat: string | null, };
export type TrendPoint = { ts: number, v: number, };
export type TrendsData = { metrics: Array<TrendMetric>, 
/**
 * Cosa non si sta registrando e perché (sensore assente, solo portatili…).
 */
missing: Array<string>, first_ms: number | null, generated_ms: number, };
export type Tri = "yes" | "no" | "unknown";
export type TuneChange = { id: string, key: string, label: string, current: string | null, recommended: string, reason: string, selected: boolean, };
export type TuneFile = { id: string, 
/**
 * "unreal" | "lol" | "cs2"
 */
adapter: string, adapter_label: string, path: string, changes: Array<TuneChange>, 
/**
 * Voci già al valore consigliato.
 */
unchanged: number, notes: Array<string>, 
/**
 * Se non si può scrivere, il motivo (il file resta solo in lettura).
 */
blocked: string | null, };
export type TuneItem = { id: string, title: string, 
/**
 * "ok" | "suggest" | "info" | "unavailable"
 */
state: "ok" | "suggest" | "info" | "unavailable", summary: string, evidence: Array<string>, steps: Array<string>, 
/**
 * Pagina delle Impostazioni di Windows da aprire (vedi `open_windows_setting`).
 */
setting: string | null, };
export type TuneManual = { label: string, value: string, why: string, };
export type TunePc = { gpu_name: string, gpu_vendor: string, vram_gb: number | null, integrated: boolean, gpu_count: number, cpu_threads: number | null, ram_gb: number | null, laptop: boolean | null, width: number, height: number, 
/**
 * Frequenza massima supportata alla risoluzione corrente (se nota), altrimenti quella attuale.
 */
hz: number, hz_current: number, display_name: string, display_device: string, };
export type UpdateItem = { 
/**
 * Identificatore dell'aggiornamento in Windows Update (GUID): serve a installare solo ciò che l'utente ha scelto.
 */
id: string, title: string, 
/**
 * "driver" o "software". Lo script lo chiama `type`; l'interfaccia riceve `kind` e su questo decide cosa preselezionare.
 */
kind: string, categories: string, reboot: boolean | null, kb: string, driver_manufacturer: string, driver_model: string, severity: string, };
export type UpdateScan = { scanned_ms: number, items: Array<UpdateItem>, error: string | null, 
/**
 * Fonte che ha verificato gli aggiornamenti.
 */
verified_by: string, };
export type UpdatesOverview = { items: Array<OverviewItem>, 
/**
 * Modello da cercare sul sito del produttore.
 */
model: string, 
/**
 * Pagina ufficiale del produttore del PC o della scheda madre.
 */
official: OfficialSource | null, 
/**
 * Pagine ufficiali dei driver della scheda video.
 */
gpu_sources: Array<OfficialSource>, 
/**
 * Precauzioni se si decide di aggiornare il BIOS.
 */
bios_precautions: Array<string>, 
/**
 * `None`: la scansione dei driver non è ancora stata fatta.
 */
drivers_scanned_ms: number | null, generated_ms: number, };
export type Verdict = { 
/**
 * "fault" | "mixed" | "limit" | "fixable" | "check" | "fine" | "unknown"
 */
kind: "fault" | "mixed" | "limit" | "fixable" | "check" | "fine" | "unknown", headline: string, detail: string, causes: Array<VerdictCause>, components: Array<VerdictComponent>, session: VerdictSession | null, notes: Array<string>, 
/**
 * Passi che l'utente può fare subito per avere un verdetto più completo:
 * "stability_scan" (leggere il registro eventi di Windows) e "record_session" (registrare una partita).
 */
actions: ("stability_scan" | "record_session")[], 
/**
 * «Cosa fare»: soluzioni concrete (subito, manutenzione, hardware) legate alle prove.
 */
solutions: Array<Solution>, generated_ms: number, };
export type VerdictCause = { 
/**
 * "wear" | "limit" | "fixable"
 */
id: "wear" | "limit" | "fixable", label: string, question: string, 
/**
 * "supported" | "possible" | "not_supported" | "unknown"
 */
status: "supported" | "possible" | "not_supported" | "unknown", summary: string, findings: Array<VerdictFinding>, 
/**
 * Controlli fatti e risultati a posto.
 */
ok: Array<string>, 
/**
 * Che cosa non si è potuto misurare e perché.
 */
missing: Array<string>, };
export type VerdictComponent = { 
/**
 * "cpu" | "gpu" | "ram" | "disk" | "board"
 */
kind: "cpu" | "gpu" | "ram" | "disk" | "board", name: string, details: Array<string>, age_label: string | null, year: number | null, years_old: number | null, };
export type VerdictFinding = { id: string, title: string, summary: string, 
/**
 * "critical" | "warning" | "info"
 */
severity: "critical" | "warning" | "info", 
/**
 * `true`: misura diretta o stato dichiarato da Windows; `false`: indizio o inferenza.
 */
real: boolean, evidence: Array<string>, todo: Array<string>, 
/**
 * "salute" | "partita" | "hardware"
 */
source: "salute" | "partita" | "hardware", };
export type VerdictSession = { id: string, game: string, ended_ms: number, duration_s: number, avg_fps: number | null, fps_available: boolean, 
/**
 * `false` se la partita è troppo breve per essere usata nel verdetto.
 */
used: boolean, };
export type Volume = { mount: string, label: string, fs: string, total_bytes: number, free_bytes: number, removable: boolean, kind: string, disk_number: number | null, };
export type Weights = { hardware: number, temperature: number, performance: number, storage: number, software: number, security: number, };
