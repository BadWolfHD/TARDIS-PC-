//! Diagnosi dei cali di prestazioni nei giochi, basata su ipotesi con prove.
//!
//! Regola d'oro: una causa è «supportata» solo se i dati misurati la sostengono; è «non
//! supportata» solo se i dati disponibili la escludono; in tutti gli altri casi è
//! «sconosciuta» e si spiega che cosa manca. Nessuna causa viene attribuita senza prove.

use crate::lol::LolReport;
use crate::model::Inventory;
use crate::session::SessionSummary;
use crate::stability::{count, StabilityReport};
use crate::thermal::{self, TempState};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Hypothesis {
    pub id: String,
    pub label: String,
    /// "supported" | "not_supported" | "unknown"
    #[cfg_attr(test, ts(type = "\"supported\" | \"not_supported\" | \"unknown\""))]
    pub status: String,
    pub evidence: Vec<String>,
    pub what_to_do: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Diagnosis {
    pub hypotheses: Vec<Hypothesis>,
    pub verdict: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BgProc {
    pub name: String,
    pub label: String,
    pub cpu_pct: f32,
    pub mem_mb: f64,
}

pub struct DiagInput<'a> {
    pub summary: &'a SessionSummary,
    pub inv: &'a Inventory,
    pub stability: Option<&'a StabilityReport>,
    pub lol: Option<&'a LolReport>,
    pub background: &'a [BgProc],
    /// `Some(true)` se il gioco è su un disco meccanico.
    pub game_on_hdd: Option<bool>,
    pub active_power_plan_is_saver: Option<bool>,
}

fn h(id: &str, label: &str) -> Hypothesis {
    Hypothesis { id: id.into(), label: label.into(), status: "unknown".into(), ..Default::default() }
}

pub fn diagnose(i: &DiagInput) -> Diagnosis {
    let s = i.summary;
    let mut out = Vec::new();

    // 1. Temperature
    let mut t = h("temperatures", "Temperature troppo alte (throttling termico)");
    let cpu_prof = thermal::cpu_profile(&i.inv.cpu.name);
    let gpu_prof = thermal::gpu_profile(s.gpu_slowdown_c, s.gpu_max_operating_c);
    let mut hot = false;
    let mut known = false;
    if let Some(c) = s.cpu_temp_max {
        known = true;
        t.evidence.push(format!("CPU: massimo {c:.0} °C (alta da {:.0} °C per questo modello — {})", cpu_prof.bands.high, cpu_prof.source));
        if cpu_prof.bands.classify(c) != TempState::Normal && cpu_prof.bands.classify(c) != TempState::Warm {
            hot = true;
        }
    }
    if let Some(g) = s.gpu_temp_max {
        known = true;
        t.evidence.push(format!("GPU: massimo {g:.0} °C (alta da {:.0} °C — {})", gpu_prof.bands.high, gpu_prof.source));
        if matches!(gpu_prof.bands.classify(g), TempState::High | TempState::Critical) {
            hot = true;
        }
    }
    let thermal_throttle: Vec<&String> = s.gpu_throttle.iter().filter(|r| r.to_lowercase().contains("termic")).collect();
    if !thermal_throttle.is_empty() {
        hot = true;
        t.evidence.push(format!("Il driver video ha dichiarato rallentamento termico: {}", thermal_throttle.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(", ")));
    }
    for d in &s.drops {
        if let (Some(gt), Some(sg)) = (d.gpu_temp, s.gpu_temp_max) {
            if gt >= sg - 2.0 {
                t.evidence.push(format!("Al calo del secondo {} la GPU era a {gt:.0} °C, il suo massimo della sessione.", d.start_s));
            }
        }
    }
    t.status = if hot {
        "supported".into()
    } else if known {
        "not_supported".into()
    } else {
        t.evidence.push("Nessun sensore di temperatura disponibile in questa sessione: non si può né provare né escludere.".into());
        "unknown".into()
    };
    if hot {
        t.what_to_do = vec![
            "Pulisci polvere da dissipatori e ventole e controlla il flusso d'aria del case.".into(),
            "Verifica che le ventole girino e che la curva non sia troppo bassa.".into(),
            "Se il PC ha qualche anno, la pasta termica potrebbe essere da sostituire.".into(),
        ];
    }
    out.push(t);

    // 2. Limite CPU
    let mut c = h("cpu_limit", "La CPU è il limite (colli di bottiglia)");
    c.evidence.push(format!("CPU media {:.0}% (picco {:.0}%), core più carico in media {:.0}%", s.cpu_avg, s.cpu_max, s.cpu_core_max_avg));
    match s.gpu_util_avg {
        Some(g) => {
            c.evidence.push(format!("GPU media {g:.0}%"));
            if s.cpu_core_max_avg >= 90.0 && g < 85.0 {
                c.status = "supported".into();
                c.evidence.push("Un core è quasi saturo mentre la GPU ha margine: il gioco è limitato dal thread principale della CPU.".into());
                c.what_to_do = vec![
                    "Chiudi i programmi in background che usano CPU.".into(),
                    "Abbassare la qualità grafica non aiuta se il limite è la CPU: conta di più la complessità della scena (effetti, numero di unità).".into(),
                ];
            } else if s.cpu_core_max_avg < 80.0 && s.cpu_avg < 70.0 {
                c.status = "not_supported".into();
            }
        }
        None => c.evidence.push("Il carico della GPU non è disponibile: non si può confrontare con quello della CPU.".into()),
    }
    out.push(c);

    // 3. Limite GPU
    let mut g = h("gpu_limit", "La scheda video è il limite");
    match s.gpu_util_avg {
        Some(u) => {
            g.evidence.push(format!("GPU media {u:.0}%, picco {:.0}%", s.gpu_util_max.unwrap_or(u)));
            if u >= 95.0 && s.cpu_core_max_avg < 90.0 {
                g.status = "supported".into();
                g.evidence.push("La scheda lavora al massimo: è normale e non è un guasto; significa che gli FPS dipendono da risoluzione e qualità.".into());
                g.what_to_do = vec!["Per più FPS riduci risoluzione o qualità degli effetti; per meno rumore e calore imposta un limite di FPS.".into()];
            } else if u < 85.0 {
                g.status = "not_supported".into();
            }
        }
        None => g.evidence.push("Carico GPU non disponibile su questo PC.".into()),
    }
    out.push(g);

    // 4. RAM
    let mut r = h("ram", "Memoria RAM insufficiente");
    r.evidence.push(format!("RAM usata: media {:.0}%, massimo {:.0}%; memoria virtuale (swap) massima {:.0} MB", s.ram_pct_avg, s.ram_pct_max, s.swap_peak_mb));
    if s.ram_pct_max >= 90.0 || s.swap_peak_mb >= 1024.0 {
        r.status = "supported".into();
        r.what_to_do = vec!["Chiudi browser con molte schede e altri programmi pesanti prima di giocare.".into(), "Se succede spesso, valuta più RAM.".into()];
    } else {
        r.status = "not_supported".into();
    }
    out.push(r);

    // 5. Driver
    let mut d = h("drivers", "Driver video problematici");
    let basic = i.inv.gpus.iter().any(|x| x.name.to_lowercase().contains("microsoft basic"));
    let tdr = i.stability.map(|st| count(&st.display_tdr)).unwrap_or(None);
    if basic {
        d.status = "supported".into();
        d.evidence.push("Windows sta usando il driver video generico (Microsoft Basic Display).".into());
    }
    if let Some(n) = tdr.filter(|n| *n > 0) {
        d.status = "supported".into();
        d.evidence.push(format!("{n} reset del driver video registrati da Windows di recente."));
    }
    if d.status == "unknown" {
        if let (Some(gpu), Some(st)) = (i.inv.gpus.first(), i.stability) {
            if count(&st.display_tdr) == Some(0) {
                d.status = "not_supported".into();
                d.evidence.push(format!("Nessun reset del driver video recente. Driver attuale: {} {}.", gpu.name, gpu.driver_version));
            }
        } else {
            d.evidence.push("Esegui l'analisi di stabilità per leggere i reset del driver video registrati da Windows.".into());
        }
    }
    if d.status == "supported" {
        d.what_to_do = vec!["Reinstalla il driver video scaricandolo SOLO dal sito del produttore della scheda.".into()];
    }
    out.push(d);

    // 6. Processi in background
    let mut b = h("background", "Programmi in background che consumano risorse");
    let total_cpu: f32 = i.background.iter().map(|p| p.cpu_pct).sum();
    for p in i.background.iter().filter(|p| p.cpu_pct >= 1.0 || p.mem_mb >= 300.0).take(6) {
        b.evidence.push(format!("{} ({}): CPU {:.1}%, RAM {:.0} MB", p.name, p.label, p.cpu_pct, p.mem_mb));
    }
    if total_cpu >= 8.0 && (s.cpu_core_max_avg >= 85.0 || s.cpu_avg >= 70.0) {
        b.status = "supported".into();
        b.evidence.push(format!("Insieme usano circa il {total_cpu:.0}% della CPU mentre la CPU è già molto carica."));
        b.what_to_do = vec!["Chiudili prima di giocare (sezione Ottimizzazione → Processi).".into()];
    } else if i.background.is_empty() || total_cpu < 3.0 {
        b.status = "not_supported".into();
        if i.background.is_empty() {
            b.evidence.push("Nessun programma in background noto per interferire era in esecuzione a fine sessione.".into());
        }
    } else {
        b.evidence.push("Consumano poco rispetto al carico complessivo: non risultano la causa.".into());
        b.status = "not_supported".into();
    }
    out.push(b);

    // 7. Archiviazione
    let mut st = h("storage", "Disco lento o quasi pieno");
    let sysvol_free = i.inv.volumes.iter().find(|v| v.mount.to_uppercase().starts_with("C:") || v.mount == "/").map(|v| v.free_pct());
    if let Some(fp) = sysvol_free {
        st.evidence.push(format!("Spazio libero sul disco di sistema: {fp:.0}%"));
        if fp < 10.0 {
            st.status = "supported".into();
            st.what_to_do = vec!["Libera spazio: sotto il 10% Windows e i giochi rallentano. Usa la pulizia in «Archiviazione».".into()];
        } else {
            st.status = "not_supported".into();
        }
    }
    if i.game_on_hdd == Some(true) {
        st.evidence
            .push("Il gioco è installato su un disco meccanico (HDD): i caricamenti e alcuni scatti possono dipendere da questo, ma gli FPS di solito no. Non è una prova sufficiente da sola.".into());
        if st.status == "not_supported" {
            st.status = "unknown".into();
        }
    }
    if st.evidence.is_empty() {
        st.evidence.push("Spazio libero non disponibile.".into());
    }
    out.push(st);

    // 8. Alimentazione
    let mut p = h("power", "Impostazioni di alimentazione che limitano la CPU");
    if i.active_power_plan_is_saver == Some(true) {
        p.status = "supported".into();
        p.evidence.push("Il piano «Risparmio energia» è attivo.".into());
        p.what_to_do = vec!["Passa a «Bilanciato» o «Prestazioni elevate» da «Ottimizzazione» (modifica reversibile).".into()];
    }
    if let (Some(f), Some(base)) = (s.cpu_freq_avg, i.inv.cpu.max_mhz) {
        let ratio = f / base as f64;
        p.evidence.push(format!("Frequenza media stimata {f:.0} MHz su {base} MHz dichiarati ({:.0}%)", ratio * 100.0));
        if ratio < 0.6 && s.cpu_avg >= 60.0 && p.status != "supported" {
            p.status = "supported".into();
            p.evidence.push("Con carico alto la CPU resta a frequenze basse: possibile limite di alimentazione o termico.".into());
        } else if p.status == "unknown" && i.active_power_plan_is_saver == Some(false) {
            p.status = "not_supported".into();
        }
    } else if p.status == "unknown" {
        p.evidence.push("Frequenza della CPU o piano di alimentazione non disponibili.".into());
    }
    out.push(p);

    // 9. Impostazioni di gioco
    let mut gs = h("game_settings", "Impostazioni grafiche del gioco");
    if let Some(l) = i.lol.filter(|l| l.found) {
        if let (Some(w), Some(hh)) = (l.settings.width, l.settings.height) {
            gs.evidence.push(format!("Risoluzione {w}×{hh}"));
        }
        if let Some(m) = &l.settings.window_mode_label {
            gs.evidence.push(format!("Modalità finestra: {m}"));
        }
        if let Some(v) = l.settings.vsync {
            gs.evidence.push(format!("VSync {}", if v { "attivo (limita gli FPS alla frequenza dello schermo)" } else { "disattivo" }));
        }
        if let Some(f) = &l.settings.frame_cap_raw {
            gs.evidence.push(format!("Limite FPS (valore grezzo): {f}"));
        }
    }
    gs.evidence.push("Nessun dato dimostra che le impostazioni siano la causa: per verificarlo cambia UNA sola impostazione alla volta e confronta due sessioni.".into());
    out.push(gs);

    // 10. Software Riot / file del gioco
    let mut rc = h("riot_client", "File o client di League of Legends danneggiati");
    if let Some(l) = i.lol.filter(|l| l.found) {
        let bad = !l.integrity.problems.is_empty() || !l.integrity.missing_key_files.is_empty();
        let logs: Vec<&crate::lol::LogFinding> = l.log_findings.iter().filter(|f| matches!(f.id.as_str(), "corruption" | "crash" | "gpu_device_lost" | "out_of_memory")).collect();
        if bad {
            rc.status = "supported".into();
            rc.evidence.push(format!("Controllo parziale dei file: {} anomalie su {} file.", l.integrity.problems.len() + l.integrity.missing_key_files.len(), l.integrity.checked));
        }
        for f in &logs {
            rc.evidence.push(format!("Nei log: {} (×{}) — «{}»", f.meaning, f.count, f.sample));
        }
        if !logs.is_empty() && rc.status == "unknown" {
            rc.status = "supported".into();
        }
        if rc.status == "unknown" {
            rc.status = "not_supported".into();
            rc.evidence.push(format!(
                "Nessuna anomalia nel controllo parziale ({} file) né nei {} file di log recenti. Il controllo non è completo come la verifica del Riot Client.",
                l.integrity.checked, l.log_files_scanned
            ));
        } else {
            rc.what_to_do = vec!["Segui la «Riparazione guidata»: prima la riparazione dal Riot Client, la reinstallazione solo come ultima risorsa.".into()];
        }
    } else {
        rc.evidence.push("League of Legends non è stato analizzato.".into());
    }
    out.push(rc);

    let supported: Vec<&str> = out.iter().filter(|x| x.status == "supported" && x.id != "game_settings").map(|x| x.label.as_str()).collect();
    let verdict = if !s.fps_available && s.duration_s < 30 {
        "Sessione troppo corta per trarre conclusioni: registra almeno qualche minuto, meglio includendo un calo di FPS.".to_string()
    } else if supported.is_empty() {
        let mut v = String::from("Nessuna causa è dimostrata dai dati di questa sessione.");
        if s.drops.is_empty() && s.fps_available {
            v.push_str(" Non ci sono stati cali di FPS durante la registrazione: il problema potrebbe non essersi presentato. Registra di nuovo finché non succede.");
        }
        if !s.fps_available {
            v.push_str(" Senza gli FPS misurati non è possibile collegare i cali alle altre misure.");
        }
        v
    } else {
        format!("Cause supportate dai dati: {}. Le altre sono escluse o non verificabili con i dati disponibili.", supported.join("; "))
    };
    Diagnosis { hypotheses: out, verdict }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use crate::session::Drop;

    fn base_summary() -> SessionSummary {
        SessionSummary {
            duration_s: 600,
            fps_available: true,
            frames: 100_000,
            avg_fps: Some(140.0),
            cpu_avg: 35.0,
            cpu_max: 60.0,
            cpu_core_max_avg: 60.0,
            gpu_util_avg: Some(55.0),
            gpu_util_max: Some(70.0),
            ram_pct_avg: 50.0,
            ram_pct_max: 55.0,
            cpu_temp_max: Some(70.0),
            gpu_temp_max: Some(65.0),
            ..Default::default()
        }
    }
    fn inv() -> Inventory {
        let mut i = Inventory { is_windows: true, ..Default::default() };
        i.cpu.name = "12th Gen Intel(R) Core(TM) i7-12700K".into();
        i.cpu.max_mhz = Some(3600);
        i.gpus = vec![GpuInfo { name: "NVIDIA GeForce RTX 3060".into(), driver_version: "560.1".into(), ..Default::default() }];
        i.volumes = vec![Volume { mount: "C:\\".into(), total_bytes: 1000, free_bytes: 500, ..Default::default() }];
        i
    }
    fn run<'a>(s: &'a SessionSummary, inv: &'a Inventory, bg: &'a [BgProc]) -> Diagnosis {
        diagnose(&DiagInput { summary: s, inv, stability: None, lol: None, background: bg, game_on_hdd: None, active_power_plan_is_saver: Some(false) })
    }
    fn get<'a>(d: &'a Diagnosis, id: &str) -> &'a Hypothesis {
        d.hypotheses.iter().find(|h| h.id == id).unwrap()
    }

    #[test]
    fn healthy_session_blames_nothing_and_says_so() {
        let d = run(&base_summary(), &inv(), &[]);
        assert!(d.hypotheses.iter().all(|h| h.status != "supported"));
        assert!(d.verdict.contains("Nessuna causa è dimostrata"));
        assert_eq!(d.hypotheses.len(), 10, "tutte e 10 le cause sono valutate");
    }

    #[test]
    fn thermal_throttle_is_supported_only_with_evidence() {
        let mut s = base_summary();
        s.gpu_temp_max = Some(91.0);
        s.gpu_slowdown_c = Some(88.0);
        s.gpu_max_operating_c = Some(93.0);
        s.gpu_throttle = vec!["Limite termico".into()];
        s.drops = vec![Drop { start_s: 100, duration_s: 5, min_fps: 30.0, baseline_fps: 140.0, gpu_temp: Some(91.0), ..Default::default() }];
        let d = run(&s, &inv(), &[]);
        let t = get(&d, "temperatures");
        assert_eq!(t.status, "supported");
        assert!(t.evidence.iter().any(|e| e.contains("rallentamento termico")));
        assert!(!t.what_to_do.is_empty());
    }

    #[test]
    fn missing_sensors_make_temperature_unknown_not_fine() {
        let mut s = base_summary();
        s.cpu_temp_max = None;
        s.gpu_temp_max = None;
        let d = run(&s, &inv(), &[]);
        assert_eq!(get(&d, "temperatures").status, "unknown");
    }

    #[test]
    fn single_core_saturation_with_idle_gpu_points_to_cpu_not_gpu() {
        let mut s = base_summary();
        s.cpu_core_max_avg = 96.0;
        s.gpu_util_avg = Some(45.0);
        let d = run(&s, &inv(), &[]);
        assert_eq!(get(&d, "cpu_limit").status, "supported");
        assert_ne!(get(&d, "gpu_limit").status, "supported");
        assert!(d.verdict.contains("CPU"));
    }

    #[test]
    fn gpu_bound_is_not_presented_as_a_fault() {
        let mut s = base_summary();
        s.gpu_util_avg = Some(99.0);
        let d = run(&s, &inv(), &[]);
        let g = get(&d, "gpu_limit");
        assert_eq!(g.status, "supported");
        assert!(g.evidence.iter().any(|e| e.contains("non è un guasto")));
    }

    #[test]
    fn background_apps_are_blamed_only_when_cpu_is_actually_busy() {
        let bg = vec![
            BgProc { name: "Discord.exe".into(), label: "Comunicazione".into(), cpu_pct: 5.0, mem_mb: 600.0 },
            BgProc { name: "OneDrive.exe".into(), label: "Sincronizzazione".into(), cpu_pct: 4.0, mem_mb: 100.0 },
        ];
        let idle = run(&base_summary(), &inv(), &bg);
        assert_eq!(get(&idle, "background").status, "not_supported");
        let mut s = base_summary();
        s.cpu_avg = 82.0;
        let busy = run(&s, &inv(), &bg);
        assert_eq!(get(&busy, "background").status, "supported");
    }

    #[test]
    fn missing_fps_is_stated_in_the_verdict() {
        let mut s = base_summary();
        s.fps_available = false;
        s.avg_fps = None;
        let d = run(&s, &inv(), &[]);
        assert!(d.verdict.contains("Senza gli FPS misurati"));
    }

    #[test]
    fn riot_integrity_problems_and_logs_support_the_client_cause() {
        let mut l = LolReport { found: true, ..Default::default() };
        l.integrity.problems = vec!["Rotto.wad.client: file vuoto".into()];
        l.integrity.checked = 40;
        let d = diagnose(&DiagInput { summary: &base_summary(), inv: &inv(), stability: None, lol: Some(&l), background: &[], game_on_hdd: None, active_power_plan_is_saver: None });
        let r = get(&d, "riot_client");
        assert_eq!(r.status, "supported");
        assert!(r.what_to_do[0].contains("ultima risorsa"));
        let clean = LolReport { found: true, ..Default::default() };
        let d2 = diagnose(&DiagInput { summary: &base_summary(), inv: &inv(), stability: None, lol: Some(&clean), background: &[], game_on_hdd: None, active_power_plan_is_saver: None });
        assert_eq!(get(&d2, "riot_client").status, "not_supported");
        assert!(get(&d2, "riot_client").evidence.iter().any(|e| e.contains("non è completo")));
    }

    #[test]
    fn power_saver_plan_is_supported_as_cause() {
        let d = diagnose(&DiagInput { summary: &base_summary(), inv: &inv(), stability: None, lol: None, background: &[], game_on_hdd: None, active_power_plan_is_saver: Some(true) });
        assert_eq!(get(&d, "power").status, "supported");
    }
}
