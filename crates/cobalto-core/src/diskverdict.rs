//! Verdetto a colori per ogni disco, in una frase. Usa solo ciò che il disco dichiara a Windows
//! (stato di salute, usura, temperatura, contatori di errori) e le stesse soglie del punteggio di salute.
//! Non stima quanto resta da vivere al disco: nessuno può farlo con questi dati.

use crate::health::Thresholds;
use crate::model::PhysicalDisk;
use crate::thermal::{self, TempState};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DiskVerdict {
    pub number: String,
    pub name: String,
    /// "ok" | "warn" | "crit" | "unknown"
    #[cfg_attr(test, ts(type = "\"ok\" | \"warn\" | \"crit\" | \"unknown\""))]
    pub level: String,
    /// Una frase, in italiano semplice.
    pub sentence: String,
    /// Le misure che hanno deciso il colore (vuote se "ok" o "unknown").
    pub reasons: Vec<String>,
    /// Cosa il disco non ha comunicato: non è un problema, ma è giusto dirlo.
    pub not_reported: Vec<String>,
}

pub fn verdict(d: &PhysicalDisk, t: &Thresholds) -> DiskVerdict {
    let mut crit: Vec<String> = Vec::new();
    let mut warn: Vec<String> = Vec::new();
    let mut known = 0usize;
    let mut missing: Vec<String> = Vec::new();

    let h = d.health.trim();
    if h.is_empty() {
        missing.push("stato di salute".into());
    } else {
        known += 1;
        if !h.eq_ignore_ascii_case("healthy") {
            crit.push(format!("Windows segnala lo stato «{h}»"));
        }
    }
    match d.wear {
        None => missing.push("usura".into()),
        Some(w) => {
            known += 1;
            if w >= t.ssd_wear_crit_pct {
                crit.push(format!("usura dichiarata dal disco {w:.0}%"));
            } else if w >= t.ssd_wear_warn_pct {
                warn.push(format!("usura dichiarata dal disco {w:.0}%"));
            }
        }
    }
    match d.temp.filter(|x| *x > 0.0 && *x < 120.0) {
        None => missing.push("temperatura".into()),
        Some(temp) => {
            known += 1;
            let p = thermal::disk_profile(&d.media, &d.bus, d.temp_max);
            match p.bands.classify(temp) {
                TempState::Critical => crit.push(format!("{temp:.0} °C, vicino al limite")),
                TempState::High => warn.push(format!("{temp:.0} °C, alta per questo tipo di disco")),
                _ => {}
            }
        }
    }
    if d.read_err.is_none() && d.write_err.is_none() {
        missing.push("errori di lettura e scrittura".into());
    } else {
        known += 1;
        let (r, w) = (d.read_err.unwrap_or(0), d.write_err.unwrap_or(0));
        if r > 0 || w > 0 {
            warn.push(format!("{r} errori di lettura e {w} di scrittura contati dal disco (alcuni possono essere già stati corretti)"));
        }
    }

    let (level, sentence, reasons) = if !crit.is_empty() {
        ("crit", "Questo disco mostra un segnale serio: fai subito una copia dei dati importanti.".to_string(), [crit, warn].concat())
    } else if !warn.is_empty() {
        ("warn", "Il disco funziona, ma conviene tenere d'occhio un valore e avere una copia aggiornata dei dati.".to_string(), warn)
    } else if known == 0 {
        ("unknown", "Windows non dà dati di salute per questo disco, quindi Cobalto non può giudicarlo.".to_string(), vec![])
    } else {
        ("ok", "Nei dati che il disco comunica non c'è nulla che preoccupi.".to_string(), vec![])
    };
    DiskVerdict { number: d.number.clone(), name: d.name.clone(), level: level.into(), sentence, reasons, not_reported: if level == "unknown" { vec![] } else { missing } }
}

pub fn verdicts(disks: &[PhysicalDisk], t: &Thresholds) -> Vec<DiskVerdict> {
    disks.iter().map(|d| verdict(d, t)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk() -> PhysicalDisk {
        PhysicalDisk {
            number: "0".into(),
            name: "SSD".into(),
            media: "SSD".into(),
            health: "Healthy".into(),
            temp: Some(40.0),
            wear: Some(5.0),
            read_err: Some(0),
            write_err: Some(0),
            ..Default::default()
        }
    }

    #[test]
    fn a_clean_disk_is_ok_and_says_nothing_alarming() {
        let v = verdict(&disk(), &Thresholds::default());
        assert_eq!(v.level, "ok");
        assert!(v.reasons.is_empty() && v.not_reported.is_empty());
    }

    #[test]
    fn unhealthy_or_worn_out_disks_are_critical_and_say_why() {
        let mut d = disk();
        d.health = "Unhealthy".into();
        let v = verdict(&d, &Thresholds::default());
        assert_eq!(v.level, "crit");
        assert!(v.reasons[0].contains("Unhealthy"));
        let mut d = disk();
        d.wear = Some(96.0);
        assert_eq!(verdict(&d, &Thresholds::default()).level, "crit");
        d.wear = Some(85.0);
        assert_eq!(verdict(&d, &Thresholds::default()).level, "warn");
    }

    #[test]
    fn error_counters_warn_but_never_become_a_failure_prediction() {
        let mut d = disk();
        d.read_err = Some(3);
        let v = verdict(&d, &Thresholds::default());
        assert_eq!(v.level, "warn");
        assert!(!v.sentence.to_lowercase().contains("mesi") && !v.sentence.to_lowercase().contains("anni"), "nessuna stima di durata");
    }

    #[test]
    fn a_disk_that_reports_nothing_is_unknown_not_ok() {
        let d = PhysicalDisk { number: "1".into(), name: "?".into(), ..Default::default() };
        let v = verdict(&d, &Thresholds::default());
        assert_eq!(v.level, "unknown");
    }

    #[test]
    fn missing_wear_is_declared_not_invented() {
        let mut d = disk();
        d.wear = None;
        let v = verdict(&d, &Thresholds::default());
        assert_eq!(v.level, "ok");
        assert_eq!(v.not_reported, vec!["usura".to_string()]);
    }
}
