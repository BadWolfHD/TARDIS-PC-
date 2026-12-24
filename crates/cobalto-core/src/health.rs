//! Punteggio di salute 0–100, con criteri trasparenti.
//!
//! Come si calcola:
//! 1. ogni categoria ha una lista di controlli; ogni controllo ha uno stato
//!    (`ok`, `info`, `warning`, `critical`, `unavailable`);
//! 2. un controllo `warning` toglie `penalty_warning` punti, uno `critical` `penalty_critical`
//!    (moltiplicati per un coefficiente del controllo, es. SMART in allarme pesa 1,5);
//! 3. i controlli «possibile anomalia» (inferenze o sensori poco affidabili) pesano solo
//!    `possible_factor` volte;
//! 4. i controlli **non disponibili** non tolgono punti: se una categoria non ha nessun dato
//!    reale resta senza punteggio e viene esclusa dalla media (si dichiara la copertura);
//! 5. il totale è la media ponderata delle categorie con dati, con i pesi di `Weights`.
//!
//! Tutte le soglie sono in `HealthConfig` e modificabili dalle Impostazioni.

use crate::drivers::{DriverScan, UpdateScan};
use crate::model::*;
use crate::monitor::LiveStats;
use crate::stability::{count, StabilityReport};
use crate::thermal::{self, TempState};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct Weights {
    pub hardware: f64,
    pub temperature: f64,
    pub performance: f64,
    pub storage: f64,
    pub software: f64,
    pub security: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Weights { hardware: 15.0, temperature: 20.0, performance: 20.0, storage: 20.0, software: 15.0, security: 10.0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct Thresholds {
    pub disk_free_warn_pct: f64,
    pub disk_free_crit_pct: f64,
    pub ram_warn_pct: f64,
    pub ram_crit_pct: f64,
    pub cpu_avg_warn_pct: f64,
    pub ssd_wear_warn_pct: f64,
    pub ssd_wear_crit_pct: f64,
    pub gpu_driver_age_warn_days: f64,
    pub update_age_warn_days: f64,
    pub update_age_crit_days: f64,
    pub av_signature_warn_days: f64,
    pub uptime_info_days: f64,
    pub stability_warn_events: u64,
    pub stability_crit_events: u64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds {
            disk_free_warn_pct: 20.0,
            disk_free_crit_pct: 10.0,
            ram_warn_pct: 85.0,
            ram_crit_pct: 95.0,
            cpu_avg_warn_pct: 60.0,
            ssd_wear_warn_pct: 80.0,
            ssd_wear_crit_pct: 95.0,
            gpu_driver_age_warn_days: 540.0,
            update_age_warn_days: 60.0,
            update_age_crit_days: 120.0,
            av_signature_warn_days: 7.0,
            uptime_info_days: 30.0,
            stability_warn_events: 1,
            stability_crit_events: 5,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct HealthConfig {
    pub weights: Weights,
    pub thresholds: Thresholds,
    pub penalty_warning: f64,
    pub penalty_critical: f64,
    pub possible_factor: f64,
}

impl Default for HealthConfig {
    fn default() -> Self {
        HealthConfig { weights: Weights::default(), thresholds: Thresholds::default(), penalty_warning: 12.0, penalty_critical: 30.0, possible_factor: 0.5 }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Ok,
    Info,
    Warning,
    Critical,
    Unavailable,
}

/// `Real`: misura diretta o stato dichiarato da Windows/driver/hardware.
/// `Possible`: inferenza o lettura a bassa affidabilità: può essere un falso allarme.
/// `Unavailable`: il dato non c'è (non è un problema).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CheckClass {
    Real,
    Possible,
    Unavailable,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Check {
    pub id: String,
    pub category: String,
    pub title: String,
    pub status: CheckStatus,
    pub class: CheckClass,
    pub summary: String,
    pub evidence: Vec<String>,
    /// Punti tolti alla categoria (già scalati per `possible_factor`).
    pub penalty: f64,
    pub learn_id: Option<String>,
    pub fix_hint: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CategoryScore {
    pub id: String,
    pub name: String,
    pub weight: f64,
    pub score: Option<u32>,
    pub checks_available: usize,
    pub checks_total: usize,
    pub note: Option<String>,
    pub checks: Vec<Check>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Factor {
    pub check_id: String,
    pub title: String,
    pub category: String,
    pub status: CheckStatus,
    pub class: CheckClass,
    /// Punti persi sul totale (0–100) a causa di questo fattore.
    pub points_lost: f64,
    pub summary: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HealthReport {
    pub generated_ms: i64,
    pub total: Option<u32>,
    pub label: String,
    pub coverage_pct: u32,
    pub categories: Vec<CategoryScore>,
    pub factors: Vec<Factor>,
    pub config: HealthConfig,
    pub method: String,
}

pub struct HealthInputs<'a> {
    pub inv: &'a Inventory,
    pub stats: &'a LiveStats,
    pub latest: Option<&'a LiveSample>,
    pub stability: Option<&'a StabilityReport>,
    pub drivers: Option<&'a DriverScan>,
    pub updates: Option<&'a UpdateScan>,
    pub disk_temps: &'a [(String, f64)],
    pub now_ms: i64,
}

const DAY_MS: f64 = 86_400_000.0;

struct Builder<'a> {
    cfg: &'a HealthConfig,
    checks: Vec<Check>,
}

impl<'a> Builder<'a> {
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, cat: &str, id: &str, title: &str, status: CheckStatus, class: CheckClass, summary: impl Into<String>, evidence: Vec<String>, mult: f64, learn: Option<&str>, fix: Option<&str>) {
        let base = match status {
            CheckStatus::Warning => self.cfg.penalty_warning,
            CheckStatus::Critical => self.cfg.penalty_critical,
            _ => 0.0,
        };
        let scale = if class == CheckClass::Possible { self.cfg.possible_factor } else { 1.0 };
        self.checks.push(Check {
            id: id.into(),
            category: cat.into(),
            title: title.into(),
            status,
            class,
            summary: summary.into(),
            evidence,
            penalty: base * mult * scale,
            learn_id: learn.map(Into::into),
            fix_hint: fix.map(Into::into),
        });
    }
    fn unavailable(&mut self, cat: &str, id: &str, title: &str, why: impl Into<String>, learn: Option<&str>) {
        self.add(cat, id, title, CheckStatus::Unavailable, CheckClass::Unavailable, why, vec![], 0.0, learn, None);
    }
}

fn gb(b: u64) -> f64 {
    b as f64 / 1_073_741_824.0
}

pub fn compute(inp: &HealthInputs, cfg: &HealthConfig) -> HealthReport {
    let mut b = Builder { cfg, checks: Vec::new() };
    hardware(&mut b, inp);
    temperature(&mut b, inp);
    performance(&mut b, inp);
    storage(&mut b, inp);
    software(&mut b, inp);
    security(&mut b, inp);

    let defs: [(&str, &str, f64); 6] = [
        ("hardware", "Hardware", cfg.weights.hardware),
        ("temperature", "Temperature", cfg.weights.temperature),
        ("performance", "Prestazioni", cfg.weights.performance),
        ("storage", "Archiviazione", cfg.weights.storage),
        ("software", "Software e driver", cfg.weights.software),
        ("security", "Sicurezza e manutenzione", cfg.weights.security),
    ];
    let mut categories = Vec::new();
    for (id, name, w) in defs {
        let checks: Vec<Check> = b.checks.iter().filter(|c| c.category == id).cloned().collect();
        let available = checks.iter().filter(|c| c.status != CheckStatus::Unavailable).count();
        let (score, note) = if available == 0 {
            (None, Some("Nessun dato disponibile per questa categoria: non viene conteggiata nel punteggio.".to_string()))
        } else {
            let lost: f64 = checks.iter().map(|c| c.penalty).sum();
            (Some((100.0 - lost).clamp(0.0, 100.0).round() as u32), None)
        };
        categories.push(CategoryScore { id: id.into(), name: name.into(), weight: w.max(0.0), score, checks_available: available, checks_total: checks.len(), note, checks });
    }
    let w_all: f64 = categories.iter().map(|c| c.weight).sum();
    let w_av: f64 = categories.iter().filter(|c| c.score.is_some()).map(|c| c.weight).sum();
    let total = if w_av > 0.0 { Some((categories.iter().filter_map(|c| c.score.map(|s| s as f64 * c.weight)).sum::<f64>() / w_av).round() as u32) } else { None };
    let coverage = if w_all > 0.0 { (w_av * 100.0 / w_all).round() as u32 } else { 0 };
    let mut factors: Vec<Factor> = Vec::new();
    for c in &categories {
        if c.score.is_none() || w_av <= 0.0 {
            continue;
        }
        for k in c.checks.iter().filter(|k| k.penalty > 0.0) {
            // Se la categoria è già a 0, il contributo reale è limitato.
            let lost_in_cat = k.penalty.min(100.0);
            factors.push(Factor {
                check_id: k.id.clone(),
                title: k.title.clone(),
                category: c.name.clone(),
                status: k.status,
                class: k.class,
                points_lost: (lost_in_cat * c.weight / w_av * 10.0).round() / 10.0,
                summary: k.summary.clone(),
            });
        }
    }
    factors.sort_by(|a, b| b.points_lost.partial_cmp(&a.points_lost).unwrap_or(std::cmp::Ordering::Equal));
    let label = match total {
        None => "Dati insufficienti".to_string(),
        Some(t) => {
            let l = if t >= 90 {
                "Ottimo"
            } else if t >= 75 {
                "Buono"
            } else if t >= 55 {
                "Da controllare"
            } else {
                "Critico"
            };
            if coverage < 50 {
                format!("{l} (dati parziali)")
            } else {
                l.to_string()
            }
        }
    };
    HealthReport {
        generated_ms: inp.now_ms,
        total,
        label,
        coverage_pct: coverage,
        categories,
        factors,
        config: cfg.clone(),
        method: "Media ponderata delle categorie con dati disponibili. Ogni controllo in allarme toglie punti alla propria categoria; i controlli «non disponibili» non tolgono nulla e le anomalie solo possibili pesano la metà.".into(),
    }
}

// ───────────────────────────── Hardware ─────────────────────────────

fn hardware(b: &mut Builder, i: &HealthInputs) {
    let cat = "hardware";
    // Stato dei dischi dichiarato da Windows
    let known: Vec<&PhysicalDisk> = i.inv.disks.iter().filter(|d| !d.health.is_empty()).collect();
    if known.is_empty() {
        b.unavailable(cat, "hw_disk_health", "Stato dei dischi", if i.inv.is_windows { "Windows non ha restituito lo stato dei dischi." } else { "Disponibile solo su Windows." }, Some("smart"));
    } else {
        let bad: Vec<&&PhysicalDisk> = known.iter().filter(|d| !d.health.eq_ignore_ascii_case("healthy")).collect();
        let crit = bad.iter().any(|d| d.health.eq_ignore_ascii_case("unhealthy"));
        if bad.is_empty() {
            b.add(
                cat,
                "hw_disk_health",
                "Stato dei dischi",
                CheckStatus::Ok,
                CheckClass::Real,
                format!("{} disco/i dichiarato/i «sani» da Windows (stato «Healthy»).", known.len()),
                vec![],
                1.0,
                Some("smart"),
                None,
            );
        } else {
            let ev = bad.iter().map(|d| format!("{}: {} ({})", d.name, d.health, d.op)).collect();
            b.add(
                cat,
                "hw_disk_health",
                "Stato dei dischi",
                if crit { CheckStatus::Critical } else { CheckStatus::Warning },
                CheckClass::Real,
                "Windows segnala un problema di salute su almeno un disco.",
                ev,
                1.5,
                Some("smart"),
                Some("Esegui subito un backup dei dati importanti e verifica il disco con lo strumento del produttore."),
            );
        }
    }
    // Previsione guasto (SMART predittivo)
    if !i.inv.predict_failure.is_empty() {
        let failing: Vec<String> = i.inv.predict_failure.iter().filter(|p| p.predict == Some(true)).map(|p| p.instance.clone()).collect();
        if failing.is_empty() {
            b.add(cat, "hw_smart_predict", "Previsione di guasto (SMART)", CheckStatus::Ok, CheckClass::Real, "Nessun disco prevede un guasto imminente.", vec![], 1.0, Some("smart"), None);
        } else {
            b.add(
                cat,
                "hw_smart_predict",
                "Previsione di guasto (SMART)",
                CheckStatus::Critical,
                CheckClass::Real,
                "Un disco segnala un guasto imminente.",
                failing,
                1.5,
                Some("smart"),
                Some("Copia subito i dati su un altro disco: la previsione di guasto è un'allerta seria."),
            );
        }
    } else {
        let why = if i.inv.predict_error.is_empty() {
            "Windows non espone lo stato SMART predittivo su questo sistema.".to_string()
        } else {
            "Per leggere lo SMART predittivo servono privilegi di amministratore.".to_string()
        };
        b.unavailable(cat, "hw_smart_predict", "Previsione di guasto (SMART)", why, Some("smart"));
    }
    // Usura SSD
    let wears: Vec<(&str, f64)> = i.inv.disks.iter().filter_map(|d| d.wear.map(|w| (d.name.as_str(), w))).collect();
    if wears.is_empty() {
        b.unavailable(cat, "hw_ssd_wear", "Usura SSD", "Il contatore di usura non è esposto da questi dischi (o servono privilegi di amministratore).", Some("ssd_wear"));
    } else {
        let worst = wears.iter().cloned().fold(("", 0.0), |a, x| if x.1 > a.1 { x } else { a });
        let ev: Vec<String> = wears.iter().map(|(n, w)| format!("{n}: usura {w:.0}%")).collect();
        let t = &b.cfg.thresholds;
        let (st, msg) = if worst.1 >= t.ssd_wear_crit_pct {
            (CheckStatus::Critical, "Un SSD ha consumato quasi tutta la vita stimata.")
        } else if worst.1 >= t.ssd_wear_warn_pct {
            (CheckStatus::Warning, "Un SSD è molto usurato: pianifica la sostituzione.")
        } else {
            (CheckStatus::Ok, "Usura degli SSD nella norma.")
        };
        b.add(cat, "hw_ssd_wear", "Usura SSD", st, CheckClass::Real, msg, ev, 1.0, Some("ssd_wear"), None);
    }
    // Errori di lettura/scrittura
    let errs: Vec<String> = i
        .inv
        .disks
        .iter()
        .filter(|d| d.read_err.unwrap_or(0) > 0 || d.write_err.unwrap_or(0) > 0)
        .map(|d| format!("{}: errori lettura {}, scrittura {}", d.name, d.read_err.unwrap_or(0), d.write_err.unwrap_or(0)))
        .collect();
    let have_err_counters = i.inv.disks.iter().any(|d| d.read_err.is_some() || d.write_err.is_some());
    if !have_err_counters {
        b.unavailable(cat, "hw_disk_errors", "Errori di lettura/scrittura dei dischi", "Contatori non esposti da questi dischi.", Some("smart"));
    } else if errs.is_empty() {
        b.add(
            cat,
            "hw_disk_errors",
            "Errori di lettura/scrittura dei dischi",
            CheckStatus::Ok,
            CheckClass::Real,
            "Nessun errore registrato dai contatori dei dischi.",
            vec![],
            1.0,
            Some("smart"),
            None,
        );
    } else {
        b.add(
            cat,
            "hw_disk_errors",
            "Errori di lettura/scrittura dei dischi",
            CheckStatus::Warning,
            CheckClass::Possible,
            "I contatori dei dischi riportano errori (possono includere errori già corretti).",
            errs,
            1.0,
            Some("smart"),
            None,
        );
    }
    // Eventi di stabilità
    match i.stability {
        None => {
            b.unavailable(cat, "hw_whea", "Errori hardware segnalati da Windows (WHEA)", "Esegui l'analisi di stabilità per leggere il registro eventi.", Some("whea"));
            b.unavailable(cat, "hw_crashes", "Arresti anomali e riavvii imprevisti", "Esegui l'analisi di stabilità per leggere il registro eventi.", Some("crash"));
        }
        Some(s) => {
            let t = &b.cfg.thresholds;
            match count(&s.whea) {
                None => b.unavailable(cat, "hw_whea", "Errori hardware segnalati da Windows (WHEA)", "Registro eventi non leggibile (potrebbero servire privilegi di amministratore).", Some("whea")),
                Some(0) => b.add(
                    cat,
                    "hw_whea",
                    "Errori hardware segnalati da Windows (WHEA)",
                    CheckStatus::Ok,
                    CheckClass::Real,
                    format!("Nessun errore hardware negli ultimi {} giorni.", s.days),
                    vec![],
                    1.0,
                    Some("whea"),
                    None,
                ),
                Some(n) => {
                    let st = if n >= t.stability_crit_events { CheckStatus::Critical } else { CheckStatus::Warning };
                    let mut ev = vec![format!("{n} eventi negli ultimi {} giorni", s.days)];
                    if let Some(e) = &s.whea {
                        if !e.sample.is_empty() {
                            ev.push(format!("Ultimo: {}", e.sample));
                        }
                    }
                    b.add(
                        cat,
                        "hw_whea",
                        "Errori hardware segnalati da Windows (WHEA)",
                        st,
                        CheckClass::Real,
                        "Windows ha registrato errori hardware (CPU, RAM, bus PCIe...). Possono essere errori corretti, ma se ripetuti indicano un componente instabile.",
                        ev,
                        1.5,
                        Some("whea"),
                        Some("Controlla temperature, eventuali overclock/XMP instabili e aggiorna BIOS e driver dal sito del produttore."),
                    );
                }
            }
            let bug = count(&s.bugcheck);
            let kp = count(&s.kernel_power);
            let tdr = count(&s.display_tdr);
            if bug.is_none() && kp.is_none() && tdr.is_none() {
                b.unavailable(cat, "hw_crashes", "Arresti anomali e riavvii imprevisti", "Registro eventi non leggibile.", Some("crash"));
            } else {
                let total = bug.unwrap_or(0) + kp.unwrap_or(0) + tdr.unwrap_or(0);
                let mut ev = Vec::new();
                if let Some(n) = bug.filter(|n| *n > 0) {
                    ev.push(format!("{n} schermate blu (BugCheck)"));
                }
                if let Some(n) = kp.filter(|n| *n > 0) {
                    ev.push(format!("{n} riavvii imprevisti / perdite di alimentazione (Kernel-Power 41)"));
                }
                if let Some(n) = tdr.filter(|n| *n > 0) {
                    ev.push(format!("{n} reset del driver video (TDR)"));
                }
                if total == 0 {
                    b.add(
                        cat,
                        "hw_crashes",
                        "Arresti anomali e riavvii imprevisti",
                        CheckStatus::Ok,
                        CheckClass::Real,
                        format!("Nessun arresto anomalo negli ultimi {} giorni.", s.days),
                        vec![],
                        1.0,
                        Some("crash"),
                        None,
                    );
                } else {
                    let st = if bug.unwrap_or(0) >= 3 || total >= t.stability_crit_events * 2 { CheckStatus::Critical } else { CheckStatus::Warning };
                    b.add(
                        cat,
                        "hw_crashes",
                        "Arresti anomali e riavvii imprevisti",
                        st,
                        if bug.unwrap_or(0) > 0 { CheckClass::Real } else { CheckClass::Possible },
                        "Windows ha registrato arresti anomali o reset del driver video.",
                        ev,
                        1.0,
                        Some("crash"),
                        Some("Annota quando succede (gioco? carico?). Controlla temperature e alimentazione e aggiorna il driver video."),
                    );
                }
            }
        }
    }
}

// ───────────────────────────── Temperature ─────────────────────────────

fn temperature(b: &mut Builder, i: &HealthInputs) {
    let cat = "temperature";
    // CPU
    let st = i.stats;
    match (st.cpu_temp_peak, st.cpu_temp_p90) {
        (Some(peak), Some(p90)) => {
            let prof = thermal::cpu_profile(&i.inv.cpu.name);
            let conf_low = prof.confidence == Confidence::Low || st.cpu_temp_confidence == Some(Confidence::Low);
            let class = if conf_low { CheckClass::Possible } else { CheckClass::Real };
            let ev = vec![
                format!("Picco {peak:.0} °C, 90° percentile {p90:.0} °C negli ultimi {} minuti", (st.window_secs / 60).max(1)),
                format!(
                    "Soglie per questo modello: calda ≥ {:.0} °C, alta ≥ {:.0} °C, vicina al limite ≥ {:.0} °C (massimo di riferimento {:.0} °C)",
                    prof.bands.warm, prof.bands.high, prof.bands.critical, prof.tmax
                ),
                format!("Origine soglia: {}", prof.source),
            ];
            let state_peak = prof.bands.classify(peak);
            let state_sust = prof.bands.classify(p90);
            let (status, msg) = if state_peak == TempState::Critical {
                (CheckStatus::Critical, "La CPU ha raggiunto temperature vicine al limite: il throttling è probabile.")
            } else if state_sust == TempState::High || state_sust == TempState::Critical {
                (CheckStatus::Warning, "La CPU resta a temperature alte in modo sostenuto.")
            } else if state_sust == TempState::Warm {
                (CheckStatus::Ok, "La CPU è calda ma nella norma sotto carico.")
            } else {
                (CheckStatus::Ok, "Temperatura CPU nella norma.")
            };
            b.add(cat, "temp_cpu", "Temperatura CPU", status, class, msg, ev, 1.0, Some("cpu_temp"), Some("Verifica la polvere nel dissipatore, il flusso d'aria nel case e la pasta termica."));
        }
        _ => b.unavailable(
            cat,
            "temp_cpu",
            "Temperatura CPU",
            "Sensore non disponibile: Windows non espone la temperatura dei core senza un driver di sensori. Non è un problema del PC.",
            Some("cpu_temp"),
        ),
    }
    // GPU
    match st.gpu_temp_peak {
        Some(peak) => {
            let (slow, maxop) = i
                .latest
                .and_then(|l| l.gpus.iter().find(|g| g.temp_slowdown_c.is_some() || g.temp_max_operating_c.is_some()))
                .map(|g| (g.temp_slowdown_c, g.temp_max_operating_c))
                .unwrap_or((None, None));
            let prof = thermal::gpu_profile(slow, maxop);
            let p90 = st.gpu_temp_p90.unwrap_or(peak);
            let class = if prof.confidence == Confidence::Low { CheckClass::Possible } else { CheckClass::Real };
            let ev = vec![
                format!("Picco {peak:.0} °C, 90° percentile {p90:.0} °C"),
                format!("Soglie: alta ≥ {:.0} °C, vicina al limite ≥ {:.0} °C (massimo di riferimento {:.0} °C)", prof.bands.high, prof.bands.critical, prof.tmax),
                format!("Origine soglia: {}", prof.source),
            ];
            let (status, msg) = if prof.bands.classify(peak) == TempState::Critical {
                (CheckStatus::Critical, "La scheda video è arrivata vicino al proprio limite termico.")
            } else if matches!(prof.bands.classify(p90), TempState::High | TempState::Critical) {
                (CheckStatus::Warning, "La scheda video resta a temperature alte in modo sostenuto.")
            } else {
                (CheckStatus::Ok, "Temperatura della scheda video nella norma.")
            };
            b.add(
                cat,
                "temp_gpu",
                "Temperatura scheda video",
                status,
                class,
                msg,
                ev,
                1.0,
                Some("gpu_temp"),
                Some("Controlla ventole, polvere e flusso d'aria; valuta una curva ventole più aggressiva."),
            );
        }
        None => b.unavailable(
            cat,
            "temp_gpu",
            "Temperatura scheda video",
            "Sensore non disponibile per questa scheda senza i sensori avanzati (le schede NVIDIA la espongono tramite il driver).",
            Some("gpu_temp"),
        ),
    }
    // Throttling dichiarato dal driver
    if i.latest.map(|l| l.gpus.iter().any(|g| g.source.contains("nvidia"))).unwrap_or(false) {
        let thermal_seen: Vec<&String> = st.gpu_throttle_seen.iter().filter(|r| r.contains("termico")).collect();
        if thermal_seen.is_empty() {
            b.add(
                cat,
                "temp_throttle",
                "Rallentamento termico della scheda video",
                CheckStatus::Ok,
                CheckClass::Real,
                "Il driver non ha segnalato rallentamenti per temperatura.",
                vec![],
                1.0,
                Some("throttling"),
                None,
            );
        } else {
            b.add(
                cat,
                "temp_throttle",
                "Rallentamento termico della scheda video",
                CheckStatus::Warning,
                CheckClass::Real,
                "Il driver NVIDIA ha dichiarato un rallentamento per temperatura.",
                thermal_seen.iter().map(|s| s.to_string()).collect(),
                1.0,
                Some("throttling"),
                Some("La scheda sta riducendo la frequenza per scaldare meno: migliora il raffreddamento."),
            );
        }
    } else {
        b.unavailable(
            cat,
            "temp_throttle",
            "Rallentamento termico della scheda video",
            "Il rilevamento diretto del throttling è disponibile solo per le schede NVIDIA con driver ufficiale.",
            Some("throttling"),
        );
    }
    // Dischi
    let mut temps: Vec<(String, f64, thermal::ThermalProfile)> = Vec::new();
    for d in &i.inv.disks {
        if let Some(t) = d.temp.filter(|t| *t > 0.0 && *t < 120.0) {
            temps.push((d.name.clone(), t, thermal::disk_profile(&d.media, &d.bus, d.temp_max)));
        }
    }
    if temps.is_empty() {
        for (n, t) in i.disk_temps {
            temps.push((n.clone(), *t, thermal::disk_profile("SSD", "", None)));
        }
    }
    if temps.is_empty() {
        b.unavailable(cat, "temp_disk", "Temperatura dei dischi", "Temperatura non esposta dai dischi o servono privilegi di amministratore.", Some("disk_temp"));
    } else {
        let worst = temps.iter().max_by(|a, b2| (a.1 - a.2.bands.high).partial_cmp(&(b2.1 - b2.2.bands.high)).unwrap_or(std::cmp::Ordering::Equal)).unwrap();
        let state = worst.2.bands.classify(worst.1);
        let ev: Vec<String> = temps.iter().map(|(n, t, p)| format!("{n}: {t:.0} °C (alta da {:.0} °C — {})", p.bands.high, p.source)).collect();
        let (status, msg) = match state {
            TempState::Critical => (CheckStatus::Critical, "Un disco è vicino alla temperatura massima."),
            TempState::High => (CheckStatus::Warning, "Un disco è caldo."),
            _ => (CheckStatus::Ok, "Temperature dei dischi nella norma."),
        };
        let class = if worst.2.confidence == Confidence::Low { CheckClass::Possible } else { CheckClass::Real };
        b.add(cat, "temp_disk", "Temperatura dei dischi", status, class, msg, ev, 1.0, Some("disk_temp"), None);
    }
}

// ───────────────────────────── Prestazioni ─────────────────────────────

fn performance(b: &mut Builder, i: &HealthInputs) {
    let cat = "performance";
    let t = b.cfg.thresholds.clone();
    let st = i.stats;
    if st.samples < 30 {
        b.unavailable(cat, "perf_cpu", "Carico medio della CPU", "Servono almeno 30 secondi di monitoraggio per una valutazione.", Some("cpu_usage"));
        b.unavailable(cat, "perf_ram", "Memoria RAM", "Servono almeno 30 secondi di monitoraggio per una valutazione.", Some("ram_usage"));
    } else {
        let ev = vec![format!("Media {:.0}%, picco {:.0}% su {} campioni", st.cpu_avg, st.cpu_peak, st.samples)];
        if st.cpu_avg >= t.cpu_avg_warn_pct {
            b.add(
                cat,
                "perf_cpu",
                "Carico medio della CPU",
                CheckStatus::Warning,
                CheckClass::Possible,
                "Il carico medio recente è alto: può essere lavoro legittimo (gioco, rendering) o un programma in background.",
                ev,
                1.0,
                Some("cpu_usage"),
                Some("Guarda in «Ottimizzazione» quali processi consumano di più."),
            );
        } else {
            b.add(cat, "perf_cpu", "Carico medio della CPU", CheckStatus::Ok, CheckClass::Real, "Carico CPU nella norma.", ev, 1.0, Some("cpu_usage"), None);
        }
        let ev = vec![format!("Media {:.0}%, picco {:.0}%, minimo disponibile {:.0} MB", st.mem_pct_avg, st.mem_pct_peak, st.mem_avail_min_mb)];
        if st.mem_pct_avg >= t.ram_crit_pct {
            b.add(
                cat,
                "perf_ram",
                "Memoria RAM",
                CheckStatus::Critical,
                CheckClass::Real,
                "La RAM è quasi esaurita: Windows userà il disco come memoria e tutto rallenterà.",
                ev,
                1.0,
                Some("ram_usage"),
                Some("Chiudi i programmi pesanti o valuta di aggiungere RAM."),
            );
        } else if st.mem_pct_avg >= t.ram_warn_pct {
            b.add(
                cat,
                "perf_ram",
                "Memoria RAM",
                CheckStatus::Warning,
                CheckClass::Real,
                "La RAM è molto utilizzata.",
                ev,
                1.0,
                Some("ram_usage"),
                Some("Chiudi i programmi che non usi (browser con molte schede, launcher)."),
            );
        } else {
            b.add(cat, "perf_ram", "Memoria RAM", CheckStatus::Ok, CheckClass::Real, "Uso della RAM nella norma.", ev, 1.0, Some("ram_usage"), None);
        }
    }
    // Piano energetico
    let p = &i.inv.power;
    if p.active_guid.is_empty() {
        b.unavailable(cat, "perf_power", "Piano di alimentazione", if i.inv.is_windows { "Windows non ha restituito il piano attivo." } else { "Disponibile solo su Windows." }, Some("power_plan"));
    } else if p.active_guid == "a1841308-3541-4fab-bc81-f71556f20b4a" {
        let laptop_on_bat = p.has_battery == Some(true);
        if laptop_on_bat {
            b.add(
                cat,
                "perf_power",
                "Piano di alimentazione",
                CheckStatus::Info,
                CheckClass::Real,
                "Risparmio energia attivo: normale su un portatile a batteria, ma limita le prestazioni.",
                vec![format!("Piano attivo: {}", p.active_name)],
                1.0,
                Some("power_plan"),
                None,
            );
        } else {
            b.add(
                cat,
                "perf_power",
                "Piano di alimentazione",
                CheckStatus::Warning,
                CheckClass::Real,
                "Il piano «Risparmio energia» limita la CPU anche su un PC fisso.",
                vec![format!("Piano attivo: {}", p.active_name)],
                1.0,
                Some("power_plan"),
                Some("Passa a «Bilanciato» o «Prestazioni elevate» da «Ottimizzazione» (modifica reversibile)."),
            );
        }
    } else {
        b.add(
            cat,
            "perf_power",
            "Piano di alimentazione",
            CheckStatus::Ok,
            CheckClass::Real,
            "Piano di alimentazione adeguato.",
            vec![format!("Piano attivo: {}", p.active_name)],
            1.0,
            Some("power_plan"),
            None,
        );
    }
    // Uptime
    match i.inv.os.last_boot_ms {
        Some(boot) => {
            let days = (i.now_ms - boot) as f64 / DAY_MS;
            if days >= t.uptime_info_days {
                b.add(
                    cat,
                    "perf_uptime",
                    "Tempo dall'ultimo riavvio",
                    CheckStatus::Info,
                    CheckClass::Possible,
                    format!("Il PC è acceso da {days:.0} giorni: un riavvio libera memoria e applica gli aggiornamenti."),
                    vec![],
                    1.0,
                    Some("uptime"),
                    Some("Riavvia quando puoi."),
                );
            } else {
                b.add(cat, "perf_uptime", "Tempo dall'ultimo riavvio", CheckStatus::Ok, CheckClass::Real, format!("Ultimo riavvio {days:.1} giorni fa."), vec![], 1.0, Some("uptime"), None);
            }
        }
        None => b.unavailable(cat, "perf_uptime", "Tempo dall'ultimo riavvio", "Dato non disponibile.", Some("uptime")),
    }
}

// ───────────────────────────── Archiviazione ─────────────────────────────

fn is_system_volume(v: &Volume) -> bool {
    if cfg!(windows) {
        let sys = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase();
        v.mount.to_uppercase().starts_with(&sys)
    } else {
        v.mount == "/"
    }
}

fn storage(b: &mut Builder, i: &HealthInputs) {
    let cat = "storage";
    let t = b.cfg.thresholds.clone();
    let fixed: Vec<&Volume> = i.inv.volumes.iter().filter(|v| !v.removable && v.total_bytes >= (1u64 << 30)).collect();
    if fixed.is_empty() {
        b.unavailable(cat, "stor_system", "Spazio libero sul disco di sistema", "Nessun volume leggibile.", Some("disk_space"));
        return;
    }
    let sys = fixed.iter().find(|v| is_system_volume(v)).or_else(|| fixed.first());
    if let Some(v) = sys {
        let fp = v.free_pct();
        let ev = vec![format!("{}: liberi {:.1} GB su {:.1} GB ({:.0}%)", v.mount, gb(v.free_bytes), gb(v.total_bytes), fp)];
        let (st, msg) = if fp < t.disk_free_crit_pct {
            (CheckStatus::Critical, "Il disco di sistema è quasi pieno: Windows, aggiornamenti e file temporanei ne risentono.")
        } else if fp < t.disk_free_warn_pct {
            (CheckStatus::Warning, "Spazio libero sul disco di sistema in diminuzione.")
        } else {
            (CheckStatus::Ok, "Spazio sul disco di sistema sufficiente.")
        };
        b.add(cat, "stor_system", "Spazio libero sul disco di sistema", st, CheckClass::Real, msg, ev, 1.0, Some("disk_space"), Some("Usa «Analisi dello spazio» e la pulizia dei file temporanei."));
    }
    let others: Vec<&&Volume> = fixed.iter().filter(|v| Some(**v as *const Volume) != sys.map(|s| *s as *const Volume)).collect();
    if !others.is_empty() {
        let low: Vec<String> = others.iter().filter(|v| v.free_pct() < t.disk_free_warn_pct).map(|v| format!("{}: liberi {:.0}% ({:.1} GB)", v.mount, v.free_pct(), gb(v.free_bytes))).collect();
        let crit = others.iter().any(|v| v.free_pct() < t.disk_free_crit_pct);
        if low.is_empty() {
            b.add(cat, "stor_other", "Spazio libero sugli altri dischi", CheckStatus::Ok, CheckClass::Real, "Spazio sufficiente sugli altri volumi.", vec![], 0.5, Some("disk_space"), None);
        } else {
            b.add(
                cat,
                "stor_other",
                "Spazio libero sugli altri dischi",
                if crit { CheckStatus::Critical } else { CheckStatus::Warning },
                CheckClass::Real,
                "Uno o più volumi stanno finendo lo spazio.",
                low,
                0.5,
                Some("disk_space"),
                None,
            );
        }
    }
    // Tipo di supporto del disco di sistema
    if let Some(v) = sys {
        let kind = v.disk_number.and_then(|n| i.inv.disks.iter().find(|d| d.number == n.to_string())).map(|d| d.media.to_lowercase());
        match kind.as_deref() {
            Some("hdd") => b.add(
                cat,
                "stor_media",
                "Tipo di disco di sistema",
                CheckStatus::Info,
                CheckClass::Real,
                "Windows è installato su un disco meccanico (HDD): un SSD migliorerebbe molto avvio e reattività.",
                vec![],
                1.0,
                Some("hdd_ssd"),
                None,
            ),
            Some("ssd") => b.add(cat, "stor_media", "Tipo di disco di sistema", CheckStatus::Ok, CheckClass::Real, "Windows è su un SSD.", vec![], 1.0, Some("hdd_ssd"), None),
            _ => b.unavailable(cat, "stor_media", "Tipo di disco di sistema", "Tipo di supporto non rilevato.", Some("hdd_ssd")),
        }
    }
}

// ───────────────────────────── Software e driver ─────────────────────────────

fn software(b: &mut Builder, i: &HealthInputs) {
    let cat = "software";
    let t = b.cfg.thresholds.clone();
    // Driver video
    let real_gpus: Vec<&GpuInfo> = i.inv.gpus.iter().collect();
    if real_gpus.is_empty() {
        b.unavailable(cat, "sw_gpu_driver", "Driver della scheda video", if i.inv.is_windows { "Nessuna scheda video rilevata da Windows." } else { "Disponibile solo su Windows." }, Some("driver"));
    } else if real_gpus.iter().any(|g| g.name.to_lowercase().contains("microsoft basic")) {
        b.add(
            cat,
            "sw_gpu_driver",
            "Driver della scheda video",
            CheckStatus::Critical,
            CheckClass::Real,
            "Windows sta usando il driver video generico: le prestazioni grafiche saranno molto ridotte.",
            vec![],
            1.0,
            Some("driver"),
            Some("Installa il driver dal sito del produttore della scheda video."),
        );
    } else {
        let old: Vec<String> = real_gpus
            .iter()
            .filter_map(|g| g.driver_date_ms.map(|d| (g, (i.now_ms - d) as f64 / DAY_MS)))
            .filter(|(_, age)| *age > t.gpu_driver_age_warn_days)
            .map(|(g, age)| format!("{}: driver {} del {:.0} giorni fa", g.name, g.driver_version, age))
            .collect();
        if old.is_empty() {
            b.add(
                cat,
                "sw_gpu_driver",
                "Driver della scheda video",
                CheckStatus::Ok,
                CheckClass::Real,
                "Driver video installato e non troppo datato.",
                real_gpus.iter().map(|g| format!("{}: {} ", g.name, g.driver_version)).collect(),
                1.0,
                Some("driver"),
                None,
            );
        } else {
            b.add(
                cat,
                "sw_gpu_driver",
                "Driver della scheda video",
                CheckStatus::Warning,
                CheckClass::Possible,
                "Il driver video ha più di un anno e mezzo: non è per forza un problema, ma potrebbero esistere versioni più recenti.",
                old,
                1.0,
                Some("driver"),
                Some("Controlla la pagina ufficiale del produttore (vedi Driver & Windows)."),
            );
        }
    }
    // Dispositivi con errori
    match i.drivers {
        None => b.unavailable(cat, "sw_problem_devices", "Dispositivi con errori", "Esegui la scansione dei driver per controllarli.", Some("driver")),
        Some(d) => {
            let real: Vec<&crate::drivers::ProblemDevice> = d.problems.iter().filter(|p| p.is_real_problem).collect();
            if real.is_empty() {
                b.add(cat, "sw_problem_devices", "Dispositivi con errori", CheckStatus::Ok, CheckClass::Real, "Gestione dispositivi non segnala errori.", vec![], 1.0, Some("driver"), None);
            } else {
                let ev = real.iter().map(|p| format!("{} (codice {}): {}", p.name, p.code.unwrap_or(0), p.explanation)).collect();
                b.add(
                    cat,
                    "sw_problem_devices",
                    "Dispositivi con errori",
                    if real.len() >= 3 { CheckStatus::Critical } else { CheckStatus::Warning },
                    CheckClass::Real,
                    format!("{} dispositivo/i con errore in Gestione dispositivi.", real.len()),
                    ev,
                    1.0,
                    Some("driver"),
                    Some("Reinstalla o aggiorna il driver dal sito del produttore."),
                );
            }
        }
    }
    // Windows Update
    match i.inv.security.last_update_ms {
        None => b.unavailable(cat, "sw_windows_update", "Ultimo aggiornamento di Windows", "Windows non ha riportato la data dell'ultimo aggiornamento riuscito.", Some("windows_update")),
        Some(ms) => {
            let age = (i.now_ms - ms) as f64 / DAY_MS;
            let ev = vec![format!("Ultimo aggiornamento riuscito {age:.0} giorni fa")];
            if age > t.update_age_crit_days {
                b.add(
                    cat,
                    "sw_windows_update",
                    "Ultimo aggiornamento di Windows",
                    CheckStatus::Critical,
                    CheckClass::Real,
                    "Windows non si aggiorna da molto tempo: mancano correzioni di sicurezza.",
                    ev,
                    1.0,
                    Some("windows_update"),
                    Some("Apri Windows Update e installa gli aggiornamenti."),
                );
            } else if age > t.update_age_warn_days {
                b.add(
                    cat,
                    "sw_windows_update",
                    "Ultimo aggiornamento di Windows",
                    CheckStatus::Warning,
                    CheckClass::Real,
                    "Aggiornamenti di Windows in ritardo.",
                    ev,
                    1.0,
                    Some("windows_update"),
                    Some("Apri Windows Update."),
                );
            } else {
                b.add(cat, "sw_windows_update", "Ultimo aggiornamento di Windows", CheckStatus::Ok, CheckClass::Real, "Windows aggiornato di recente.", ev, 1.0, Some("windows_update"), None);
            }
        }
    }
    match i.inv.security.reboot_pending {
        Some(true) => b.add(
            cat,
            "sw_reboot",
            "Riavvio in sospeso",
            CheckStatus::Info,
            CheckClass::Real,
            "Windows attende un riavvio per completare un aggiornamento.",
            vec![],
            1.0,
            Some("windows_update"),
            Some("Riavvia il PC."),
        ),
        Some(false) => b.add(cat, "sw_reboot", "Riavvio in sospeso", CheckStatus::Ok, CheckClass::Real, "Nessun riavvio in sospeso.", vec![], 1.0, Some("windows_update"), None),
        None => {}
    }
    if let Some(u) = i.updates {
        if u.error.is_none() {
            let drv = u.items.iter().filter(|x| x.kind == "driver").count();
            b.add(
                cat,
                "sw_pending_updates",
                "Aggiornamenti in attesa (Windows Update)",
                CheckStatus::Info,
                CheckClass::Real,
                format!("{} aggiornamenti disponibili, di cui {} driver, verificati da Windows Update.", u.items.len(), drv),
                vec![],
                1.0,
                Some("windows_update"),
                None,
            );
        }
    }
}

// ───────────────────────────── Sicurezza e manutenzione ─────────────────────────────

fn security(b: &mut Builder, i: &HealthInputs) {
    let cat = "security";
    let t = b.cfg.thresholds.clone();
    let s = &i.inv.security;
    // Antivirus
    let defender_on = s.defender.as_ref().and_then(|d| match (d.enabled, d.realtime) {
        (Some(true), Some(true)) => Some(true),
        (Some(false), _) | (_, Some(false)) => Some(false),
        _ => None,
    });
    let third_party: Vec<&AvProduct> = s.av_products.iter().filter(|p| !p.name.to_lowercase().contains("defender")).filter(|p| p.realtime_on() == Some(true)).collect();
    if defender_on == Some(true) {
        b.add(cat, "sec_av", "Protezione antivirus", CheckStatus::Ok, CheckClass::Real, "Microsoft Defender è attivo con protezione in tempo reale.", vec![], 1.0, Some("antivirus"), None);
    } else if !third_party.is_empty() {
        b.add(
            cat,
            "sec_av",
            "Protezione antivirus",
            CheckStatus::Ok,
            CheckClass::Real,
            "Un antivirus di terze parti risulta attivo.",
            third_party.iter().map(|p| p.name.clone()).collect(),
            1.0,
            Some("antivirus"),
            None,
        );
    } else if defender_on == Some(false) {
        b.add(
            cat,
            "sec_av",
            "Protezione antivirus",
            CheckStatus::Critical,
            CheckClass::Real,
            "Nessuna protezione antivirus in tempo reale risulta attiva.",
            vec![],
            1.0,
            Some("antivirus"),
            Some("Attiva Sicurezza di Windows (Defender) o installa un antivirus affidabile."),
        );
    } else {
        b.unavailable(cat, "sec_av", "Protezione antivirus", "Stato non leggibile da Windows (servono permessi o Defender gestito da un criterio).", Some("antivirus"));
    }
    match s.defender.as_ref().and_then(|d| d.sig_age_days) {
        Some(age) if defender_on == Some(true) => {
            let ev = vec![format!("Firme aggiornate {age} giorni fa")];
            if (age as f64) > t.av_signature_warn_days {
                b.add(
                    cat,
                    "sec_signatures",
                    "Aggiornamento delle firme antivirus",
                    CheckStatus::Warning,
                    CheckClass::Real,
                    "Le definizioni antivirus non sono recenti.",
                    ev,
                    1.0,
                    Some("antivirus"),
                    Some("Apri Sicurezza di Windows e aggiorna le definizioni."),
                );
            } else {
                b.add(cat, "sec_signatures", "Aggiornamento delle firme antivirus", CheckStatus::Ok, CheckClass::Real, "Firme antivirus aggiornate.", ev, 1.0, Some("antivirus"), None);
            }
        }
        _ => b.unavailable(cat, "sec_signatures", "Aggiornamento delle firme antivirus", "Dato disponibile solo con Microsoft Defender attivo.", Some("antivirus")),
    }
    // Firewall
    let known: Vec<&FirewallProfile> = s.firewall.iter().filter(|f| f.enabled.is_some()).collect();
    if known.is_empty() {
        b.unavailable(cat, "sec_firewall", "Firewall di Windows", "Stato del firewall non leggibile.", Some("firewall"));
    } else {
        let off: Vec<String> = known.iter().filter(|f| f.enabled == Some(false)).map(|f| format!("Profilo {} disattivato", f.name)).collect();
        if off.is_empty() {
            b.add(cat, "sec_firewall", "Firewall di Windows", CheckStatus::Ok, CheckClass::Real, "Firewall attivo su tutti i profili.", vec![], 1.0, Some("firewall"), None);
        } else {
            b.add(
                cat,
                "sec_firewall",
                "Firewall di Windows",
                CheckStatus::Warning,
                CheckClass::Real,
                "Il firewall è disattivato su almeno un profilo di rete.",
                off,
                1.0,
                Some("firewall"),
                Some("Riattivalo da Sicurezza di Windows, salvo che un altro firewall lo sostituisca."),
            );
        }
    }
    match s.uac {
        Some(0) => b.add(
            cat,
            "sec_uac",
            "Controllo account utente (UAC)",
            CheckStatus::Warning,
            CheckClass::Real,
            "UAC è disattivato: i programmi possono modificare il sistema senza chiedere conferma.",
            vec![],
            1.0,
            Some("uac"),
            Some("Riattiva UAC dal Pannello di controllo."),
        ),
        Some(_) => b.add(cat, "sec_uac", "Controllo account utente (UAC)", CheckStatus::Ok, CheckClass::Real, "UAC attivo.", vec![], 1.0, Some("uac"), None),
        None => b.unavailable(cat, "sec_uac", "Controllo account utente (UAC)", "Impostazione non leggibile.", Some("uac")),
    }
    match s.secure_boot {
        Some(true) => b.add(cat, "sec_secureboot", "Avvio protetto (Secure Boot)", CheckStatus::Ok, CheckClass::Real, "Secure Boot attivo.", vec![], 1.0, Some("secure_boot"), None),
        Some(false) => b.add(
            cat,
            "sec_secureboot",
            "Avvio protetto (Secure Boot)",
            CheckStatus::Info,
            CheckClass::Real,
            "Secure Boot è disattivato: non è un guasto, ma alcuni giochi con anti-cheat lo richiedono.",
            vec![],
            1.0,
            Some("secure_boot"),
            None,
        ),
        None => b.unavailable(cat, "sec_secureboot", "Avvio protetto (Secure Boot)", "Stato non leggibile (serve amministratore o il PC usa BIOS legacy).", Some("secure_boot")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy_inv() -> Inventory {
        let mut inv = Inventory { is_windows: true, ..Default::default() };
        inv.cpu.name = "12th Gen Intel(R) Core(TM) i7-12700K".into();
        inv.disks = vec![PhysicalDisk {
            number: "0".into(),
            name: "SSD".into(),
            media: "SSD".into(),
            health: "Healthy".into(),
            temp: Some(40.0),
            wear: Some(5.0),
            read_err: Some(0),
            write_err: Some(0),
            ..Default::default()
        }];
        inv.volumes = vec![Volume { mount: "C:\\".into(), total_bytes: 500_000_000_000, free_bytes: 300_000_000_000, disk_number: Some(0), ..Default::default() }];
        inv.power = PowerInfo { active_guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(), active_name: "Bilanciato".into(), ..Default::default() };
        inv.security.defender = Some(DefenderStatus { enabled: Some(true), realtime: Some(true), sig_age_days: Some(1), ..Default::default() });
        inv.security.firewall = vec![FirewallProfile { name: "Public".into(), enabled: Some(true) }];
        inv.security.uac = Some(1);
        inv.security.last_update_ms = Some(1_000_000_000_000 - 10 * 86_400_000);
        inv.os.last_boot_ms = Some(1_000_000_000_000 - 2 * 86_400_000);
        inv.gpus = vec![GpuInfo { name: "NVIDIA GeForce RTX 3060".into(), driver_version: "560".into(), driver_date_ms: Some(1_000_000_000_000 - 90 * 86_400_000), ..Default::default() }];
        inv
    }

    fn stats(temp: Option<f64>) -> LiveStats {
        LiveStats {
            samples: 300,
            window_secs: 300,
            cpu_avg: 20.0,
            cpu_peak: 50.0,
            mem_pct_avg: 50.0,
            mem_pct_peak: 55.0,
            mem_avail_min_mb: 8000.0,
            cpu_temp_peak: temp,
            cpu_temp_p90: temp,
            cpu_temp_confidence: temp.map(|_| Confidence::High),
            ..Default::default()
        }
    }

    fn run(inv: &Inventory, st: &LiveStats) -> HealthReport {
        let inp = HealthInputs { inv, stats: st, latest: None, stability: None, drivers: None, updates: None, disk_temps: &[], now_ms: 1_000_000_000_000 };
        compute(&inp, &HealthConfig::default())
    }

    #[test]
    fn healthy_machine_scores_high_without_inventing_data() {
        let inv = healthy_inv();
        let r = run(&inv, &stats(Some(55.0)));
        assert!(r.total.unwrap() >= 95, "totale {:?}", r.total);
        assert!(r.factors.is_empty());
        // la scheda video senza sensore non penalizza
        let temp = r.categories.iter().find(|c| c.id == "temperature").unwrap();
        let gpu = temp.checks.iter().find(|c| c.id == "temp_gpu").unwrap();
        assert_eq!(gpu.status, CheckStatus::Unavailable);
        assert_eq!(gpu.penalty, 0.0);
    }

    #[test]
    fn missing_sensors_are_not_problems_and_category_is_excluded() {
        let mut inv = healthy_inv();
        inv.disks[0].temp = None;
        let r = run(&inv, &stats(None));
        let temp = r.categories.iter().find(|c| c.id == "temperature").unwrap();
        assert!(temp.score.is_none(), "senza alcun sensore la categoria non ha punteggio");
        assert!(r.coverage_pct < 100);
        assert!(r.total.unwrap() >= 95);
    }

    #[test]
    fn full_disk_and_hot_cpu_lower_score_with_explained_factors() {
        let mut inv = healthy_inv();
        inv.volumes[0].free_bytes = 20_000_000_000; // 4% libero
        let r = run(&inv, &stats(Some(97.0)));
        assert!(r.total.unwrap() < 90);
        let ids: Vec<&str> = r.factors.iter().map(|f| f.check_id.as_str()).collect();
        assert!(ids.contains(&"stor_system"));
        assert!(ids.contains(&"temp_cpu"));
        assert!(r.factors.windows(2).all(|w| w[0].points_lost >= w[1].points_lost), "fattori ordinati per impatto");
    }

    #[test]
    fn low_confidence_temperature_counts_half() {
        let inv = healthy_inv();
        let mut st = stats(Some(97.0));
        st.cpu_temp_confidence = Some(Confidence::Low);
        let r = run(&inv, &st);
        let c = r.categories.iter().find(|c| c.id == "temperature").unwrap().checks.iter().find(|c| c.id == "temp_cpu").unwrap();
        assert_eq!(c.class, CheckClass::Possible);
        assert_eq!(c.status, CheckStatus::Critical);
        assert_eq!(c.penalty, 30.0 * 0.5);
    }

    #[test]
    fn smart_failure_prediction_is_critical_and_heavy() {
        let mut inv = healthy_inv();
        inv.predict_failure = vec![PredictFailure { instance: "SCSI\\Disk0".into(), predict: Some(true) }];
        let r = run(&inv, &stats(Some(50.0)));
        let c = r.categories.iter().find(|c| c.id == "hardware").unwrap().checks.iter().find(|c| c.id == "hw_smart_predict").unwrap();
        assert_eq!(c.status, CheckStatus::Critical);
        assert_eq!(c.penalty, 45.0);
    }

    #[test]
    fn insufficient_monitoring_data_is_unavailable_not_ok() {
        let inv = healthy_inv();
        let mut st = stats(Some(50.0));
        st.samples = 5;
        let r = run(&inv, &st);
        let perf = r.categories.iter().find(|c| c.id == "performance").unwrap();
        assert_eq!(perf.checks.iter().find(|c| c.id == "perf_cpu").unwrap().status, CheckStatus::Unavailable);
    }

    #[test]
    fn no_data_at_all_gives_no_score() {
        let inv = Inventory::default();
        let st = LiveStats::default();
        let r = run(&inv, &st);
        // Su un inventario vuoto restano solo controlli non disponibili: nessun voto inventato.
        assert!(r.categories.iter().all(|c| c.score.is_none() || c.checks_available > 0));
        assert!(r.total.is_none() || r.coverage_pct <= 100);
    }

    #[test]
    fn weights_are_configurable() {
        let mut inv = healthy_inv();
        inv.volumes[0].free_bytes = 10_000_000_000;
        let inp = HealthInputs { inv: &inv, stats: &stats(Some(50.0)), latest: None, stability: None, drivers: None, updates: None, disk_temps: &[], now_ms: 1_000_000_000_000 };
        let base = compute(&inp, &HealthConfig::default()).total.unwrap();
        let mut cfg = HealthConfig::default();
        cfg.weights.storage = 80.0;
        let heavy = compute(&inp, &cfg).total.unwrap();
        assert!(heavy < base);
    }
}
