//! Registratore di sessioni di gioco: FPS/frametime (via PresentMon, se disponibile) più
//! carico, memoria e temperature dal monitoraggio di sistema, un campione al secondo.
//!
//! Onestà sui dati: se PresentMon manca o non ha i permessi, la sessione viene comunque
//! registrata SENZA FPS e la causa è scritta in `fps_note`. Nessun valore viene stimato.

use crate::db::{now_ms, Db};
use crate::model::{GpuInfo, LiveSample};
use crate::monitor::{percentile, Monitor};
use crate::oplog::OpLog;
use anyhow::{anyhow, bail, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ───────────────────────────── PresentMon: lettura CSV ─────────────────────────────

#[derive(Default)]
pub struct FrameParser {
    col: Option<usize>,
}

impl FrameParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Restituisce il tempo di frame in millisecondi se la riga è un frame valido.
    /// Accetta le intestazioni di PresentMon 1.x (`msBetweenPresents`) e 2.x (`FrameTime`/`MsBetweenPresents`).
    pub fn feed(&mut self, line: &str) -> Option<f64> {
        let l = line.trim().trim_start_matches('\u{feff}');
        if l.is_empty() {
            return None;
        }
        let cells: Vec<&str> = l.split(',').map(|c| c.trim().trim_matches('"')).collect();
        if self.col.is_none() || cells.first().map(|c| c.eq_ignore_ascii_case("application")).unwrap_or(false) {
            if cells.first().map(|c| c.eq_ignore_ascii_case("application")).unwrap_or(false) {
                self.col = ["msbetweenpresents", "frametime"].iter().find_map(|want| cells.iter().position(|c| c.eq_ignore_ascii_case(want)));
                return None;
            }
            return None;
        }
        let v: f64 = cells.get(self.col?)?.parse().ok()?; // «NA» e celle vuote non sono numeri
        (v.is_finite() && v > 0.0 && v < 60_000.0).then_some(v)
    }

    pub fn has_header(&self) -> bool {
        self.col.is_some()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SeriesPoint {
    pub t: u32,
    pub fps: Option<f64>,
    pub ft_avg: Option<f64>,
    pub ft_max: Option<f64>,
    pub cpu: f64,
    pub cpu_core_max: f64,
    pub gpu_util: Option<f64>,
    pub ram_pct: f64,
    pub cpu_temp: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub cpu_freq: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FpsDrop"))]
pub struct Drop {
    pub start_s: u32,
    pub duration_s: u32,
    pub min_fps: f64,
    pub baseline_fps: f64,
    pub cpu: f64,
    pub gpu_util: Option<f64>,
    pub cpu_temp: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub ram_pct: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SessionSummary {
    pub duration_s: u32,
    pub fps_available: bool,
    pub fps_note: String,
    pub frames: u64,
    pub avg_fps: Option<f64>,
    /// FPS del secondo peggiore.
    pub min_fps: Option<f64>,
    /// 1% low = 1000 / (99° percentile dei tempi di frame)
    pub low1_fps: Option<f64>,
    /// 0,1% low = 1000 / (99,9° percentile dei tempi di frame). Solo con almeno 1000 frame: con meno, il valore
    /// dipenderebbe da uno o due frame e non direbbe nulla.
    #[serde(default)]
    pub low01_fps: Option<f64>,
    pub frametime_avg_ms: Option<f64>,
    pub frametime_p99_ms: Option<f64>,
    pub frametime_max_ms: Option<f64>,
    /// Frame più lenti di max(3 × mediana, 50 ms): scatti visibili.
    pub stutters: u32,
    /// Quota di frame che sono scatti, in percentuale dei frame totali.
    #[serde(default)]
    pub stutter_share_pct: Option<f64>,
    pub cpu_avg: f64,
    pub cpu_max: f64,
    pub cpu_core_max_avg: f64,
    pub gpu_util_avg: Option<f64>,
    pub gpu_util_max: Option<f64>,
    pub ram_pct_avg: f64,
    pub ram_pct_max: f64,
    pub swap_peak_mb: f64,
    pub cpu_temp_max: Option<f64>,
    pub gpu_temp_max: Option<f64>,
    pub cpu_freq_avg: Option<f64>,
    pub gpu_throttle: Vec<String>,
    pub gpu_slowdown_c: Option<f64>,
    pub gpu_max_operating_c: Option<f64>,
    pub drops: Vec<Drop>,
    pub anomalies: Vec<String>,
}

fn avg(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}
fn max_of(v: &[f64]) -> Option<f64> {
    v.iter().cloned().fold(None, |a, x| Some(a.map_or(x, |y: f64| y.max(x))))
}

/// Cali di FPS: almeno 3 secondi consecutivi sotto il 60% della mediana.
pub fn find_drops(series: &[SeriesPoint]) -> Vec<Drop> {
    let mut f: Vec<f64> = series.iter().filter_map(|p| p.fps).collect();
    if f.len() < 10 {
        return vec![];
    }
    f.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = f[f.len() / 2];
    let limit = median * 0.6;
    let mut out = Vec::new();
    let mut i = 0;
    while i < series.len() {
        if series[i].fps.map(|x| x < limit).unwrap_or(false) {
            let start = i;
            while i < series.len() && series[i].fps.map(|x| x < limit).unwrap_or(false) {
                i += 1;
            }
            if i - start >= 3 {
                let w = &series[start..i];
                let gu: Vec<f64> = w.iter().filter_map(|p| p.gpu_util).collect();
                let ct: Vec<f64> = w.iter().filter_map(|p| p.cpu_temp).collect();
                let gt: Vec<f64> = w.iter().filter_map(|p| p.gpu_temp).collect();
                out.push(Drop {
                    start_s: series[start].t,
                    duration_s: (i - start) as u32,
                    min_fps: w.iter().filter_map(|p| p.fps).fold(f64::MAX, f64::min),
                    baseline_fps: median,
                    cpu: w.iter().map(|p| p.cpu).sum::<f64>() / w.len() as f64,
                    gpu_util: avg(&gu),
                    cpu_temp: avg(&ct),
                    gpu_temp: avg(&gt),
                    ram_pct: w.iter().map(|p| p.ram_pct).sum::<f64>() / w.len() as f64,
                });
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Sotto questo numero di frame lo 0,1% low non si calcola: sarebbe il valore di un solo frame.
pub const MIN_FRAMES_FOR_LOW01: usize = 1000;

/// Costruisce il riepilogo. `frame_buckets[s]` = tempi di frame (ms) del secondo `s`.
pub fn summarize(series: &[SeriesPoint], frames_ms: &[f64], fps_available: bool, fps_note: &str) -> SessionSummary {
    let mut s = SessionSummary { duration_s: series.len() as u32, fps_available, fps_note: fps_note.into(), ..Default::default() };
    let cpu: Vec<f64> = series.iter().map(|p| p.cpu).collect();
    let core: Vec<f64> = series.iter().map(|p| p.cpu_core_max).collect();
    let gpu: Vec<f64> = series.iter().filter_map(|p| p.gpu_util).collect();
    let ram: Vec<f64> = series.iter().map(|p| p.ram_pct).collect();
    let ct: Vec<f64> = series.iter().filter_map(|p| p.cpu_temp).collect();
    let gt: Vec<f64> = series.iter().filter_map(|p| p.gpu_temp).collect();
    let fr: Vec<f64> = series.iter().filter_map(|p| p.cpu_freq).collect();
    s.cpu_avg = avg(&cpu).unwrap_or(0.0);
    s.cpu_max = max_of(&cpu).unwrap_or(0.0);
    s.cpu_core_max_avg = avg(&core).unwrap_or(0.0);
    s.gpu_util_avg = avg(&gpu);
    s.gpu_util_max = max_of(&gpu);
    s.ram_pct_avg = avg(&ram).unwrap_or(0.0);
    s.ram_pct_max = max_of(&ram).unwrap_or(0.0);
    s.cpu_temp_max = max_of(&ct);
    s.gpu_temp_max = max_of(&gt);
    s.cpu_freq_avg = avg(&fr);
    if fps_available && !frames_ms.is_empty() {
        let mut ft: Vec<f64> = frames_ms.to_vec();
        ft.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mean = ft.iter().sum::<f64>() / ft.len() as f64;
        let median = ft[ft.len() / 2];
        s.frames = ft.len() as u64;
        s.frametime_avg_ms = Some(mean);
        s.avg_fps = Some(1000.0 / mean);
        s.frametime_p99_ms = percentile(&ft, 0.99);
        s.low1_fps = s.frametime_p99_ms.map(|p| 1000.0 / p);
        s.frametime_max_ms = ft.last().copied();
        let limit = (median * 3.0).max(50.0);
        s.stutters = ft.iter().filter(|x| **x > limit).count() as u32;
        s.stutter_share_pct = Some(s.stutters as f64 * 100.0 / ft.len() as f64);
        if ft.len() >= MIN_FRAMES_FOR_LOW01 {
            s.low01_fps = percentile(&ft, 0.999).filter(|p| *p > 0.0).map(|p| 1000.0 / p);
        }
        let fp: Vec<f64> = series.iter().filter_map(|p| p.fps).collect();
        s.min_fps = fp.iter().cloned().fold(None, |a, x| Some(a.map_or(x, |y: f64| y.min(x))));
        s.drops = find_drops(series);
    }
    if !fps_available {
        s.anomalies.push(format!("FPS non disponibili: {fps_note}"));
    }
    if s.stutters > 0 {
        s.anomalies.push(format!("{} scatti visibili (frame molto più lenti del normale)", s.stutters));
    }
    for d in &s.drops {
        s.anomalies.push(format!("Calo di FPS al secondo {}: da ~{:.0} a {:.0} per {} s", d.start_s, d.baseline_fps, d.min_fps, d.duration_s));
    }
    s
}

// ───────────────────────────── PresentMon: ricerca e avvio ─────────────────────────────

pub fn valid_process_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 80 && n.to_lowercase().ends_with(".exe") && !n.starts_with('-') && n.chars().all(|c| c.is_alphanumeric() || " ._()-".contains(c))
}

pub struct PresentMonInfo {
    pub path: PathBuf,
    pub verified: Option<bool>,
}

/// Cerca PresentMon nelle cartelle indicate (installazione, risorse, dati). Se accanto c'è un
/// file `presentmon.sha256` ne verifica l'integrità; un hash errato lo fa scartare.
pub fn find_presentmon(dirs: &[PathBuf]) -> Option<PresentMonInfo> {
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.starts_with("presentmon") && name.ends_with(".exe") && e.path().is_file() {
                let sha_file = d.join("presentmon.sha256");
                let verified = match std::fs::read_to_string(&sha_file) {
                    Ok(t) => {
                        let want = t.split_whitespace().next().unwrap_or("").to_lowercase();
                        let got = std::fs::read(e.path()).map(|b| hex(&Sha256::digest(&b))).unwrap_or_default();
                        if want == got {
                            Some(true)
                        } else {
                            continue; // hash diverso: non si usa
                        }
                    }
                    Err(_) => None,
                };
                return Some(PresentMonInfo { path: e.path(), verified });
            }
        }
    }
    None
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

struct FrameSource {
    child: Child,
    err_lines: Arc<Mutex<Vec<String>>>,
}

#[derive(Default)]
struct Shared {
    /// Frame (ms) raggruppati per secondo di sessione, ricavati dalla somma dei tempi di frame.
    buckets: Vec<Vec<f64>>,
    cum_ms: f64,
    header_seen: bool,
    exited: bool,
}

/// Traduce in italiano i messaggi che PresentMon scrive (in inglese) su stderr. Il testo originale resta tra parentesi
/// quando non lo riconosciamo, così non si perde nulla e non si inventa una spiegazione.
pub fn it_presentmon(line: &str) -> String {
    let l = line.trim();
    let low = l.to_lowercase();
    let text = if low.contains("requires elevated privilege") {
        "PresentMon non vede i giochi avviati come amministratore o da un altro utente, perché Cobalto non è in esecuzione come amministratore. Riavvia Cobalto come amministratore.".to_string()
    } else if low.contains("administrative privileges") || low.contains("performance log users") {
        "PresentMon richiede i diritti di amministratore oppure l'appartenenza al gruppo «Performance Log Users». Riavvia Cobalto come amministratore.".to_string()
    } else if low.contains("failed to start") && low.contains("session") {
        "PresentMon non è riuscito ad avviare la sessione di tracciamento di Windows.".to_string()
    } else if low.contains("session") && (low.contains("already") || low.contains("in use")) {
        "Esiste già una sessione di tracciamento con lo stesso nome: chiudi l'altro programma che misura gli FPS e riprova.".to_string()
    } else if low.contains("no process") || low.contains("process not found") {
        "PresentMon non ha trovato il processo del gioco.".to_string()
    } else {
        format!("PresentMon ha risposto in inglese: «{l}»")
    };
    text
}

/// Sceglie la riga più utile tra quelle scritte su stderr: un «error» vale più di un «warning».
pub fn pick_presentmon_note(lines: &[String]) -> Option<String> {
    let best = lines.iter().find(|l| l.trim_start().to_lowercase().starts_with("error")).or_else(|| lines.first())?;
    Some(it_presentmon(best))
}

fn spawn_source(exe: &Path, process: &str, shared: Arc<Mutex<Shared>>) -> Result<FrameSource> {
    let mut cmd = Command::new(exe);
    cmd.args(["--process_name", process, "--output_stdout", "--no_console_stats", "--stop_existing_session", "--terminate_on_proc_exit", "--session_name", "CobaltoSession", "--exclude_dropped"]);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    crate::ps::hide_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| anyhow!("PresentMon non avviabile: {e}"))?;
    let out = child.stdout.take().ok_or_else(|| anyhow!("stdout non disponibile"))?;
    let err = child.stderr.take();
    let err_lines = Arc::new(Mutex::new(Vec::<String>::new()));
    if let Some(e) = err {
        let el = err_lines.clone();
        std::thread::spawn(move || {
            for l in BufReader::new(e).lines().map_while(|l| l.ok()) {
                if let Ok(mut v) = el.lock() {
                    if v.len() < 6 {
                        v.push(l);
                    }
                }
            }
        });
    }
    let sh = shared.clone();
    std::thread::spawn(move || {
        let mut parser = FrameParser::new();
        for l in BufReader::new(out).lines().map_while(|l| l.ok()) {
            let was = parser.has_header();
            let v = parser.feed(&l);
            if let Ok(mut s) = sh.lock() {
                if !was && parser.has_header() {
                    s.header_seen = true;
                }
                if let Some(ms) = v {
                    let sec = (s.cum_ms / 1000.0) as usize;
                    while s.buckets.len() <= sec {
                        s.buckets.push(Vec::new());
                    }
                    s.buckets[sec].push(ms);
                    s.cum_ms += ms;
                }
            }
        }
        if let Ok(mut s) = sh.lock() {
            s.exited = true;
        }
    });
    Ok(FrameSource { child, err_lines })
}

// ───────────────────────────── Registratore ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RecorderStatus {
    pub active: bool,
    pub id: String,
    pub game: String,
    pub process: String,
    pub elapsed_s: u32,
    pub game_seen: bool,
    pub fps_available: bool,
    pub fps_note: String,
    pub last_fps: Option<f64>,
    pub frames: u64,
}

struct Active {
    id: String,
    game: String,
    process: String,
    label: String,
    started_ms: i64,
    started: Instant,
    source: Option<FrameSource>,
    fps_note: String,
    shared: Arc<Mutex<Shared>>,
    metrics: Arc<Mutex<Vec<LiveSample>>>,
    stop: Arc<AtomicBool>,
    game_seen: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

pub struct Recorder {
    monitor: Arc<Monitor>,
    db: Arc<Db>,
    log: Arc<OpLog>,
    device_id: String,
    tool_dirs: Vec<PathBuf>,
    active: Mutex<Option<Active>>,
}

impl Recorder {
    pub fn new(monitor: Arc<Monitor>, db: Arc<Db>, log: Arc<OpLog>, device_id: String, tool_dirs: Vec<PathBuf>) -> Recorder {
        Recorder { monitor, db, log, device_id, tool_dirs, active: Mutex::new(None) }
    }

    pub fn presentmon_status(&self) -> (bool, String) {
        match find_presentmon(&self.tool_dirs) {
            None => (false, "PresentMon non è incluso in questa installazione: la sessione registrerà carico e temperature ma non gli FPS.".into()),
            Some(p) => (
                true,
                match p.verified {
                    Some(true) => "PresentMon trovato, integrità verificata (SHA-256).".into(),
                    _ => "PresentMon trovato (integrità non verificabile: manca il file presentmon.sha256).".into(),
                },
            ),
        }
    }

    pub fn start(&self, game: &str, process: &str, label: &str) -> Result<String> {
        if !valid_process_name(process) {
            bail!("Nome del processo non valido: serve un nome di file .exe senza percorso.");
        }
        let mut guard = self.active.lock().map_err(|_| anyhow!("stato interno non disponibile"))?;
        if guard.is_some() {
            bail!("C'è già una sessione in registrazione.");
        }
        let id = uuid::Uuid::new_v4().to_string();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (source, note) = match find_presentmon(&self.tool_dirs) {
            None => (None, "PresentMon non incluso in questa installazione.".to_string()),
            Some(p) => match spawn_source(&p.path, process, shared.clone()) {
                Ok(s) => (Some(s), String::new()),
                Err(e) => (None, e.to_string()),
            },
        };
        let metrics = Arc::new(Mutex::new(Vec::<LiveSample>::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(AtomicBool::new(false));
        let (m, mon, st, sn, proc_name) = (metrics.clone(), self.monitor.clone(), stop.clone(), seen.clone(), process.to_string());
        let handle = std::thread::spawn(move || {
            while !st.load(Ordering::Relaxed) {
                if let Some(s) = mon.latest() {
                    if let Ok(mut v) = m.lock() {
                        if v.len() < 6 * 3600 {
                            v.push(s);
                        }
                    }
                }
                if mon.is_running(&proc_name) {
                    sn.store(true, Ordering::Relaxed);
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        self.log.info("sessione", &format!("Registrazione avviata: {game} ({process}), FPS {}", if source.is_some() { "attivi" } else { "non disponibili" }));
        *guard = Some(Active {
            id: id.clone(),
            game: game.into(),
            process: process.into(),
            label: label.into(),
            started_ms: now_ms(),
            started: Instant::now(),
            source,
            fps_note: note,
            shared,
            metrics,
            stop,
            game_seen: seen,
            handle: Some(handle),
        });
        Ok(id)
    }

    pub fn status(&self) -> RecorderStatus {
        let g = self.active.lock().ok();
        let Some(a) = g.as_ref().and_then(|g| g.as_ref()) else { return RecorderStatus::default() };
        let (frames, last, header, exited) = a
            .shared
            .lock()
            .map(|s| {
                (
                    s.buckets.iter().map(|b| b.len() as u64).sum::<u64>(),
                    s.buckets.iter().rev().find(|b| !b.is_empty()).map(|b| 1000.0 / (b.iter().sum::<f64>() / b.len() as f64)),
                    s.header_seen,
                    s.exited,
                )
            })
            .unwrap_or((0, None, false, false));
        let mut note = a.fps_note.clone();
        if a.source.is_some() && exited && !header {
            note = a
                .source
                .as_ref()
                .and_then(|s| s.err_lines.lock().ok().and_then(|v| pick_presentmon_note(&v)))
                .unwrap_or_else(|| "PresentMon si è chiuso senza dati (spesso servono diritti di amministratore o l'appartenenza al gruppo «Performance Log Users»).".into());
        }
        RecorderStatus {
            active: true,
            id: a.id.clone(),
            game: a.game.clone(),
            process: a.process.clone(),
            elapsed_s: a.started.elapsed().as_secs() as u32,
            game_seen: a.game_seen.load(Ordering::Relaxed),
            fps_available: a.source.is_some() && header,
            fps_note: note,
            last_fps: last,
            frames,
        }
    }

    /// Chiusura dell'app con una registrazione in corso: ferma PresentMon senza salvare nulla, così non resta un
    /// processo attivo (che terrebbe occupato il suo file) né una sessione di tracciamento aperta.
    pub fn abort(&self) {
        let taken = match self.active.lock() {
            Ok(mut g) => g.take(),
            Err(e) => e.into_inner().take(),
        };
        if let Some(mut a) = taken {
            a.stop.store(true, Ordering::Relaxed);
            if let Some(mut s) = a.source.take() {
                let _ = s.child.kill();
                let _ = s.child.wait();
            }
        }
    }

    pub fn stop(&self, gpus: &[GpuInfo]) -> Result<Value2> {
        let a = self.active.lock().map_err(|_| anyhow!("stato interno non disponibile"))?.take().ok_or_else(|| anyhow!("Nessuna sessione in registrazione."))?;
        a.stop.store(true, Ordering::Relaxed);
        let mut a = a;
        if let Some(h) = a.handle.take() {
            let _ = h.join();
        }
        let (mut note, mut header) = (a.fps_note.clone(), false);
        if let Some(mut s) = a.source {
            let _ = s.child.kill();
            let _ = s.child.wait();
            header = a.shared.lock().map(|s| s.header_seen).unwrap_or(false);
            if !header {
                note = s.err_lines.lock().ok().and_then(|v| pick_presentmon_note(&v)).unwrap_or_else(|| "PresentMon non ha prodotto dati (processo mai visto o permessi insufficienti).".into());
            }
        }
        let samples = a.metrics.lock().map(|m| m.clone()).unwrap_or_default();
        let (buckets, all_frames): (Vec<Vec<f64>>, Vec<f64>) = a.shared.lock().map(|s| (s.buckets.clone(), s.buckets.iter().flatten().cloned().collect())).unwrap_or_default();
        let series = build_series(&samples, &buckets);
        let mut summary = summarize(
            &series,
            &all_frames,
            header && !all_frames.is_empty(),
            if header && all_frames.is_empty() { "PresentMon attivo ma nessun frame ricevuto (il gioco non ha prodotto immagini durante la sessione)." } else { &note },
        );
        for s in &samples {
            for g in &s.gpus {
                for r in &g.throttle_reasons {
                    if !summary.gpu_throttle.contains(r) {
                        summary.gpu_throttle.push(r.clone());
                    }
                }
                summary.gpu_slowdown_c = summary.gpu_slowdown_c.or(g.temp_slowdown_c);
                summary.gpu_max_operating_c = summary.gpu_max_operating_c.or(g.temp_max_operating_c);
            }
        }
        summary.swap_peak_mb = samples.iter().map(|s| s.swap_used_mb).fold(0.0, f64::max);
        let _ = gpus;
        let ended = now_ms();
        let sj = serde_json::to_string(&summary)?;
        let ser = serde_json::to_string(&series)?;
        self.db.with(|c| {
            c.execute(
                "INSERT INTO sessions(id,device_id,game,process,label,started_ms,ended_ms,fps_available,summary,series) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![a.id, self.device_id, a.game, a.process, a.label, a.started_ms, ended, summary.fps_available as i64, sj, ser],
            )?;
            Ok(())
        })?;
        self.log.info("sessione", &format!("Registrazione terminata: {} ({} s, FPS {})", a.game, summary.duration_s, if summary.fps_available { "sì" } else { "no" }));
        Ok(Value2 { id: a.id, game: a.game, process: a.process, label: a.label, started_ms: a.started_ms, ended_ms: ended, summary, series })
    }

    pub fn list(&self, limit: usize) -> Result<Vec<serde_json::Value>> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT id,game,process,label,started_ms,ended_ms,fps_available,summary FROM sessions WHERE device_id=?1 ORDER BY started_ms DESC LIMIT ?2")?;
            let rows = st.query_map(params![self.device_id, limit.clamp(1, 200) as i64], |r| {
                let s: String = r.get(7)?;
                Ok(serde_json::json!({ "id": r.get::<_, String>(0)?, "game": r.get::<_, String>(1)?, "process": r.get::<_, String>(2)?, "label": r.get::<_, String>(3)?, "started_ms": r.get::<_, i64>(4)?, "ended_ms": r.get::<_, Option<i64>>(5)?, "fps_available": r.get::<_, i64>(6)? != 0, "summary": serde_json::from_str::<serde_json::Value>(&s).unwrap_or_default() }))
            })?;
            Ok(rows.filter_map(|r| r.ok()).collect())
        })
    }

    pub fn get(&self, id: &str) -> Result<Option<Value2>> {
        self.db.with(|c| {
            let r = c.query_row("SELECT id,game,process,label,started_ms,ended_ms,summary,series FROM sessions WHERE id=?1 AND device_id=?2", params![id, self.device_id], |r| {
                let (s, ser): (String, String) = (r.get(6)?, r.get(7)?);
                Ok(Value2 {
                    id: r.get(0)?,
                    game: r.get(1)?,
                    process: r.get(2)?,
                    label: r.get(3)?,
                    started_ms: r.get(4)?,
                    ended_ms: r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                    summary: serde_json::from_str(&s).unwrap_or_default(),
                    series: serde_json::from_str(&ser).unwrap_or_default(),
                })
            });
            match r {
                Ok(v) => Ok(Some(v)),
                Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
                Err(e) => Err(e.into()),
            }
        })
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        self.db.with(|c| Ok(c.execute("DELETE FROM sessions WHERE id=?1 AND device_id=?2", params![id, self.device_id]).map(|_| ())?))
    }
}

/// Sessione completa (riepilogo + serie al secondo).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "GameSession"))]
pub struct Value2 {
    pub id: String,
    pub game: String,
    pub process: String,
    pub label: String,
    pub started_ms: i64,
    pub ended_ms: i64,
    pub summary: SessionSummary,
    pub series: Vec<SeriesPoint>,
}

pub fn build_series(samples: &[LiveSample], buckets: &[Vec<f64>]) -> Vec<SeriesPoint> {
    let n = samples.len().max(buckets.len());
    (0..n)
        .map(|i| {
            let s = samples.get(i);
            let b = buckets.get(i).filter(|b| !b.is_empty());
            let ft_avg = b.map(|b| b.iter().sum::<f64>() / b.len() as f64);
            SeriesPoint {
                t: i as u32,
                fps: b.map(|b| b.len() as f64 * 1000.0 / b.iter().sum::<f64>().max(1.0)),
                ft_avg,
                ft_max: b.and_then(|b| b.iter().cloned().fold(None, |a, x| Some(a.map_or(x, |y: f64| y.max(x))))),
                cpu: s.map(|s| s.cpu_pct).unwrap_or(0.0),
                cpu_core_max: s.map(|s| s.cpu_max_core_pct).unwrap_or(0.0),
                gpu_util: s.and_then(|s| s.busiest_gpu_util()),
                ram_pct: s.map(|s| s.mem_used_pct()).unwrap_or(0.0),
                cpu_temp: s.and_then(|s| s.cpu_temp_c.value),
                gpu_temp: s.and_then(|s| s.hottest_gpu_temp()),
                cpu_freq: s.and_then(|s| s.cpu_freq_mhz.value),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn presentmon_messages_are_shown_in_italian() {
        let w = "warning: PresentMon requires elevated privilege in order to query processes that are elevated or running on other users' sessions.";
        let it = it_presentmon(w);
        assert!(it.contains("amministratore") && !it.contains("requires"), "{it}");
        assert!(it_presentmon("error: PresentMon requires either administrative privileges or to be run by a user in the \"Performance Log Users\" user group.").contains("Performance Log Users"));
        // Un testo sconosciuto non viene spacciato per una spiegazione: resta citato, dichiarato in inglese.
        let u = it_presentmon("error: something unexpected");
        assert!(u.contains("in inglese") && u.contains("something unexpected"), "{u}");
        // Un errore vale più di un avviso.
        let n = pick_presentmon_note(&[w.to_string(), "error: failed to start trace session".to_string()]).unwrap();
        assert!(n.contains("sessione di tracciamento"), "{n}");
        assert!(pick_presentmon_note(&[]).is_none());
    }

    use super::*;

    #[test]
    fn parser_reads_v2_and_v1_headers_and_skips_na() {
        let mut p = FrameParser::new();
        assert_eq!(p.feed("Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,AllowsTearing,PresentMode,CPUStartTime,FrameTime,CPUBusy"), None);
        assert_eq!(p.feed("League of Legends.exe,1234,0x1,DXGI,0,512,1,Hardware: Independent Flip,0.1,16.6,5.0"), Some(16.6));
        assert_eq!(p.feed("League of Legends.exe,1234,0x1,DXGI,0,512,1,Hardware,0.2,NA,5.0"), None);
        assert_eq!(p.feed("garbage"), None);
        let mut q = FrameParser::new();
        q.feed("Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,PresentFlags,Dropped,TimeInSeconds,msInPresentAPI,msBetweenPresents,AllowsTearing");
        assert_eq!(q.feed("game.exe,1,0x1,DXGI,0,0,0,1.0,0.2,8.33,1"), Some(8.33));
        // senza intestazione non si interpreta nulla
        assert_eq!(FrameParser::new().feed("a,b,c"), None);
    }

    fn pt(t: u32, fps: Option<f64>, gpu: Option<f64>, gt: Option<f64>) -> SeriesPoint {
        SeriesPoint { t, fps, cpu: 40.0, cpu_core_max: 70.0, gpu_util: gpu, gpu_temp: gt, ram_pct: 55.0, ..Default::default() }
    }

    #[test]
    fn drops_need_three_consecutive_seconds_and_report_metrics_at_that_time() {
        let mut s: Vec<SeriesPoint> = (0..30).map(|t| pt(t, Some(144.0), Some(60.0), Some(65.0))).collect();
        for p in &mut s[10..14] {
            *p = pt(p.t, Some(40.0), Some(99.0), Some(88.0));
        }
        s[20] = pt(20, Some(30.0), None, None); // un solo secondo: non è un calo
        let d = find_drops(&s);
        assert_eq!(d.len(), 1);
        assert_eq!((d[0].start_s, d[0].duration_s), (10, 4));
        assert_eq!(d[0].gpu_temp, Some(88.0));
        assert!((d[0].baseline_fps - 144.0).abs() < 1e-9);
    }

    #[test]
    fn summary_math_is_exact_and_flags_missing_fps_honestly() {
        let series: Vec<SeriesPoint> = (0..5).map(|t| pt(t, Some(100.0), Some(50.0), Some(60.0))).collect();
        // 99 frame da 10 ms e 1 da 100 ms
        let mut frames = vec![10.0; 99];
        frames.push(100.0);
        let s = summarize(&series, &frames, true, "");
        assert_eq!(s.frames, 100);
        assert!((s.frametime_avg_ms.unwrap() - 10.9).abs() < 1e-9);
        assert!((s.avg_fps.unwrap() - 1000.0 / 10.9).abs() < 1e-9);
        assert_eq!(s.frametime_max_ms, Some(100.0));
        assert_eq!(s.stutters, 1);
        assert!(s.low1_fps.unwrap() <= 100.0);
        let none = summarize(&series, &[], false, "PresentMon non incluso");
        assert!(none.avg_fps.is_none() && none.min_fps.is_none(), "nessun FPS inventato");
        assert!(none.anomalies[0].contains("FPS non disponibili"));
        assert_eq!(none.gpu_util_avg, Some(50.0), "carico e temperature restano registrati");
    }

    #[test]
    fn low_01_needs_enough_frames_and_stutter_share_is_a_real_percentage() {
        let series: Vec<SeriesPoint> = (0..5).map(|t| pt(t, Some(100.0), Some(50.0), Some(60.0))).collect();
        // 2000 frame da 10 ms e 4 da 200 ms: gli scatti sono lo 0,2% dei frame, e l'1% low li ignora ma lo 0,1% low no.
        let mut frames = vec![10.0; 2000];
        frames.extend([200.0; 4]);
        let s = summarize(&series, &frames, true, "");
        assert_eq!(s.stutters, 4);
        assert!((s.stutter_share_pct.unwrap() - 4.0 * 100.0 / 2004.0).abs() < 1e-9);
        assert!((s.low1_fps.unwrap() - 100.0).abs() < 1e-9, "l'1% low non vede 4 frame su 2004");
        assert!((s.low01_fps.unwrap() - 5.0).abs() < 1e-9, "lo 0,1% low vede gli scatti peggiori: 1000/200");
        // Con meno di 1000 frame lo 0,1% low non si inventa, ma la quota di scatti sì.
        let few = summarize(&series, &vec![10.0; 500], true, "");
        assert!(few.low01_fps.is_none());
        assert_eq!(few.stutter_share_pct, Some(0.0));
        // Senza FPS non c'è nessuna delle due.
        let none = summarize(&series, &[], false, "x");
        assert!(none.low01_fps.is_none() && none.stutter_share_pct.is_none());
    }

    #[test]
    fn summaries_saved_by_older_versions_still_load() {
        let mut v = serde_json::to_value(summarize(&[pt(0, Some(60.0), None, None)], &[16.0; 10], true, "")).unwrap();
        v.as_object_mut().unwrap().remove("low01_fps");
        v.as_object_mut().unwrap().remove("stutter_share_pct");
        let s: SessionSummary = serde_json::from_value(v).unwrap();
        assert!(s.low01_fps.is_none() && s.stutter_share_pct.is_none(), "un campo che non c'era resta vuoto, non diventa zero");
    }

    #[test]
    fn process_names_are_validated_against_argument_injection() {
        assert!(valid_process_name("League of Legends.exe"));
        assert!(!valid_process_name("--output_file=C:\\x.exe"));
        assert!(!valid_process_name("..\\evil.exe"));
        assert!(!valid_process_name("game"));
        assert!(!valid_process_name("a;b.exe"));
    }

    #[test]
    fn presentmon_with_wrong_hash_is_refused_and_correct_hash_verified() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("PresentMon-2.3.1-x64.exe"), b"contenuto").unwrap();
        let p = find_presentmon(&[d.path().to_path_buf()]).unwrap();
        assert_eq!(p.verified, None, "senza file hash non si può dichiarare verificato");
        std::fs::write(d.path().join("presentmon.sha256"), "00".repeat(32)).unwrap();
        assert!(find_presentmon(&[d.path().to_path_buf()]).is_none());
        std::fs::write(d.path().join("presentmon.sha256"), format!("{}  PresentMon.exe", hex(&Sha256::digest(b"contenuto")))).unwrap();
        assert_eq!(find_presentmon(&[d.path().to_path_buf()]).unwrap().verified, Some(true));
    }

    #[cfg(unix)]
    #[test]
    fn frame_source_reads_a_child_process_output_into_per_second_buckets() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("PresentMon.exe");
        let mut script = String::from("#!/bin/sh\necho 'Application,ProcessID,FrameTime'\n");
        for _ in 0..150 {
            script.push_str("echo 'g.exe,1,10.0'\n");
        }
        script.push_str("echo 'g.exe,1,NA'\n");
        std::fs::write(&exe, script).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let mut src = spawn_source(&exe, "g.exe", shared.clone()).unwrap();
        for _ in 0..50 {
            if shared.lock().unwrap().exited {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = src.child.wait();
        let s = shared.lock().unwrap();
        assert!(s.header_seen && s.exited);
        assert_eq!(s.buckets.len(), 2);
        assert_eq!(s.buckets[0].len(), 100, "100 frame da 10 ms riempiono un secondo");
        assert_eq!(s.buckets.iter().map(|b| b.len()).sum::<usize>(), 150, "la riga NA è scartata");
    }
}
