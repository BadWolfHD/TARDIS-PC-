//! Sensori: unisce più fonti, ciascuna con la propria affidabilità, e dichiara sempre da
//! dove viene un valore. Se nessuna fonte ha il dato, resta "non disponibile" con il motivo.
//!
//! Fonti (dalla più alla meno affidabile):
//! 1. **Sensori avanzati Cobalto** (sidecar LibreHardwareMonitor, opzionale, richiede
//!    amministratore): temperature core, potenze, frequenze reali. Arrivano da una named pipe.
//! 2. **LibreHardwareMonitor/OpenHardwareMonitor** già in esecuzione (provider WMI).
//! 3. **nvidia-smi** (incluso nel driver NVIDIA): GPU NVIDIA, con soglie del produttore.
//! 4. **Contatori prestazioni Windows** (nessun privilegio): utilizzo GPU e memoria GPU,
//!    prestazione CPU relativa (→ frequenza stimata) e zone termiche ACPI.

use crate::model::*;
use crate::ps::{exec, scripts, Ps};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const PIPE_NAME: &str = r"\\.\pipe\cobalto-sensori";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RawSensor {
    pub hardware: String,
    /// "cpu" | "gpu" | "storage" | "memory" | "mainboard" | "other"
    pub hw_type: String,
    pub name: String,
    /// "Temperature" | "Load" | "Clock" | "Power" | "Fan" | ...
    pub kind: String,
    pub value: f64,
    pub identifier: String,
}

#[derive(Clone, Debug, Default)]
pub struct ThermalZone {
    pub name: String,
    pub celsius: f64,
}

#[derive(Clone, Debug, Default)]
pub struct ProbeGpu {
    pub luid: String,
    pub util: f64,
    pub dedicated_bytes: Option<f64>,
    pub shared_bytes: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct ProbeData {
    pub ts_ms: i64,
    pub cpu_perf_pct: Option<f64>,
    pub gpus: Vec<ProbeGpu>,
    pub zones: Vec<ThermalZone>,
    pub lhm: Vec<RawSensor>,
    pub lhm_ns: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct NvidiaGpu {
    pub index: u32,
    pub name: String,
    pub driver: String,
    pub util: Option<f64>,
    pub temp: Option<f64>,
    pub mem_used_mb: Option<f64>,
    pub mem_total_mb: Option<f64>,
    pub core_mhz: Option<f64>,
    pub power_w: Option<f64>,
    pub fan_pct: Option<f64>,
    pub slowdown_c: Option<f64>,
    pub max_operating_c: Option<f64>,
    pub throttle: Vec<String>,
}

#[derive(Default)]
struct HubState {
    probe: Option<(ProbeData, i64)>,
    nvidia: Vec<NvidiaGpu>,
    nvidia_ts: i64,
    nvidia_missing: bool,
    sidecar: Vec<RawSensor>,
    sidecar_ts: i64,
    probe_running: bool,
    sidecar_connected: bool,
    /// Il sidecar dichiara se il driver PawnIO (installato dall'utente) è presente. `None` = non dichiarato.
    sidecar_pawnio: Option<bool>,
}

pub struct SensorHub {
    state: Mutex<HubState>,
    stop: AtomicBool,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct SensorStatus {
    pub probe_running: bool,
    pub nvidia_smi: bool,
    pub lhm_wmi: Option<String>,
    pub sidecar_connected: bool,
    /// Driver PawnIO presente? Solo se i sensori avanzati sono collegati e lo dichiarano; altrimenti `None`.
    pub pawnio: Option<bool>,
    pub thermal_zone_available: bool,
}

fn now_ms() -> i64 {
    crate::db::now_ms()
}

// ───────────────────────────── parsing (puro, testabile) ─────────────────────────────

pub fn hw_type_from_identifier(id: &str) -> &'static str {
    let first = id.trim_start_matches('/').split('/').next().unwrap_or("").to_lowercase();
    if first.contains("cpu") {
        "cpu"
    } else if first.contains("gpu") || first == "atigpu" || first == "nvidiagpu" {
        "gpu"
    } else if first.contains("nvme") || first.contains("hdd") || first.contains("ssd") || first.contains("storage") {
        "storage"
    } else if first.contains("ram") || first.contains("memory") {
        "memory"
    } else if first.contains("lpc") || first.contains("mainboard") || first.contains("motherboard") {
        "mainboard"
    } else {
        "other"
    }
}

pub fn parse_probe_line(line: &str) -> Option<ProbeData> {
    let v: Value = serde_json::from_str(line.trim().trim_start_matches('\u{feff}')).ok()?;
    let mut p = ProbeData { ts_ms: crate::lenient::get_f64(&v, "ts").map(|x| x as i64).unwrap_or_else(now_ms), ..Default::default() };
    p.cpu_perf_pct = crate::lenient::get_f64(&v, "cpu_perf").filter(|x| *x >= 0.0 && *x < 1000.0);
    let arr = |key: &str| -> Vec<Value> {
        match v.get(key) {
            Some(Value::Array(a)) => a.clone(),
            Some(o @ Value::Object(_)) => vec![o.clone()],
            _ => vec![],
        }
    };
    for g in arr("gpu") {
        p.gpus.push(ProbeGpu {
            luid: crate::lenient::get_str(&g, "luid").unwrap_or_default(),
            util: crate::lenient::get_f64(&g, "util").unwrap_or(0.0).clamp(0.0, 100.0),
            dedicated_bytes: crate::lenient::get_f64(&g, "dedicated"),
            shared_bytes: crate::lenient::get_f64(&g, "shared"),
        });
    }
    for z in arr("thermal") {
        if let Some(k) = crate::lenient::get_f64(&z, "kelvin") {
            let c = k - 273.15;
            // Scarta valori palesemente non plausibili (alcuni firmware riportano 0 K o costanti).
            if c > 5.0 && c < 130.0 {
                p.zones.push(ThermalZone { name: crate::lenient::get_str(&z, "name").unwrap_or_default(), celsius: c });
            }
        }
    }
    p.lhm_ns = crate::lenient::get_str(&v, "lhm_ns");
    for s in arr("lhm") {
        let identifier = crate::lenient::get_str(&s, "identifier").unwrap_or_default();
        if let Some(value) = crate::lenient::get_f64(&s, "value") {
            p.lhm.push(RawSensor {
                hardware: String::new(),
                hw_type: hw_type_from_identifier(&identifier).into(),
                name: crate::lenient::get_str(&s, "name").unwrap_or_default(),
                kind: crate::lenient::get_str(&s, "type").unwrap_or_default(),
                value,
                identifier,
            });
        }
    }
    Some(p)
}

/// Nome dell'eseguibile dei sensori avanzati distribuito con l'app (componente opzionale).
pub const SIDECAR_EXE: &str = "CobaltoSensori.exe";

/// Cerca l'eseguibile dei sensori avanzati accanto all'app (cartella, `resources`, `sensors`).
pub fn find_sidecar(dirs: &[std::path::PathBuf]) -> Option<std::path::PathBuf> {
    for d in dirs {
        for sub in ["", "sensors", "resources/sensors"] {
            let c = if sub.is_empty() { d.join(SIDECAR_EXE) } else { d.join(sub).join(SIDECAR_EXE) };
            if c.is_file() {
                return Some(c);
            }
        }
    }
    None
}

/// Avvia il sidecar (finestra nascosta). Da chiamare solo se l'app è già in esecuzione come amministratore:
/// il sidecar legge i sensori della scheda madre e termina da solo quando l'app si chiude (`--parent-pid`).
pub fn launch_sidecar(exe: &std::path::Path) -> std::io::Result<std::process::Child> {
    let mut c = std::process::Command::new(exe);
    c.arg("--parent-pid").arg(std::process::id().to_string()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    crate::ps::hide_window(&mut c);
    c.spawn()
}

pub fn parse_sidecar_line(line: &str) -> Option<Vec<RawSensor>> {
    let v: Value = serde_json::from_str(line.trim().trim_start_matches('\u{feff}')).ok()?;
    let arr = v.get("sensors")?.as_array()?;
    let mut out = Vec::new();
    for s in arr {
        let value = crate::lenient::get_f64(s, "value")?;
        if !value.is_finite() {
            continue;
        }
        let identifier = crate::lenient::get_str(s, "identifier").unwrap_or_default();
        out.push(RawSensor {
            hardware: crate::lenient::get_str(s, "hardware").unwrap_or_default(),
            hw_type: crate::lenient::get_str(s, "hw_type").unwrap_or_else(|| hw_type_from_identifier(&identifier).into()),
            name: crate::lenient::get_str(s, "name").unwrap_or_default(),
            kind: crate::lenient::get_str(s, "type").unwrap_or_default(),
            value,
            identifier,
        });
    }
    Some(out)
}

/// Legge dal messaggio del sidecar se il driver PawnIO è presente (`None` se il campo manca: versioni vecchie).
pub fn parse_sidecar_pawnio(line: &str) -> Option<bool> {
    let v: Value = serde_json::from_str(line.trim().trim_start_matches('\u{feff}')).ok()?;
    v.get("pawnio")?.as_bool()
}

/// Frase per quando i sensori avanzati sono attivi ma il driver PawnIO manca: dice la causa vera, senza promettere nulla.
const PAWNIO_MISSING: &str = "Per leggere questo dato serve il driver PawnIO, che Cobalto non installa da solo e che non è stato trovato. Se vuoi, installalo tu (vedi Impostazioni → Sensori); senza, Cobalto funziona lo stesso.";

fn is_kind(s: &RawSensor, kind: &str) -> bool {
    s.kind.eq_ignore_ascii_case(kind)
}

fn plausible_temp(v: f64) -> bool {
    v > 0.0 && v < 125.0
}

/// Sceglie la temperatura "della CPU" tra i sensori grezzi, in ordine di preferenza.
pub fn pick_cpu_temp(raw: &[RawSensor]) -> Option<(f64, String)> {
    let cpu: Vec<&RawSensor> = raw.iter().filter(|s| s.hw_type == "cpu" && is_kind(s, "Temperature") && plausible_temp(s.value)).collect();
    let find = |needle: &str| cpu.iter().find(|s| s.name.to_lowercase().contains(needle));
    for key in ["cpu package", "core (tctl/tdie)", "tctl", "core max", "ccds max", "cpu die"] {
        if let Some(s) = find(key) {
            return Some((s.value, s.name.clone()));
        }
    }
    let mut cores: Vec<&&RawSensor> = cpu.iter().filter(|s| s.name.to_lowercase().starts_with("core")).collect();
    if cores.is_empty() {
        cores = cpu.iter().collect();
    }
    cores.iter().map(|s| s.value).fold(None, |a: Option<f64>, x| Some(a.map_or(x, |y| y.max(x)))).map(|m| (m, "massimo dei core".to_string()))
}

pub fn pick_cpu_power(raw: &[RawSensor]) -> Option<f64> {
    raw.iter()
        .filter(|s| s.hw_type == "cpu" && is_kind(s, "Power") && s.value >= 0.0 && s.value < 1000.0)
        .find(|s| {
            let n = s.name.to_lowercase();
            n.contains("package")
        })
        .map(|s| s.value)
}

/// Frequenza reale: media dei clock "CPU Core #n" (MHz).
pub fn pick_cpu_clock(raw: &[RawSensor]) -> Option<f64> {
    let v: Vec<f64> = raw
        .iter()
        .filter(|s| s.hw_type == "cpu" && is_kind(s, "Clock") && s.value > 100.0 && s.value < 10000.0)
        .filter(|s| {
            let n = s.name.to_lowercase();
            n.contains("core") && !n.contains("bus") && !n.contains("effective")
        })
        .map(|s| s.value)
        .collect();
    if v.is_empty() {
        None
    } else {
        Some(v.iter().sum::<f64>() / v.len() as f64)
    }
}

pub fn pick_gpu_from_raw(raw: &[RawSensor]) -> Vec<GpuLive> {
    // Raggruppa per identificatore hardware ("/gpu-nvidia/0", "/gpu-amd/0", ...).
    let mut groups: HashMap<String, Vec<&RawSensor>> = HashMap::new();
    for s in raw.iter().filter(|s| s.hw_type == "gpu") {
        let parts: Vec<&str> = s.identifier.trim_start_matches('/').split('/').collect();
        let key = if parts.len() >= 2 { format!("/{}/{}", parts[0], parts[1]) } else { s.hardware.clone() };
        groups.entry(key).or_default().push(s);
    }
    let mut keys: Vec<_> = groups.keys().cloned().collect();
    keys.sort();
    let mut out = Vec::new();
    for k in keys {
        let g = &groups[&k];
        let name = g.iter().map(|s| s.hardware.clone()).find(|h| !h.is_empty()).unwrap_or_else(|| k.clone());
        let temp = g.iter().filter(|s| is_kind(s, "Temperature") && plausible_temp(s.value)).find(|s| {
            let n = s.name.to_lowercase();
            n == "gpu core" || n.contains("gpu core") || n.contains("gpu temperature")
        });
        let temp = temp.or_else(|| g.iter().find(|s| is_kind(s, "Temperature") && plausible_temp(s.value)));
        let util = g.iter().find(|s| is_kind(s, "Load") && s.name.to_lowercase() == "gpu core");
        let clock = g.iter().find(|s| is_kind(s, "Clock") && s.name.to_lowercase() == "gpu core");
        let power = g.iter().find(|s| is_kind(s, "Power") && (s.name.to_lowercase().contains("package") || s.name.to_lowercase().contains("gpu")));
        out.push(GpuLive {
            name,
            vendor: if k.contains("nvidia") {
                "NVIDIA".into()
            } else if k.contains("amd") || k.contains("ati") {
                "AMD".into()
            } else if k.contains("intel") {
                "Intel".into()
            } else {
                String::new()
            },
            util_pct: util.map(|s| s.value.clamp(0.0, 100.0)),
            temp_c: temp.map(|s| s.value),
            core_mhz: clock.map(|s| s.value),
            power_w: power.map(|s| s.value),
            source: "Sensori avanzati".into(),
            ..Default::default()
        });
    }
    out
}

pub fn disk_temps_from_raw(raw: &[RawSensor]) -> Vec<(String, f64)> {
    raw.iter()
        .filter(|s| s.hw_type == "storage" && is_kind(s, "Temperature") && plausible_temp(s.value))
        .map(|s| (if s.hardware.is_empty() { s.identifier.clone() } else { s.hardware.clone() }, s.value))
        .collect()
}

// ───────────────────────────── nvidia-smi ─────────────────────────────

fn xml_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let s = xml.find(&open)? + open.len();
    let e = xml[s..].find(&close)? + s;
    Some(xml[s..e].trim())
}

fn num_in(s: &str) -> Option<f64> {
    let t: String = s.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
    t.parse::<f64>().ok()
}

fn xml_num(xml: &str, tag: &str) -> Option<f64> {
    xml_tag(xml, tag).and_then(num_in)
}

/// Interpreta `nvidia-smi -q -x`. Valori "N/A" restano `None`.
pub fn parse_nvidia_xml(xml: &str) -> Vec<NvidiaGpu> {
    let driver = xml_tag(xml, "driver_version").unwrap_or("").to_string();
    let mut out = Vec::new();
    let mut rest = xml;
    let mut index = 0u32;
    while let Some(start) = rest.find("<gpu ") {
        let after = &rest[start..];
        let end = match after.find("</gpu>") {
            Some(e) => e,
            None => break,
        };
        let block = &after[..end];
        let mut reasons = Vec::new();
        for (tag, label) in [
            ("clocks_throttle_reason_sw_thermal_slowdown", "rallentamento termico software"),
            ("clocks_throttle_reason_hw_thermal_slowdown", "rallentamento termico hardware"),
            ("clocks_throttle_reason_sw_power_cap", "limite di potenza"),
            ("clocks_throttle_reason_hw_power_brake_slowdown", "freno di potenza hardware"),
            ("clocks_throttle_reason_hw_slowdown", "rallentamento hardware"),
            ("clocks_event_reason_sw_thermal_slowdown", "rallentamento termico software"),
            ("clocks_event_reason_hw_thermal_slowdown", "rallentamento termico hardware"),
            ("clocks_event_reason_sw_power_cap", "limite di potenza"),
            ("clocks_event_reason_hw_slowdown", "rallentamento hardware"),
        ] {
            if xml_tag(block, tag).map(|v| v.eq_ignore_ascii_case("Active")).unwrap_or(false) && !reasons.contains(&label.to_string()) {
                reasons.push(label.to_string());
            }
        }
        out.push(NvidiaGpu {
            index,
            name: xml_tag(block, "product_name").unwrap_or("NVIDIA GPU").to_string(),
            driver: driver.clone(),
            util: xml_num(block, "gpu_util"),
            temp: xml_num(block, "gpu_temp"),
            mem_used_mb: xml_tag(block, "fb_memory_usage").and_then(|m| xml_num(m, "used")),
            mem_total_mb: xml_tag(block, "fb_memory_usage").and_then(|m| xml_num(m, "total")),
            core_mhz: xml_tag(block, "clocks").and_then(|c| xml_num(c, "graphics_clock")),
            power_w: xml_num(block, "power_draw").or_else(|| xml_num(block, "instant_power_draw")),
            fan_pct: xml_num(block, "fan_speed"),
            slowdown_c: xml_num(block, "gpu_temp_slow_threshold"),
            max_operating_c: xml_num(block, "gpu_temp_max_gpu_threshold"),
            throttle: reasons,
        });
        index += 1;
        rest = &after[end + 6..];
    }
    out
}

fn nvidia_smi_candidates() -> Vec<String> {
    let mut v = vec!["nvidia-smi".to_string()];
    if cfg!(windows) {
        v.push(crate::paths::windir().join("System32").join("nvidia-smi.exe").to_string_lossy().into_owned());
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            v.push(std::path::PathBuf::from(pf).join("NVIDIA Corporation").join("NVSMI").join("nvidia-smi.exe").to_string_lossy().into_owned());
        }
    }
    v
}

fn run_nvidia_smi() -> Option<Vec<NvidiaGpu>> {
    for exe in nvidia_smi_candidates() {
        let mut c = Command::new(&exe);
        c.args(["-q", "-x"]);
        if let Ok(o) = exec(c, Duration::from_secs(8)) {
            if o.ok() && o.stdout.contains("<nvidia_smi_log>") {
                return Some(parse_nvidia_xml(&o.stdout));
            }
        }
    }
    None
}

// ───────────────────────────── hub ─────────────────────────────

impl SensorHub {
    pub fn new() -> Arc<SensorHub> {
        Arc::new(SensorHub { state: Mutex::new(HubState::default()), stop: AtomicBool::new(false) })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HubState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Avvia i thread di raccolta. Le fonti non presenti vengono semplicemente ignorate.
    pub fn start(self: &Arc<Self>, ps: Ps) {
        // 1) sonda PowerShell persistente (solo Windows)
        if ps.available() {
            let hub = self.clone();
            let ps2 = ps.clone();
            std::thread::Builder::new().name("cobalto-probe".into()).spawn(move || hub.probe_loop(ps2)).ok();
        }
        // 2) nvidia-smi
        let hub = self.clone();
        std::thread::Builder::new().name("cobalto-nvidia".into()).spawn(move || hub.nvidia_loop()).ok();
        // 3) named pipe dei sensori avanzati (solo Windows)
        if cfg!(windows) {
            let hub = self.clone();
            std::thread::Builder::new().name("cobalto-pipe".into()).spawn(move || hub.pipe_loop()).ok();
        }
    }

    fn probe_loop(self: Arc<Self>, ps: Ps) {
        let mut failures = 0u32;
        while !self.stop.load(Ordering::SeqCst) {
            match ps.spawn_persistent(&scripts::PROBE) {
                Ok(mut child) => {
                    self.lock().probe_running = true;
                    let started = std::time::Instant::now();
                    if let Some(out) = child.stdout.take() {
                        for line in BufReader::new(out).lines().map_while(Result::ok) {
                            if self.stop.load(Ordering::SeqCst) {
                                break;
                            }
                            if let Some(p) = parse_probe_line(&line) {
                                self.lock().probe = Some((p, now_ms()));
                            }
                        }
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    self.lock().probe_running = false;
                    if started.elapsed() > Duration::from_secs(60) {
                        failures = 0;
                    } else {
                        failures += 1;
                    }
                }
                Err(_) => failures += 1,
            }
            if failures >= 5 {
                break; // PowerShell non utilizzabile: smettiamo di insistere.
            }
            std::thread::sleep(Duration::from_secs(3 * failures.max(1) as u64));
        }
    }

    fn nvidia_loop(self: Arc<Self>) {
        let mut misses = 0;
        while !self.stop.load(Ordering::SeqCst) {
            match run_nvidia_smi() {
                Some(g) => {
                    misses = 0;
                    let mut st = self.lock();
                    st.nvidia = g;
                    st.nvidia_ts = now_ms();
                    st.nvidia_missing = false;
                }
                None => {
                    misses += 1;
                    let mut st = self.lock();
                    st.nvidia.clear();
                    st.nvidia_missing = true;
                    drop(st);
                    if misses >= 3 {
                        // Nessuna GPU NVIDIA o nvidia-smi assente: riprova ogni 60 s.
                        for _ in 0..60 {
                            if self.stop.load(Ordering::SeqCst) {
                                return;
                            }
                            std::thread::sleep(Duration::from_secs(1));
                        }
                        continue;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(1800));
        }
    }

    fn pipe_loop(self: Arc<Self>) {
        while !self.stop.load(Ordering::SeqCst) {
            match std::fs::OpenOptions::new().read(true).open(PIPE_NAME) {
                Ok(f) => {
                    self.lock().sidecar_connected = true;
                    for line in BufReader::new(f).lines().map_while(Result::ok) {
                        if self.stop.load(Ordering::SeqCst) {
                            break;
                        }
                        if let Some(s) = parse_sidecar_line(&line) {
                            let mut st = self.lock();
                            st.sidecar = s;
                            st.sidecar_pawnio = parse_sidecar_pawnio(&line);
                            st.sidecar_ts = now_ms();
                        }
                    }
                    let mut st = self.lock();
                    st.sidecar_connected = false;
                    st.sidecar_pawnio = None;
                    st.sidecar.clear();
                }
                Err(_) => std::thread::sleep(Duration::from_secs(4)),
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    pub fn status(&self) -> SensorStatus {
        let st = self.lock();
        SensorStatus {
            probe_running: st.probe_running,
            nvidia_smi: !st.nvidia.is_empty() && now_ms() - st.nvidia_ts < 10_000,
            lhm_wmi: st.probe.as_ref().and_then(|(p, ts)| if now_ms() - *ts < 15_000 { p.lhm_ns.clone() } else { None }),
            sidecar_connected: st.sidecar_connected && now_ms() - st.sidecar_ts < 5_000,
            pawnio: if st.sidecar_connected && now_ms() - st.sidecar_ts < 5_000 { st.sidecar_pawnio } else { None },
            thermal_zone_available: st.probe.as_ref().map(|(p, _)| !p.zones.is_empty()).unwrap_or(false),
        }
    }

    /// Temperatura CPU: sensori avanzati > LHM già attivo > zona termica ACPI (bassa affidabilità).
    pub fn cpu_temp(&self) -> Sensor {
        let st = self.lock();
        let fresh = now_ms();
        if fresh - st.sidecar_ts < 5_000 {
            if let Some((v, name)) = pick_cpu_temp(&st.sidecar) {
                return Sensor::reading(v, "Sensori avanzati Cobalto", Confidence::High).with_note(format!("sensore: {name}"));
            }
        }
        if let Some((p, ts)) = &st.probe {
            if fresh - *ts < 15_000 {
                if let Some((v, name)) = pick_cpu_temp(&p.lhm) {
                    return Sensor::reading(v, p.lhm_ns.clone().unwrap_or_else(|| "LibreHardwareMonitor".into()), Confidence::High).with_note(format!("sensore: {name}"));
                }
                if let Some(z) = p.zones.iter().map(|z| z.celsius).fold(None, |a: Option<f64>, x| Some(a.map_or(x, |y| y.max(x)))) {
                    return Sensor::reading(z, "Zona termica ACPI di Windows", Confidence::Low)
                        .with_note("Indicativa: è la temperatura di una zona termica del PC, non necessariamente quella dei core della CPU.");
                }
            }
        }
        if fresh - st.sidecar_ts < 5_000 && st.sidecar_pawnio == Some(false) {
            return Sensor::unavailable(PAWNIO_MISSING);
        }
        Sensor::unavailable(
            "Windows non espone la temperatura dei core della CPU senza un driver di sensori. Abilita i «sensori avanzati» nelle Impostazioni (richiede amministratore) oppure avvia LibreHardwareMonitor.",
        )
    }

    pub fn cpu_power(&self) -> Sensor {
        let st = self.lock();
        if now_ms() - st.sidecar_ts < 5_000 {
            if let Some(w) = pick_cpu_power(&st.sidecar) {
                return Sensor::reading(w, "Sensori avanzati Cobalto", Confidence::High);
            }
        }
        if let Some((p, ts)) = &st.probe {
            if now_ms() - *ts < 15_000 {
                if let Some(w) = pick_cpu_power(&p.lhm) {
                    return Sensor::reading(w, p.lhm_ns.clone().unwrap_or_default(), Confidence::High);
                }
            }
        }
        if now_ms() - st.sidecar_ts < 5_000 && st.sidecar_pawnio == Some(false) {
            return Sensor::unavailable(PAWNIO_MISSING);
        }
        Sensor::unavailable("Il consumo della CPU richiede i sensori avanzati (amministratore).")
    }

    /// Frequenza CPU: reale dai sensori avanzati; altrimenti stimata da «% prestazione del processore».
    pub fn cpu_freq(&self, base_mhz: Option<u64>) -> Sensor {
        let st = self.lock();
        let fresh = now_ms();
        if fresh - st.sidecar_ts < 5_000 {
            if let Some(f) = pick_cpu_clock(&st.sidecar) {
                return Sensor::reading(f, "Sensori avanzati Cobalto", Confidence::High);
            }
        }
        if let Some((p, ts)) = &st.probe {
            if fresh - *ts < 15_000 {
                if let Some(f) = pick_cpu_clock(&p.lhm) {
                    return Sensor::reading(f, p.lhm_ns.clone().unwrap_or_default(), Confidence::High);
                }
                if let (Some(perf), Some(base)) = (p.cpu_perf_pct, base_mhz) {
                    return Sensor::reading(perf / 100.0 * base as f64, "Stima da «% prestazione del processore» di Windows", Confidence::Medium)
                        .with_note("Stima: percentuale di prestazione × frequenza dichiarata. Con il turbo può superare la frequenza base.");
                }
            }
        }
        Sensor::unavailable("Frequenza non disponibile su questo sistema.")
    }

    /// Elenco GPU con tutte le fonti unite. `known` è l'elenco GPU dell'inventario.
    pub fn gpus(&self, known: &[GpuInfo]) -> Vec<GpuLive> {
        let st = self.lock();
        let fresh = now_ms();
        let mut out: Vec<GpuLive> = Vec::new();
        let nv_ok = fresh - st.nvidia_ts < 10_000;
        if nv_ok {
            for g in &st.nvidia {
                out.push(GpuLive {
                    name: g.name.clone(),
                    vendor: "NVIDIA".into(),
                    util_pct: g.util,
                    temp_c: g.temp,
                    mem_used_mb: g.mem_used_mb,
                    mem_total_mb: g.mem_total_mb,
                    core_mhz: g.core_mhz,
                    power_w: g.power_w,
                    fan_pct: g.fan_pct,
                    temp_slowdown_c: g.slowdown_c,
                    temp_max_operating_c: g.max_operating_c,
                    throttle_reasons: g.throttle.clone(),
                    source: "nvidia-smi (driver NVIDIA)".into(),
                    note: None,
                });
            }
        }
        // Sensori avanzati / LHM per le GPU non NVIDIA (o per completare i campi mancanti).
        let mut raw_gpus: Vec<GpuLive> = Vec::new();
        if fresh - st.sidecar_ts < 5_000 {
            raw_gpus = pick_gpu_from_raw(&st.sidecar);
        } else if let Some((p, ts)) = &st.probe {
            if fresh - *ts < 15_000 {
                raw_gpus = pick_gpu_from_raw(&p.lhm);
            }
        }
        for rg in raw_gpus {
            if rg.vendor == "NVIDIA" && nv_ok {
                continue;
            }
            out.push(rg);
        }
        // Contatori di Windows: utilizzo e memoria per adattatore (non riportano il nome).
        let counters: Vec<ProbeGpu> = match &st.probe {
            Some((p, ts)) if fresh - *ts < 15_000 => p.gpus.clone(),
            _ => vec![],
        };
        // Se non abbiamo nessuna GPU da altre fonti, usa l'inventario per i nomi.
        if out.is_empty() {
            for k in known.iter().filter(|g| !g.name.to_lowercase().contains("basic render") && !g.name.to_lowercase().contains("microsoft basic")) {
                out.push(GpuLive { name: k.name.clone(), vendor: k.vendor.clone(), source: "Inventario".into(), ..Default::default() });
            }
        }
        // Attribuzione dei contatori: solo se non ambigua.
        let candidates: Vec<&ProbeGpu> = counters.iter().filter(|c| c.dedicated_bytes.unwrap_or(0.0) > 0.0 || c.util > 0.0).collect();
        let need_util: Vec<usize> = out.iter().enumerate().filter(|(_, g)| g.util_pct.is_none()).map(|(i, _)| i).collect();
        if !need_util.is_empty() {
            if need_util.len() == 1 && !candidates.is_empty() {
                // Un solo GPU senza utilizzo: scegli l'adattatore con più memoria dedicata in uso
                // soltanto se è l'unico candidato "significativo".
                let best = candidates.iter().max_by(|a, b| a.dedicated_bytes.unwrap_or(0.0).partial_cmp(&b.dedicated_bytes.unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
                let ambiguous = out.len() > 1 && candidates.len() > 1;
                if let (Some(b), false) = (best, ambiguous) {
                    let g = &mut out[need_util[0]];
                    g.util_pct = Some(b.util);
                    if g.mem_used_mb.is_none() {
                        g.mem_used_mb = b.dedicated_bytes.map(|x| x / 1_048_576.0);
                    }
                    g.source = "Contatori prestazioni di Windows".into();
                }
            } else if need_util.len() > 1 {
                for &i in &need_util {
                    out[i].note = Some("Più schede video: Windows non indica quale adattatore corrisponde a quale scheda, quindi l'utilizzo non è attribuito a una scheda precisa.".into());
                }
            }
        }
        for g in &mut out {
            if g.temp_c.is_none() && g.note.is_none() {
                g.note = Some("Temperatura non disponibile per questa scheda senza i sensori avanzati.".into());
            }
        }
        out
    }

    pub fn disk_temps(&self) -> Vec<(String, f64)> {
        let st = self.lock();
        if now_ms() - st.sidecar_ts < 5_000 {
            return disk_temps_from_raw(&st.sidecar);
        }
        if let Some((p, ts)) = &st.probe {
            if now_ms() - *ts < 15_000 {
                return disk_temps_from_raw(&p.lhm);
            }
        }
        vec![]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_sidecar_only_where_it_really_is() {
        let d = tempfile::tempdir().unwrap();
        let dirs = vec![d.path().to_path_buf()];
        assert!(find_sidecar(&dirs).is_none());
        std::fs::create_dir_all(d.path().join("sensors")).unwrap();
        std::fs::write(d.path().join("sensors").join(SIDECAR_EXE), b"x").unwrap();
        assert_eq!(find_sidecar(&dirs).unwrap(), d.path().join("sensors").join(SIDECAR_EXE));
        // una cartella con lo stesso nome non è un eseguibile
        let e = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(e.path().join(SIDECAR_EXE)).unwrap();
        assert!(find_sidecar(&[e.path().to_path_buf()]).is_none());
    }

    use super::*;

    fn raw(hw_type: &str, name: &str, kind: &str, value: f64, id: &str) -> RawSensor {
        RawSensor { hardware: "X".into(), hw_type: hw_type.into(), name: name.into(), kind: kind.into(), value, identifier: id.into() }
    }

    #[test]
    fn hw_type_from_lhm_identifiers() {
        assert_eq!(hw_type_from_identifier("/intelcpu/0/temperature/0"), "cpu");
        assert_eq!(hw_type_from_identifier("/amdcpu/0/load/0"), "cpu");
        assert_eq!(hw_type_from_identifier("/gpu-nvidia/0/temperature/0"), "gpu");
        assert_eq!(hw_type_from_identifier("/nvme/0/temperature/0"), "storage");
        assert_eq!(hw_type_from_identifier("/lpc/nct6798d/0/fan/1"), "mainboard");
    }

    #[test]
    fn picks_package_temp_before_cores() {
        let r = vec![
            raw("cpu", "Core #1", "Temperature", 60.0, "/intelcpu/0/temperature/1"),
            raw("cpu", "CPU Package", "Temperature", 65.0, "/intelcpu/0/temperature/9"),
            raw("cpu", "Core #2", "Temperature", 70.0, "/intelcpu/0/temperature/2"),
        ];
        assert_eq!(pick_cpu_temp(&r).unwrap().0, 65.0);
        let amd = vec![raw("cpu", "Core (Tctl/Tdie)", "Temperature", 55.0, "/amdcpu/0/temperature/0")];
        assert_eq!(pick_cpu_temp(&amd).unwrap().0, 55.0);
        assert!(pick_cpu_temp(&[]).is_none());
        // 0 °C e valori assurdi non sono letture.
        assert!(pick_cpu_temp(&[raw("cpu", "CPU Package", "Temperature", 0.0, "")]).is_none());
    }

    #[test]
    fn clock_is_average_of_core_clocks_only() {
        let r = vec![raw("cpu", "CPU Core #1", "Clock", 4000.0, ""), raw("cpu", "CPU Core #2", "Clock", 4400.0, ""), raw("cpu", "Bus Speed", "Clock", 100.0, "")];
        assert_eq!(pick_cpu_clock(&r), Some(4200.0));
    }

    #[test]
    fn probe_line_parsing_discards_implausible_zones() {
        let line = r#"{"ts":1,"cpu_perf":112.5,"gpu":[{"luid":"0x0_0x1","util":37.2,"dedicated":1073741824,"shared":0}],"thermal":[{"name":"tz0","kelvin":318.15},{"name":"tz1","kelvin":0}],"lhm_ns":"root\\LibreHardwareMonitor","lhm":[{"name":"CPU Package","type":"Temperature","value":61.5,"identifier":"/intelcpu/0/temperature/16"}]}"#;
        let p = parse_probe_line(line).unwrap();
        assert_eq!(p.cpu_perf_pct, Some(112.5));
        assert_eq!(p.gpus.len(), 1);
        assert_eq!(p.zones.len(), 1);
        assert!((p.zones[0].celsius - 45.0).abs() < 0.01);
        assert_eq!(p.lhm[0].hw_type, "cpu");
        assert!(parse_probe_line("non json").is_none());
    }

    const NV_XML: &str = r#"<?xml version="1.0" ?>
<nvidia_smi_log>
  <driver_version>560.94</driver_version>
  <attached_gpus>1</attached_gpus>
  <gpu id="00000000:01:00.0">
    <product_name>NVIDIA GeForce RTX 3060</product_name>
    <fb_memory_usage><total>12288 MiB</total><reserved>244 MiB</reserved><used>1043 MiB</used><free>11000 MiB</free></fb_memory_usage>
    <utilization><gpu_util>23 %</gpu_util><memory_util>8 %</memory_util></utilization>
    <temperature><gpu_temp>51 C</gpu_temp><gpu_temp_max_threshold>98 C</gpu_temp_max_threshold><gpu_temp_slow_threshold>95 C</gpu_temp_slow_threshold><gpu_temp_max_gpu_threshold>93 C</gpu_temp_max_gpu_threshold></temperature>
    <fan_speed>35 %</fan_speed>
    <clocks_throttle_reasons><clocks_throttle_reason_sw_thermal_slowdown>Not Active</clocks_throttle_reason_sw_thermal_slowdown><clocks_throttle_reason_sw_power_cap>Active</clocks_throttle_reason_sw_power_cap></clocks_throttle_reasons>
    <gpu_power_readings><power_draw>78.12 W</power_draw></gpu_power_readings>
    <clocks><graphics_clock>1807 MHz</graphics_clock><sm_clock>1807 MHz</sm_clock></clocks>
  </gpu>
</nvidia_smi_log>"#;

    #[test]
    fn parses_nvidia_xml_with_vendor_thresholds() {
        let g = parse_nvidia_xml(NV_XML);
        assert_eq!(g.len(), 1);
        let g = &g[0];
        assert_eq!(g.name, "NVIDIA GeForce RTX 3060");
        assert_eq!(g.util, Some(23.0));
        assert_eq!(g.temp, Some(51.0));
        assert_eq!(g.max_operating_c, Some(93.0));
        assert_eq!(g.slowdown_c, Some(95.0));
        assert_eq!(g.mem_used_mb, Some(1043.0));
        assert_eq!(g.mem_total_mb, Some(12288.0));
        assert_eq!(g.core_mhz, Some(1807.0));
        assert_eq!(g.power_w, Some(78.12));
        assert_eq!(g.throttle, vec!["limite di potenza".to_string()]);
    }

    #[test]
    fn nvidia_na_values_stay_none() {
        let xml = "<nvidia_smi_log><gpu id=\"x\"><product_name>X</product_name><fan_speed>N/A</fan_speed></gpu></nvidia_smi_log>";
        let g = parse_nvidia_xml(xml);
        assert_eq!(g[0].fan_pct, None);
    }

    #[test]
    fn sidecar_declares_whether_pawnio_is_present() {
        assert_eq!(parse_sidecar_pawnio(r#"{"pawnio":false,"sensors":[]}"#), Some(false));
        assert_eq!(parse_sidecar_pawnio(r#"{"pawnio":true,"sensors":[]}"#), Some(true));
        // versioni vecchie del sidecar o campo non booleano: non si indovina
        assert_eq!(parse_sidecar_pawnio(r#"{"sensors":[]}"#), None);
        assert_eq!(parse_sidecar_pawnio(r#"{"pawnio":"si","sensors":[]}"#), None);
        assert_eq!(parse_sidecar_pawnio("non json"), None);
        // il nuovo campo non rovina la lettura dei sensori
        let l = r#"{"pawnio":false,"sensors":[{"hardware":"GPU","hw_type":"gpu","name":"GPU Core","type":"Temperature","value":61.0,"identifier":"/gpu-nvidia/0/temperature/0"}]}"#;
        assert_eq!(parse_sidecar_line(l).unwrap().len(), 1);
    }

    #[test]
    fn missing_pawnio_is_named_only_when_the_sidecar_says_so() {
        let hub = SensorHub::new();
        // sensori avanzati collegati, driver dichiarato assente, nessuna temperatura CPU: si dice la causa vera
        {
            let mut st = hub.lock();
            st.sidecar_connected = true;
            st.sidecar_ts = now_ms();
            st.sidecar_pawnio = Some(false);
        }
        assert!(hub.cpu_temp().note.unwrap().contains("PawnIO"));
        assert!(hub.cpu_power().note.unwrap().contains("PawnIO"));
        assert_eq!(hub.status().pawnio, Some(false));
        // driver presente ma nessun sensore CPU: non si accusa il driver
        hub.lock().sidecar_pawnio = Some(true);
        assert!(!hub.cpu_temp().note.unwrap().contains("PawnIO"));
        assert_eq!(hub.status().pawnio, Some(true));
        // il sidecar non dice nulla: nessuna affermazione
        hub.lock().sidecar_pawnio = None;
        assert!(!hub.cpu_temp().note.unwrap().contains("PawnIO"));
        assert_eq!(hub.status().pawnio, None);
        // sidecar non collegato (dato vecchio): lo stato non viene riferito
        {
            let mut st = hub.lock();
            st.sidecar_pawnio = Some(false);
            st.sidecar_connected = false;
        }
        assert_eq!(hub.status().pawnio, None);
    }

    #[test]
    fn hub_reports_unavailable_with_reason_when_no_source() {
        let hub = SensorHub::new();
        let t = hub.cpu_temp();
        assert!(t.value.is_none());
        assert!(t.note.unwrap().contains("sensori avanzati"));
    }
}
