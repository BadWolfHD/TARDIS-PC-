//! Monitoraggio in tempo reale: un thread campiona ogni secondo, conserva uno storico
//! (1 s per l'ultima ora + media a 10 s per 24 ore) e notifica chi si è registrato.

use crate::model::*;
use crate::processes;
use crate::sensors::SensorHub;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

const FINE_CAP: usize = 3600;
const COARSE_CAP: usize = 8640;
const COARSE_EVERY: usize = 10;

type Listener = Arc<dyn Fn(&LiveSample) + Send + Sync>;

#[derive(Default)]
struct Inner {
    fine: VecDeque<LiveSample>,
    coarse: VecDeque<LiveSample>,
    acc: Vec<LiveSample>,
    procs: Vec<ProcInfo>,
    proc_names: HashSet<String>,
    proc_ts: i64,
}

pub struct Monitor {
    hub: Arc<SensorHub>,
    inner: Mutex<Inner>,
    stop: AtomicBool,
    started_ms: i64,
    listeners: Mutex<Vec<Listener>>,
    known_gpus: Mutex<Vec<GpuInfo>>,
    base_mhz: Mutex<Option<u64>>,
}

/// Punto leggero per i grafici.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HistPoint {
    pub ts_ms: i64,
    pub cpu_pct: f64,
    pub cpu_temp: Option<f64>,
    pub cpu_freq: Option<f64>,
    pub cpu_power: Option<f64>,
    pub mem_pct: f64,
    pub mem_used_mb: f64,
    pub swap_used_mb: f64,
    pub gpu_util: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub gpu_mem_pct: Option<f64>,
    pub gpu_power: Option<f64>,
    pub gpu_clock: Option<f64>,
    pub net_rx: f64,
    pub net_tx: f64,
    pub disk_r: f64,
    pub disk_w: f64,
}

/// Statistiche aggregate su una finestra di tempo.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LiveStats {
    pub samples: usize,
    pub window_secs: u64,
    pub cpu_avg: f64,
    pub cpu_p90: f64,
    pub cpu_peak: f64,
    pub cpu_max_core_peak: f64,
    pub mem_pct_avg: f64,
    pub mem_pct_peak: f64,
    pub mem_avail_min_mb: f64,
    pub swap_peak_mb: f64,
    pub cpu_temp_peak: Option<f64>,
    pub cpu_temp_p90: Option<f64>,
    pub cpu_temp_confidence: Option<Confidence>,
    pub gpu_temp_peak: Option<f64>,
    pub gpu_temp_p90: Option<f64>,
    pub gpu_util_avg: Option<f64>,
    pub gpu_util_p90: Option<f64>,
    pub gpu_throttle_seen: Vec<String>,
}

pub fn percentile(sorted: &[f64], p: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    Some(sorted[idx.min(sorted.len() - 1)])
}

fn sorted(mut v: Vec<f64>) -> Vec<f64> {
    v.retain(|x| x.is_finite());
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v
}

fn avg_opt(it: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    let v: Vec<f64> = it.flatten().collect();
    if v.is_empty() {
        None
    } else {
        Some(v.iter().sum::<f64>() / v.len() as f64)
    }
}

fn avg_sensor(samples: &[LiveSample], f: impl Fn(&LiveSample) -> &Sensor) -> Sensor {
    let last = f(samples.last().expect("non vuoto")).clone();
    match avg_opt(samples.iter().map(|s| f(s).value)) {
        Some(v) => Sensor { value: Some(v), ..last },
        None => last,
    }
}

pub fn average(samples: &[LiveSample]) -> LiveSample {
    let n = samples.len() as f64;
    let last = samples.last().cloned().unwrap_or_default();
    let mut out = last.clone();
    out.cpu_pct = samples.iter().map(|s| s.cpu_pct).sum::<f64>() / n;
    out.cpu_max_core_pct = samples.iter().map(|s| s.cpu_max_core_pct).fold(0.0, f64::max);
    out.cpu_freq_mhz = avg_sensor(samples, |s| &s.cpu_freq_mhz);
    out.cpu_temp_c = avg_sensor(samples, |s| &s.cpu_temp_c);
    out.cpu_power_w = avg_sensor(samples, |s| &s.cpu_power_w);
    out.mem_used_mb = samples.iter().map(|s| s.mem_used_mb).sum::<f64>() / n;
    out.mem_avail_mb = samples.iter().map(|s| s.mem_avail_mb).sum::<f64>() / n;
    out.swap_used_mb = samples.iter().map(|s| s.swap_used_mb).sum::<f64>() / n;
    out.net_rx_bps = samples.iter().map(|s| s.net_rx_bps).sum::<f64>() / n;
    out.net_tx_bps = samples.iter().map(|s| s.net_tx_bps).sum::<f64>() / n;
    out.disk_read_bps = samples.iter().map(|s| s.disk_read_bps).sum::<f64>() / n;
    out.disk_write_bps = samples.iter().map(|s| s.disk_write_bps).sum::<f64>() / n;
    for (i, g) in out.gpus.iter_mut().enumerate() {
        let col = |f: &dyn Fn(&GpuLive) -> Option<f64>| avg_opt(samples.iter().map(|s| s.gpus.get(i).and_then(f)));
        g.util_pct = col(&|g| g.util_pct);
        g.temp_c = col(&|g| g.temp_c);
        g.mem_used_mb = col(&|g| g.mem_used_mb);
        g.power_w = col(&|g| g.power_w);
        g.core_mhz = col(&|g| g.core_mhz);
    }
    out
}

pub fn to_point(s: &LiveSample) -> HistPoint {
    let g = s.gpus.iter().max_by(|a, b| a.util_pct.unwrap_or(-1.0).partial_cmp(&b.util_pct.unwrap_or(-1.0)).unwrap_or(std::cmp::Ordering::Equal));
    HistPoint {
        ts_ms: s.ts_ms,
        cpu_pct: s.cpu_pct,
        cpu_temp: s.cpu_temp_c.value,
        cpu_freq: s.cpu_freq_mhz.value,
        cpu_power: s.cpu_power_w.value,
        mem_pct: s.mem_used_pct(),
        mem_used_mb: s.mem_used_mb,
        swap_used_mb: s.swap_used_mb,
        gpu_util: g.and_then(|g| g.util_pct),
        gpu_temp: s.hottest_gpu_temp(),
        gpu_mem_pct: g.and_then(|g| match (g.mem_used_mb, g.mem_total_mb) {
            (Some(u), Some(t)) if t > 0.0 => Some(u * 100.0 / t),
            _ => None,
        }),
        gpu_power: g.and_then(|g| g.power_w),
        gpu_clock: g.and_then(|g| g.core_mhz),
        net_rx: s.net_rx_bps,
        net_tx: s.net_tx_bps,
        disk_r: s.disk_read_bps,
        disk_w: s.disk_write_bps,
    }
}

fn decimate(points: Vec<HistPoint>, max_points: usize) -> Vec<HistPoint> {
    if max_points == 0 || points.len() <= max_points {
        return points;
    }
    let chunk = points.len().div_ceil(max_points);
    points
        .chunks(chunk)
        .map(|c| {
            let n = c.len() as f64;
            let o = |f: &dyn Fn(&HistPoint) -> Option<f64>| avg_opt(c.iter().map(f));
            HistPoint {
                ts_ms: c[c.len() / 2].ts_ms,
                cpu_pct: c.iter().map(|p| p.cpu_pct).sum::<f64>() / n,
                cpu_temp: o(&|p| p.cpu_temp),
                cpu_freq: o(&|p| p.cpu_freq),
                cpu_power: o(&|p| p.cpu_power),
                mem_pct: c.iter().map(|p| p.mem_pct).sum::<f64>() / n,
                mem_used_mb: c.iter().map(|p| p.mem_used_mb).sum::<f64>() / n,
                swap_used_mb: c.iter().map(|p| p.swap_used_mb).sum::<f64>() / n,
                gpu_util: o(&|p| p.gpu_util),
                gpu_temp: o(&|p| p.gpu_temp),
                gpu_mem_pct: o(&|p| p.gpu_mem_pct),
                gpu_power: o(&|p| p.gpu_power),
                gpu_clock: o(&|p| p.gpu_clock),
                net_rx: c.iter().map(|p| p.net_rx).sum::<f64>() / n,
                net_tx: c.iter().map(|p| p.net_tx).sum::<f64>() / n,
                disk_r: c.iter().map(|p| p.disk_r).sum::<f64>() / n,
                disk_w: c.iter().map(|p| p.disk_w).sum::<f64>() / n,
            }
        })
        .collect()
}

pub fn compute_stats(samples: &[LiveSample], window_secs: u64) -> LiveStats {
    let mut st = LiveStats { samples: samples.len(), window_secs, ..Default::default() };
    if samples.is_empty() {
        return st;
    }
    let cpu = sorted(samples.iter().map(|s| s.cpu_pct).collect());
    st.cpu_avg = cpu.iter().sum::<f64>() / cpu.len() as f64;
    st.cpu_p90 = percentile(&cpu, 0.9).unwrap_or(0.0);
    st.cpu_peak = *cpu.last().unwrap_or(&0.0);
    st.cpu_max_core_peak = samples.iter().map(|s| s.cpu_max_core_pct).fold(0.0, f64::max);
    let mem = sorted(samples.iter().map(|s| s.mem_used_pct()).collect());
    st.mem_pct_avg = mem.iter().sum::<f64>() / mem.len() as f64;
    st.mem_pct_peak = *mem.last().unwrap_or(&0.0);
    st.mem_avail_min_mb = samples.iter().map(|s| s.mem_avail_mb).fold(f64::MAX, f64::min);
    st.swap_peak_mb = samples.iter().map(|s| s.swap_used_mb).fold(0.0, f64::max);
    let ct = sorted(samples.iter().filter_map(|s| s.cpu_temp_c.value).collect());
    st.cpu_temp_peak = ct.last().copied();
    st.cpu_temp_p90 = percentile(&ct, 0.9);
    st.cpu_temp_confidence = samples.iter().rev().find_map(|s| s.cpu_temp_c.confidence);
    let gt = sorted(samples.iter().filter_map(|s| s.hottest_gpu_temp()).collect());
    st.gpu_temp_peak = gt.last().copied();
    st.gpu_temp_p90 = percentile(&gt, 0.9);
    let gu = sorted(samples.iter().filter_map(|s| s.busiest_gpu_util()).collect());
    if !gu.is_empty() {
        st.gpu_util_avg = Some(gu.iter().sum::<f64>() / gu.len() as f64);
        st.gpu_util_p90 = percentile(&gu, 0.9);
    }
    let mut seen: HashSet<String> = HashSet::new();
    for s in samples {
        for g in &s.gpus {
            for r in &g.throttle_reasons {
                seen.insert(r.clone());
            }
        }
    }
    let mut seen: Vec<String> = seen.into_iter().collect();
    seen.sort();
    st.gpu_throttle_seen = seen;
    st
}

impl Monitor {
    pub fn new(hub: Arc<SensorHub>) -> Arc<Monitor> {
        Arc::new(Monitor {
            hub,
            inner: Mutex::new(Inner::default()),
            stop: AtomicBool::new(false),
            started_ms: crate::db::now_ms(),
            listeners: Mutex::new(Vec::new()),
            known_gpus: Mutex::new(Vec::new()),
            base_mhz: Mutex::new(None),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_hardware_hints(&self, gpus: Vec<GpuInfo>, base_mhz: Option<u64>) {
        *self.known_gpus.lock().unwrap_or_else(|e| e.into_inner()) = gpus;
        *self.base_mhz.lock().unwrap_or_else(|e| e.into_inner()) = base_mhz;
    }

    pub fn subscribe(&self, f: impl Fn(&LiveSample) + Send + Sync + 'static) {
        self.listeners.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::new(f));
    }

    pub fn started_ms(&self) -> i64 {
        self.started_ms
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new().name("cobalto-monitor".into()).spawn(move || me.run()).ok();
    }

    fn run(self: Arc<Self>) {
        let mut sys = System::new();
        sys.refresh_cpu_all();
        sys.refresh_memory();
        let mut nets = Networks::new_with_refreshed_list();
        let mut disks = Disks::new_with_refreshed_list();
        let ncpu = sys.cpus().len().max(1) as f32;
        let mut tick: u64 = 0;
        let mut last = Instant::now();
        while !self.stop.load(Ordering::SeqCst) {
            // Attesa in piccole porzioni per reagire subito alla chiusura.
            let wake = Instant::now() + Duration::from_millis(1000);
            while Instant::now() < wake && !self.stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(50));
            }
            let dt = last.elapsed().as_secs_f64().max(0.25);
            last = Instant::now();
            tick += 1;

            sys.refresh_cpu_usage();
            sys.refresh_memory();
            nets.refresh(true);
            disks.refresh(true);
            let (mut rx, mut tx) = (0u64, 0u64);
            for n in nets.values() {
                rx += n.received();
                tx += n.transmitted();
            }
            let (mut dr, mut dw) = (0u64, 0u64);
            for d in disks.list() {
                let u = d.usage();
                dr += u.read_bytes;
                dw += u.written_bytes;
            }
            if tick % 2 == 1 {
                sys.refresh_processes(ProcessesToUpdate::All, true);
                self.update_processes(&sys, ncpu);
            }

            let per_core: Vec<f32> = sys.cpus().iter().map(|c| c.cpu_usage()).collect();
            let base = *self.base_mhz.lock().unwrap_or_else(|e| e.into_inner());
            let known = self.known_gpus.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let mut freq = self.hub.cpu_freq(base);
            if freq.value.is_none() {
                // Ripiego portabile: frequenza riportata da sysinfo (su Windows spesso quasi statica).
                if let Some(f) = sys.cpus().first().map(|c| c.frequency()).filter(|f| *f > 0) {
                    freq = Sensor::reading(f as f64, "sysinfo", Confidence::Low).with_note("Valore riportato dal sistema: può non seguire il turbo in tempo reale.");
                }
            }
            let s = LiveSample {
                ts_ms: crate::db::now_ms(),
                cpu_pct: sys.global_cpu_usage() as f64,
                cpu_max_core_pct: per_core.iter().cloned().fold(0.0f32, f32::max) as f64,
                cpu_per_core: per_core,
                cpu_freq_mhz: freq,
                cpu_temp_c: self.cpu_temp_with_fallback(),
                cpu_power_w: self.hub.cpu_power(),
                mem_used_mb: sys.used_memory() as f64 / 1_048_576.0,
                mem_total_mb: sys.total_memory() as f64 / 1_048_576.0,
                mem_avail_mb: sys.available_memory() as f64 / 1_048_576.0,
                swap_used_mb: sys.used_swap() as f64 / 1_048_576.0,
                swap_total_mb: sys.total_swap() as f64 / 1_048_576.0,
                gpus: self.hub.gpus(&known),
                net_rx_bps: rx as f64 / dt,
                net_tx_bps: tx as f64 / dt,
                disk_read_bps: dr as f64 / dt,
                disk_write_bps: dw as f64 / dt,
            };
            self.push(s.clone());
            let ls: Vec<Listener> = self.listeners.lock().unwrap_or_else(|e| e.into_inner()).clone();
            for l in ls {
                l(&s);
            }
        }
    }

    fn cpu_temp_with_fallback(&self) -> Sensor {
        let s = self.hub.cpu_temp();
        if s.value.is_some() {
            return s;
        }
        // Su Linux di sviluppo sysinfo può leggere i sensori del kernel (hwmon).
        if !cfg!(windows) {
            let comps = sysinfo::Components::new_with_refreshed_list();
            let best = comps
                .iter()
                .filter(|c| {
                    let l = c.label().to_lowercase();
                    l.contains("cpu") || l.contains("core") || l.contains("package") || l.contains("tctl")
                })
                .filter_map(|c| c.temperature())
                .map(|t| t as f64)
                .filter(|t| *t > 0.0 && *t < 125.0)
                .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |y| y.max(x))));
            if let Some(t) = best {
                return Sensor::reading(t, "hwmon (Linux)", Confidence::Medium);
            }
        }
        s
    }

    fn push(&self, s: LiveSample) {
        let mut g = self.lock();
        g.fine.push_back(s.clone());
        while g.fine.len() > FINE_CAP {
            g.fine.pop_front();
        }
        g.acc.push(s);
        if g.acc.len() >= COARSE_EVERY {
            let avg = average(&g.acc);
            g.acc.clear();
            g.coarse.push_back(avg);
            while g.coarse.len() > COARSE_CAP {
                g.coarse.pop_front();
            }
        }
    }

    fn update_processes(&self, sys: &System, ncpu: f32) {
        struct Agg {
            name: String,
            pids: Vec<u32>,
            cpu: f32,
            mem: u64,
            exe: Option<String>,
        }
        let mut map: HashMap<String, Agg> = HashMap::new();
        for (pid, p) in sys.processes() {
            let name = p.name().to_string_lossy().to_string();
            if name.is_empty() {
                continue;
            }
            let key = name.to_lowercase();
            let e = map.entry(key).or_insert_with(|| Agg { name: name.clone(), pids: vec![], cpu: 0.0, mem: 0, exe: None });
            e.pids.push(pid.as_u32());
            e.cpu += p.cpu_usage() / ncpu;
            e.mem += p.memory();
            if e.exe.is_none() {
                e.exe = p.exe().map(|x| x.to_string_lossy().to_string());
            }
        }
        let names: HashSet<String> = map.keys().cloned().collect();
        let mut v: Vec<ProcInfo> = map
            .into_values()
            .map(|a| {
                let class = processes::classify(&a.name, a.exe.as_deref());
                ProcInfo {
                    name: a.name,
                    count: a.pids.len() as u32,
                    pids: a.pids,
                    cpu_pct: a.cpu,
                    mem_mb: a.mem as f64 / 1_048_576.0,
                    exe: a.exe,
                    class: class.id.to_string(),
                    note: class.note.to_string(),
                    closable: class.closable,
                }
            })
            .collect();
        v.sort_by(|a, b| b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(std::cmp::Ordering::Equal));
        let mut g = self.lock();
        g.procs = v;
        g.proc_names = names;
        g.proc_ts = crate::db::now_ms();
    }

    // ── lettura ──

    pub fn latest(&self) -> Option<LiveSample> {
        self.lock().fine.back().cloned()
    }

    /// Campioni dall'istante `since_ms` (alla risoluzione di 1 s).
    pub fn recent(&self, since_ms: i64) -> Vec<LiveSample> {
        self.lock().fine.iter().filter(|s| s.ts_ms >= since_ms).cloned().collect()
    }

    /// `window_secs == 0` → intera sessione.
    pub fn history(&self, window_secs: u64, max_points: usize) -> Vec<HistPoint> {
        let g = self.lock();
        let now = crate::db::now_ms();
        let session_secs = (now - self.started_ms) / 1000;
        let use_coarse = window_secs > 3600 || (window_secs == 0 && session_secs > 3600);
        let mut pts: Vec<HistPoint> = if use_coarse {
            let cutoff = if window_secs == 0 { 0 } else { now - window_secs as i64 * 1000 };
            let last_coarse = g.coarse.back().map(|s| s.ts_ms).unwrap_or(0);
            g.coarse.iter().filter(|s| s.ts_ms >= cutoff).map(to_point).chain(g.fine.iter().filter(|s| s.ts_ms > last_coarse && s.ts_ms >= cutoff).map(to_point)).collect()
        } else {
            let cutoff = if window_secs == 0 { 0 } else { now - window_secs as i64 * 1000 };
            g.fine.iter().filter(|s| s.ts_ms >= cutoff).map(to_point).collect()
        };
        pts.sort_by_key(|p| p.ts_ms);
        decimate(pts, max_points)
    }

    /// Tutti i punti della finestra (senza ridurli: i picchi non si perdono), eventualmente solo da `since_ms` in poi.
    pub fn history_range(&self, window_secs: u64, since_ms: Option<i64>) -> Vec<HistPoint> {
        let mut pts = self.history(window_secs, 0);
        if let Some(t) = since_ms {
            pts.retain(|p| p.ts_ms >= t);
        }
        pts
    }

    pub fn stats(&self, window_secs: u64) -> LiveStats {
        let now = crate::db::now_ms();
        let cutoff = now - window_secs as i64 * 1000;
        let samples: Vec<LiveSample> = self.lock().fine.iter().filter(|s| s.ts_ms >= cutoff).cloned().collect();
        compute_stats(&samples, window_secs)
    }

    pub fn top_processes(&self) -> Vec<ProcInfo> {
        self.lock().procs.clone()
    }

    pub fn running_names(&self) -> HashSet<String> {
        self.lock().proc_names.clone()
    }

    pub fn is_running(&self, exe_name: &str) -> bool {
        self.lock().proc_names.contains(&exe_name.to_lowercase())
    }
}

/// (totale, liberi) in byte del disco di sistema, letti adesso. `None` se non si riesce a leggerlo.
pub fn system_disk() -> Option<(u64, u64)> {
    let root = crate::winsys::windir().and_then(|w| w.ancestors().last().map(|r| r.to_path_buf())).unwrap_or_else(|| "/".into());
    sysinfo::Disks::new_with_refreshed_list().iter().find(|d| d.mount_point() == root).map(|d| (d.total_space(), d.available_space()))
}

/// Minimo, massimo e media di una misura su una finestra, con l'ora in cui sono capitati.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Extreme {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub min: f64,
    pub max: f64,
    pub avg: f64,
    pub min_ts: i64,
    pub max_ts: i64,
    /// Quante misure vere ci sono (i secondi senza sensore non contano).
    pub n: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Extremes {
    pub samples: usize,
    pub first_ms: Option<i64>,
    pub last_ms: Option<i64>,
    pub items: Vec<Extreme>,
    /// Misure che in questa finestra non sono arrivate (sensore assente): non sono zeri.
    pub missing: Vec<String>,
}

type Pick = fn(&HistPoint) -> Option<f64>;

const COLUMNS: &[(&str, &str, &str, Pick)] = &[
    ("cpu", "CPU", "%", |p| Some(p.cpu_pct)),
    ("cpu_temp", "Temperatura CPU", "°C", |p| p.cpu_temp),
    ("cpu_freq", "Frequenza CPU", "MHz", |p| p.cpu_freq),
    ("cpu_power", "Consumo CPU", "W", |p| p.cpu_power),
    ("ram", "RAM", "%", |p| Some(p.mem_pct)),
    ("gpu", "Scheda video", "%", |p| p.gpu_util),
    ("gpu_temp", "Temperatura scheda video", "°C", |p| p.gpu_temp),
    ("gpu_mem", "Memoria della scheda video", "%", |p| p.gpu_mem_pct),
    ("gpu_power", "Consumo scheda video", "W", |p| p.gpu_power),
    ("gpu_clock", "Frequenza scheda video", "MHz", |p| p.gpu_clock),
];

/// Calcola minimo, massimo e media sui punti dati, saltando i valori assenti o non finiti.
pub fn extremes_of(points: &[HistPoint]) -> Extremes {
    let mut out = Extremes { samples: points.len(), first_ms: points.first().map(|p| p.ts_ms), last_ms: points.last().map(|p| p.ts_ms), ..Default::default() };
    for (id, label, unit, pick) in COLUMNS {
        let vals: Vec<(i64, f64)> = points.iter().filter_map(|p| pick(p).filter(|v| v.is_finite()).map(|v| (p.ts_ms, v))).collect();
        if vals.is_empty() {
            out.missing.push((*label).to_string());
            continue;
        }
        let (mut lo, mut hi) = (vals[0], vals[0]);
        for v in &vals {
            if v.1 < lo.1 {
                lo = *v;
            }
            if v.1 > hi.1 {
                hi = *v;
            }
        }
        let avg = vals.iter().map(|v| v.1).sum::<f64>() / vals.len() as f64;
        out.items.push(Extreme { id: (*id).into(), label: (*label).into(), unit: (*unit).into(), min: lo.1, max: hi.1, avg, min_ts: lo.0, max_ts: hi.0, n: vals.len() });
    }
    out
}

fn csv_num(v: Option<f64>, digits: usize) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.digits$}").replace('.', ","),
        _ => String::new(),
    }
}

/// CSV «all'italiana» (separatore `;`, virgola decimale) così com'è lo apre Excel in italiano. Una misura assente è una cella vuota, mai 0.
pub fn to_csv(points: &[HistPoint], tz_offset_min: i64) -> String {
    let mut s = String::from("\u{feff}Ora;CPU %;Temperatura CPU °C;Frequenza CPU MHz;Consumo CPU W;RAM %;RAM usata MB;Swap usato MB;Scheda video %;Temperatura scheda video °C;Memoria scheda video %;Consumo scheda video W;Frequenza scheda video MHz;Rete in ricezione B/s;Rete in invio B/s;Disco lettura B/s;Disco scrittura B/s\r\n");
    for p in points {
        let t = crate::report::fmt_ts_secs(p.ts_ms, tz_offset_min);
        let row = [
            t,
            csv_num(Some(p.cpu_pct), 1),
            csv_num(p.cpu_temp, 1),
            csv_num(p.cpu_freq, 0),
            csv_num(p.cpu_power, 1),
            csv_num(Some(p.mem_pct), 1),
            csv_num(Some(p.mem_used_mb), 0),
            csv_num(Some(p.swap_used_mb), 0),
            csv_num(p.gpu_util, 1),
            csv_num(p.gpu_temp, 1),
            csv_num(p.gpu_mem_pct, 1),
            csv_num(p.gpu_power, 1),
            csv_num(p.gpu_clock, 0),
            csv_num(Some(p.net_rx), 0),
            csv_num(Some(p.net_tx), 0),
            csv_num(Some(p.disk_r), 0),
            csv_num(Some(p.disk_w), 0),
        ];
        s.push_str(&row.join(";"));
        s.push_str("\r\n");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ts: i64, cpu: f64, temp: Option<f64>) -> LiveSample {
        LiveSample {
            ts_ms: ts,
            cpu_pct: cpu,
            cpu_max_core_pct: cpu,
            cpu_temp_c: match temp {
                Some(t) => Sensor::reading(t, "test", Confidence::High),
                None => Sensor::unavailable("n/d"),
            },
            mem_used_mb: 8000.0,
            mem_total_mb: 16000.0,
            mem_avail_mb: 8000.0,
            ..Default::default()
        }
    }

    #[test]
    fn stats_ignore_missing_temperature() {
        let s: Vec<LiveSample> = (0..10).map(|i| sample(i, 10.0 * i as f64, None)).collect();
        let st = compute_stats(&s, 10);
        assert_eq!(st.samples, 10);
        assert!(st.cpu_temp_peak.is_none(), "senza sensore non si inventa una temperatura");
        assert_eq!(st.cpu_peak, 90.0);
        assert_eq!(st.mem_pct_avg, 50.0);
    }

    #[test]
    fn stats_percentiles() {
        let s: Vec<LiveSample> = (0..100).map(|i| sample(i, 0.0, Some(50.0 + i as f64 * 0.1))).collect();
        let st = compute_stats(&s, 100);
        assert!((st.cpu_temp_peak.unwrap() - 59.9).abs() < 1e-9);
        assert!(st.cpu_temp_p90.unwrap() < st.cpu_temp_peak.unwrap());
    }

    #[test]
    fn decimation_keeps_bounds() {
        let pts: Vec<HistPoint> = (0..1000).map(|i| HistPoint { ts_ms: i, cpu_pct: 50.0, ..Default::default() }).collect();
        let d = decimate(pts, 100);
        assert!(d.len() <= 100);
        assert!(d.iter().all(|p| (p.cpu_pct - 50.0).abs() < 1e-9));
    }

    #[test]
    fn average_of_samples_with_and_without_temp() {
        let a = vec![sample(0, 10.0, Some(60.0)), sample(1, 30.0, None)];
        let m = average(&a);
        assert_eq!(m.cpu_pct, 20.0);
        assert_eq!(m.cpu_temp_c.value, Some(60.0));
    }

    fn hp(ts: i64, cpu: f64, temp: Option<f64>, gpu: Option<f64>) -> HistPoint {
        HistPoint {
            ts_ms: ts,
            cpu_pct: cpu,
            cpu_temp: temp,
            cpu_freq: None,
            cpu_power: None,
            mem_pct: 40.0,
            mem_used_mb: 6400.0,
            swap_used_mb: 0.0,
            gpu_util: gpu,
            gpu_temp: None,
            gpu_mem_pct: None,
            gpu_power: None,
            gpu_clock: None,
            net_rx: 10.0,
            net_tx: 5.0,
            disk_r: 0.0,
            disk_w: 0.0,
        }
    }

    #[test]
    fn extremes_report_min_max_avg_with_time_and_skip_absent_sensors() {
        let pts = vec![hp(1000, 10.0, Some(40.0), None), hp(2000, 90.0, None, None), hp(3000, 20.0, Some(60.0), None)];
        let e = extremes_of(&pts);
        assert_eq!(e.samples, 3);
        let cpu = e.items.iter().find(|x| x.id == "cpu").unwrap();
        assert_eq!((cpu.min, cpu.max, cpu.min_ts, cpu.max_ts), (10.0, 90.0, 1000, 2000));
        assert!((cpu.avg - 40.0).abs() < 1e-9);
        let t = e.items.iter().find(|x| x.id == "cpu_temp").unwrap();
        assert_eq!(t.n, 2, "il secondo senza sensore non conta come una misura");
        assert!((t.avg - 50.0).abs() < 1e-9, "la media non è tirata giù da uno zero inventato");
        assert!(e.items.iter().all(|x| x.id != "gpu"), "senza scheda video non c'è una riga a zero");
        assert!(e.missing.contains(&"Scheda video".to_string()));
        assert!(extremes_of(&[]).items.is_empty());
    }

    #[test]
    fn csv_leaves_absent_values_empty_uses_italian_separators_and_one_row_per_point() {
        let pts = vec![hp(1_700_000_000_000, 12.34, Some(45.5), None), hp(1_700_000_001_000, 50.0, None, Some(80.0))];
        let c = to_csv(&pts, 60);
        let lines: Vec<&str> = c.trim_end().split("\r\n").collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with('\u{feff}'), "BOM, perché Excel legga bene gli accenti");
        let first: Vec<&str> = lines[1].split(';').collect();
        assert_eq!(first.len(), lines[0].split(';').count(), "stesso numero di colonne dell'intestazione");
        assert_eq!(first[1], "12,3");
        assert_eq!(first[2], "45,5");
        assert_eq!(first[8], "", "scheda video assente: cella vuota, non 0");
        let second: Vec<&str> = lines[2].split(';').collect();
        assert_eq!(second[2], "", "temperatura CPU assente");
        assert_eq!(second[8], "80,0");
    }
}
