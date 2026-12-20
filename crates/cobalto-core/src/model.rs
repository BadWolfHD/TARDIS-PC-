//! Tipi condivisi tra core, comandi e interfaccia.
//!
//! Regola di progetto: un dato che non si riesce a leggere è `None` (o una [`Sensor`]
//! con `value: None` e un motivo), mai uno zero inventato.

use crate::lenient::{lb, lf, li, ls, lu, lv};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

/// Una lettura di sensore con provenienza e affidabilità. `value: None` significa
/// "non disponibile": il motivo è in `note`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Sensor {
    pub value: Option<f64>,
    pub source: Option<String>,
    pub confidence: Option<Confidence>,
    pub note: Option<String>,
}

impl Sensor {
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Sensor { value: None, source: None, confidence: None, note: Some(reason.into()) }
    }
    pub fn reading(value: f64, source: impl Into<String>, confidence: Confidence) -> Self {
        Sensor { value: Some(value), source: Some(source.into()), confidence: Some(confidence), note: None }
    }
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }
}

// ───────────────────────────── Inventario hardware/software ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct OsInfo {
    #[serde(with = "ls")]
    pub caption: String,
    #[serde(with = "ls")]
    pub version: String,
    #[serde(with = "ls")]
    pub build: String,
    #[serde(with = "ls")]
    pub arch: String,
    #[serde(with = "ls")]
    pub hostname: String,
    #[serde(with = "ls")]
    pub user: String,
    #[serde(with = "li")]
    pub last_boot_ms: Option<i64>,
    #[serde(with = "li")]
    pub install_ms: Option<i64>,
    #[serde(with = "ls")]
    pub manufacturer: String,
    #[serde(with = "ls")]
    pub model: String,
    #[serde(with = "lb")]
    pub is_laptop: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct CpuInfo {
    #[serde(with = "ls")]
    pub name: String,
    #[serde(with = "ls")]
    pub manufacturer: String,
    #[serde(with = "lu")]
    pub cores: Option<u64>,
    #[serde(with = "lu")]
    pub threads: Option<u64>,
    /// Frequenza massima dichiarata dal firmware (Win32_Processor.MaxClockSpeed).
    #[serde(with = "lu")]
    pub max_mhz: Option<u64>,
    #[serde(with = "lu")]
    pub l2_kb: Option<u64>,
    #[serde(with = "lu")]
    pub l3_kb: Option<u64>,
    #[serde(with = "ls")]
    pub socket: String,
    #[serde(with = "lu")]
    pub arch_code: Option<u64>,
    #[serde(with = "lb")]
    pub virtualization: Option<bool>,
    #[serde(with = "lu")]
    pub sockets: Option<u64>,
    /// Revisione del microcode letta dal registro di Windows (testo esadecimale); vuota se non leggibile.
    #[serde(with = "ls")]
    pub microcode: String,
}

impl CpuInfo {
    pub fn architecture_label(&self) -> String {
        match self.arch_code {
            Some(0) => "x86".into(),
            Some(5) => "ARM".into(),
            Some(9) => "x64".into(),
            Some(12) => "ARM64".into(),
            _ => "n/d".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct GpuInfo {
    #[serde(with = "ls")]
    pub name: String,
    #[serde(with = "ls")]
    pub vendor: String,
    #[serde(with = "ls")]
    pub driver_version: String,
    #[serde(with = "li")]
    pub driver_date_ms: Option<i64>,
    /// VRAM da registro (qwMemorySize): affidabile oltre i 4 GB.
    #[serde(with = "lu")]
    pub vram_bytes: Option<u64>,
    /// Valore WMI AdapterRAM: saturato a 4 GB, usato solo come ripiego.
    #[serde(with = "lu")]
    pub adapter_ram: Option<u64>,
    #[serde(with = "lu")]
    pub h_res: Option<u64>,
    #[serde(with = "lu")]
    pub v_res: Option<u64>,
    #[serde(with = "lu")]
    pub refresh_hz: Option<u64>,
    #[serde(with = "ls")]
    pub pnp: String,
    #[serde(with = "ls")]
    pub status: String,
    /// Dedotto dal nome (Intel UHD/Iris/Radeon Graphics...). `None` se incerto.
    pub is_integrated: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct RamModule {
    #[serde(with = "ls")]
    pub slot: String,
    #[serde(with = "ls")]
    pub bank: String,
    #[serde(with = "lu")]
    pub capacity: Option<u64>,
    #[serde(with = "lu")]
    pub speed: Option<u64>,
    #[serde(with = "lu")]
    pub configured: Option<u64>,
    #[serde(with = "ls")]
    pub manufacturer: String,
    #[serde(with = "ls")]
    pub part: String,
    #[serde(with = "lu")]
    pub smbios_type: Option<u64>,
    #[serde(with = "lu")]
    pub form: Option<u64>,
}

impl RamModule {
    pub fn type_label(&self) -> String {
        match self.smbios_type {
            Some(20) => "DDR".into(),
            Some(21) => "DDR2".into(),
            Some(24) => "DDR3".into(),
            Some(26) => "DDR4".into(),
            Some(34) => "DDR5".into(),
            Some(27) => "LPDDR".into(),
            Some(28) => "LPDDR2".into(),
            Some(29) => "LPDDR3".into(),
            Some(30) => "LPDDR4".into(),
            Some(35) => "LPDDR5".into(),
            Some(0) | None => "n/d".into(),
            Some(other) => format!("tipo SMBIOS {other}"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct MemoryInfo {
    #[serde(with = "lv")]
    pub modules: Vec<RamModule>,
    #[serde(with = "lu")]
    pub slots: Option<u64>,
    #[serde(with = "lu")]
    pub max_kb: Option<u64>,
    /// Compilato dal core con sysinfo.
    pub total_bytes: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PhysicalDisk {
    #[serde(with = "ls")]
    pub number: String,
    #[serde(with = "ls")]
    pub name: String,
    #[serde(with = "ls")]
    pub media: String,
    #[serde(with = "ls")]
    pub bus: String,
    #[serde(with = "lu")]
    pub size: Option<u64>,
    #[serde(with = "ls")]
    pub health: String,
    #[serde(with = "ls")]
    pub op: String,
    #[serde(with = "ls")]
    pub firmware: String,
    #[serde(with = "lf")]
    pub temp: Option<f64>,
    #[serde(with = "lf")]
    pub temp_max: Option<f64>,
    #[serde(with = "lf")]
    pub wear: Option<f64>,
    #[serde(with = "lu")]
    pub poh: Option<u64>,
    #[serde(with = "lu")]
    pub read_err: Option<u64>,
    #[serde(with = "lu")]
    pub write_err: Option<u64>,
    #[serde(with = "ls")]
    pub reliability_error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct DriveLetterMap {
    #[serde(with = "ls")]
    pub letter: String,
    #[serde(with = "lu")]
    pub disk: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PredictFailure {
    #[serde(with = "ls")]
    pub instance: String,
    #[serde(with = "lb")]
    pub predict: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct DisksSection {
    #[serde(with = "lv")]
    pub physical: Vec<PhysicalDisk>,
    #[serde(with = "lv")]
    pub letters: Vec<DriveLetterMap>,
    #[serde(with = "lv")]
    pub predict: Vec<PredictFailure>,
    #[serde(with = "ls")]
    pub predict_error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Volume {
    pub mount: String,
    pub label: String,
    pub fs: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub removable: bool,
    pub kind: String,
    pub disk_number: Option<u64>,
}

impl Volume {
    pub fn used_pct(&self) -> f64 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.total_bytes - self.free_bytes.min(self.total_bytes)) as f64 * 100.0 / self.total_bytes as f64
        }
    }
    pub fn free_pct(&self) -> f64 {
        100.0 - self.used_pct()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BoardInfo {
    #[serde(with = "ls")]
    pub manufacturer: String,
    #[serde(with = "ls")]
    pub product: String,
    #[serde(with = "ls")]
    pub version: String,
    #[serde(with = "ls")]
    pub bios_vendor: String,
    #[serde(with = "ls")]
    pub bios_version: String,
    #[serde(with = "li")]
    pub bios_date_ms: Option<i64>,
    #[serde(with = "ls")]
    pub bios_name: String,
    #[serde(with = "ls")]
    pub smbios: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct NetAdapter {
    #[serde(with = "ls")]
    pub name: String,
    #[serde(with = "ls")]
    pub desc: String,
    #[serde(with = "lu")]
    pub speed_bps: Option<u64>,
    #[serde(with = "ls")]
    pub media: String,
    #[serde(with = "ls")]
    pub status: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct DefenderStatus {
    #[serde(with = "lb")]
    pub enabled: Option<bool>,
    #[serde(with = "lb")]
    pub realtime: Option<bool>,
    #[serde(with = "lu")]
    pub sig_age_days: Option<u64>,
    #[serde(with = "li")]
    pub sig_updated_ms: Option<i64>,
    #[serde(with = "lb")]
    pub tamper: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AvProduct {
    #[serde(with = "ls")]
    pub name: String,
    #[serde(with = "lu")]
    pub state: Option<u64>,
}

impl AvProduct {
    /// Decodifica di `productState` (SecurityCenter2). Il bit 0x10 del secondo byte indica
    /// «protezione attiva» (es. 0x061100 = Defender attivo, 0x060100 = spento). Formato non
    /// documentato ufficialmente: per Windows Defender si preferisce `Get-MpComputerStatus`;
    /// valori non riconosciuti restituiscono `None` (sconosciuto), non «spento».
    pub fn realtime_on(&self) -> Option<bool> {
        let s = self.state?;
        let b = (s >> 8) & 0xFF;
        if b & 0x10 != 0 {
            Some(true)
        } else if b == 0x00 || b == 0x01 {
            Some(false)
        } else {
            None
        }
    }
    pub fn signatures_current(&self) -> Option<bool> {
        let s = self.state?;
        match s & 0xFF {
            0x00 => Some(true),
            0x10 => Some(false),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct FirewallProfile {
    #[serde(with = "ls")]
    pub name: String,
    #[serde(with = "lb")]
    pub enabled: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SecurityInfo {
    pub defender: Option<DefenderStatus>,
    #[serde(with = "ls")]
    pub defender_error: String,
    #[serde(with = "lv")]
    pub av_products: Vec<AvProduct>,
    #[serde(with = "lv")]
    pub firewall: Vec<FirewallProfile>,
    #[serde(with = "lu")]
    pub uac: Option<u64>,
    #[serde(with = "lb")]
    pub secure_boot: Option<bool>,
    #[serde(with = "ls")]
    pub secure_boot_error: String,
    #[serde(with = "lb")]
    pub reboot_pending: Option<bool>,
    #[serde(with = "li")]
    pub last_update_ms: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PowerPlan {
    #[serde(with = "ls")]
    pub guid: String,
    #[serde(with = "ls")]
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PowerInfo {
    #[serde(with = "ls")]
    pub active_guid: String,
    #[serde(with = "ls")]
    pub active_name: String,
    #[serde(with = "lv")]
    pub plans: Vec<PowerPlan>,
    #[serde(with = "lb")]
    pub has_battery: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct GamingSettings {
    #[serde(with = "lu")]
    pub game_mode_auto: Option<u64>,
    #[serde(with = "lu")]
    pub game_mode_allow: Option<u64>,
    #[serde(with = "lu")]
    pub dvr_enabled: Option<u64>,
    #[serde(with = "lu")]
    pub app_capture: Option<u64>,
    #[serde(with = "lu")]
    pub hags: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CollectionNote {
    pub section: String,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Inventory {
    pub collected_ms: i64,
    pub is_windows: bool,
    pub is_admin: bool,
    pub os: OsInfo,
    pub cpu: CpuInfo,
    pub gpus: Vec<GpuInfo>,
    pub memory: MemoryInfo,
    pub disks: Vec<PhysicalDisk>,
    pub predict_failure: Vec<PredictFailure>,
    pub predict_error: String,
    pub volumes: Vec<Volume>,
    pub board: BoardInfo,
    pub network: Vec<NetAdapter>,
    pub security: SecurityInfo,
    pub power: PowerInfo,
    pub gaming: GamingSettings,
    /// Perché una sezione manca (servizio non disponibile, permessi, sistema non Windows...).
    pub notes: Vec<CollectionNote>,
}

// ───────────────────────────── Monitoraggio live ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct GpuLive {
    pub name: String,
    pub vendor: String,
    pub util_pct: Option<f64>,
    pub temp_c: Option<f64>,
    pub mem_used_mb: Option<f64>,
    pub mem_total_mb: Option<f64>,
    pub core_mhz: Option<f64>,
    pub power_w: Option<f64>,
    pub fan_pct: Option<f64>,
    /// Soglie dichiarate dal driver (nvidia-smi): slowdown / max operativa.
    pub temp_slowdown_c: Option<f64>,
    pub temp_max_operating_c: Option<f64>,
    pub throttle_reasons: Vec<String>,
    pub source: String,
    pub note: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct LiveSample {
    pub ts_ms: i64,
    pub cpu_pct: f64,
    pub cpu_max_core_pct: f64,
    pub cpu_per_core: Vec<f32>,
    pub cpu_freq_mhz: Sensor,
    pub cpu_temp_c: Sensor,
    pub cpu_power_w: Sensor,
    pub mem_used_mb: f64,
    pub mem_total_mb: f64,
    pub mem_avail_mb: f64,
    pub swap_used_mb: f64,
    pub swap_total_mb: f64,
    pub gpus: Vec<GpuLive>,
    pub net_rx_bps: f64,
    pub net_tx_bps: f64,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
}

impl LiveSample {
    pub fn mem_used_pct(&self) -> f64 {
        if self.mem_total_mb <= 0.0 {
            0.0
        } else {
            self.mem_used_mb * 100.0 / self.mem_total_mb
        }
    }
    /// GPU più carica (per le viste riassuntive).
    pub fn busiest_gpu_util(&self) -> Option<f64> {
        self.gpus.iter().filter_map(|g| g.util_pct).fold(None, |a, x| Some(a.map_or(x, |y: f64| y.max(x))))
    }
    pub fn hottest_gpu_temp(&self) -> Option<f64> {
        self.gpus.iter().filter_map(|g| g.temp_c).fold(None, |a, x| Some(a.map_or(x, |y: f64| y.max(x))))
    }
}

/// Gruppo di processi con lo stesso nome (come «App» in Gestione attività).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ProcInfo {
    pub name: String,
    pub count: u32,
    pub pids: Vec<u32>,
    /// % della capacità totale della CPU (0–100), somma dei processi del gruppo.
    pub cpu_pct: f32,
    pub mem_mb: f64,
    pub exe: Option<String>,
    /// Classificazione informativa (vedi `processes.rs`).
    pub class: String,
    pub note: String,
    pub closable: bool,
}

// ───────────────────────────── Dispositivi ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub hostname: String,
    pub is_local: bool,
    pub created_ms: i64,
    pub last_check_ms: Option<i64>,
    pub last_health: Option<u32>,
    pub imported_ms: Option<i64>,
    /// Dati inseriti a mano (es. alimentatore non rilevabile via software).
    pub psu_model: String,
    pub psu_watts: Option<u32>,
    pub notes: String,
}
