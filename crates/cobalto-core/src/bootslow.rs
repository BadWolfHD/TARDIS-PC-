//! Cosa ha rallentato l'avvio di Windows, per nome, come lo segnala Windows stesso (sola lettura).
//!
//! Gli eventi 101 (programma), 102 (driver) e 103 (servizio) di Diagnostics-Performance dicono quale
//! componente ha impiegato più del normale e di quanto. Cobalto li raggruppa per file: nessuna stima.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "BootCulprit"))]
pub struct Culprit {
    /// Nome del file (es. `mssmbios` o `Programma.exe`).
    pub file: String,
    pub friendly: String,
    /// "app" | "driver" | "service"
    #[cfg_attr(test, ts(type = "\"app\" | \"driver\" | \"service\""))]
    pub kind: String,
    pub kind_label: String,
    pub times: u32,
    /// Tempo medio perso per segnalazione, in secondi, oltre il normale.
    pub avg_lost_s: f64,
    pub max_lost_s: f64,
    pub last_ms: i64,
}

#[derive(Serialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "BootSlowReport"))]
pub struct BootSlow {
    pub available: bool,
    pub reason: Option<String>,
    pub window_days: u32,
    pub reports: u32,
    pub culprits: Vec<Culprit>,
    pub summary: String,
    pub generated_ms: i64,
}

fn kind_of(id: u64) -> Option<(&'static str, &'static str)> {
    match id {
        101 => Some(("app", "Programma")),
        102 => Some(("driver", "Driver")),
        103 => Some(("service", "Servizio")),
        _ => None,
    }
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
    .filter(|x| x.is_finite() && *x >= 0.0)
}

pub fn parse(v: &Value, now_ms: i64) -> BootSlow {
    let window = v["days"].as_u64().unwrap_or(60).clamp(7, 180) as u32;
    if v["ok"].as_bool() == Some(false) {
        let why = v["error"].as_str().unwrap_or("registro non leggibile");
        return BootSlow {
            available: false,
            reason: Some(format!("Windows non ha dato il registro dei rallentamenti all'avvio ({why}). Può servire avviare Cobalto come amministratore.")),
            window_days: window,
            generated_ms: now_ms,
            ..Default::default()
        };
    }
    let items: Vec<&Value> = match &v["items"] {
        Value::Array(a) => a.iter().collect(),
        o @ Value::Object(_) => vec![o],
        _ => vec![],
    };
    // (file in minuscolo, tipo) → somme
    struct Acc {
        file: String,
        friendly: String,
        kind: &'static str,
        label: &'static str,
        times: u32,
        sum: f64,
        max: f64,
        last: i64,
    }
    let mut by: HashMap<(String, &'static str), Acc> = HashMap::new();
    let mut reports = 0u32;
    for it in items {
        let Some((kind, label)) = it["id"].as_u64().and_then(kind_of) else { continue };
        let file = it["file"].as_str().unwrap_or("").trim().to_string();
        if file.is_empty() {
            continue;
        }
        // Senza il tempo perso Windows non dice di quanto: non lo conto come rallentamento misurato.
        let Some(lost_ms) = num(&it["degr_ms"]) else { continue };
        reports += 1;
        let ts = it["ts"].as_i64().unwrap_or(0);
        let a = by.entry((file.to_lowercase(), kind)).or_insert_with(|| Acc { file: file.clone(), friendly: String::new(), kind, label, times: 0, sum: 0.0, max: 0.0, last: 0 });
        if a.friendly.is_empty() {
            a.friendly = it["name"].as_str().unwrap_or("").trim().to_string();
        }
        a.times += 1;
        a.sum += lost_ms;
        a.max = a.max.max(lost_ms);
        a.last = a.last.max(ts);
    }
    let mut culprits: Vec<Culprit> = by
        .into_values()
        .map(|a| Culprit {
            file: a.file,
            friendly: a.friendly,
            kind: a.kind.into(),
            kind_label: a.label.into(),
            times: a.times,
            avg_lost_s: a.sum / a.times as f64 / 1000.0,
            max_lost_s: a.max / 1000.0,
            last_ms: a.last,
        })
        .collect();
    // Prima chi fa perdere più tempo in totale (media × volte), poi per nome, così l'ordine è stabile.
    culprits.sort_by(|a, b| {
        (b.avg_lost_s * b.times as f64).partial_cmp(&(a.avg_lost_s * a.times as f64)).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.file.to_lowercase().cmp(&b.file.to_lowercase()))
    });
    culprits.truncate(12);
    let summary = match culprits.first() {
        None => format!("Negli ultimi {window} giorni Windows non ha segnalato nessun programma, driver o servizio che abbia rallentato l'avvio."),
        Some(c) => {
            let name = if c.friendly.is_empty() { c.file.clone() } else { format!("{} ({})", c.friendly, c.file) };
            format!(
                "{} segnalazioni negli ultimi {window} giorni. Quello che ha fatto perdere più tempo in totale è {name}: {} volte, in media {:.1} s oltre il normale.",
                reports, c.times, c.avg_lost_s
            )
        }
    };
    BootSlow { available: true, reason: None, window_days: window, reports, culprits, summary, generated_ms: now_ms }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn groups_by_file_and_orders_by_total_time_lost() {
        let v = json!({"ok": true, "days": 60, "items": [
            {"ts": 10, "id": 102, "file": "mssmbios", "name": "System Management BIOS Driver", "total_ms": 1027, "degr_ms": 1026},
            {"ts": 20, "id": 101, "file": "App.exe", "name": "App", "total_ms": 9000, "degr_ms": 4000},
            {"ts": 30, "id": 101, "file": "app.exe", "name": "", "total_ms": 7000, "degr_ms": 2000},
            {"ts": 40, "id": 103, "file": "eventlog", "name": "Event Logging Service", "total_ms": 1342, "degr_ms": 1074}
        ]});
        let r = parse(&v, 99);
        assert!(r.available);
        assert_eq!(r.reports, 4);
        assert_eq!(r.culprits.len(), 3, "App.exe e app.exe sono lo stesso file");
        let first = &r.culprits[0];
        assert_eq!(first.file, "App.exe");
        assert_eq!(first.times, 2);
        assert!((first.avg_lost_s - 3.0).abs() < 1e-9);
        assert!((first.max_lost_s - 4.0).abs() < 1e-9);
        assert_eq!(first.last_ms, 30);
        assert_eq!(first.kind_label, "Programma");
        assert!(r.summary.contains("App.exe"));
    }

    #[test]
    fn rows_without_a_measured_delay_or_a_name_are_not_counted() {
        let v = json!({"ok": true, "days": 60, "items": [
            {"ts": 1, "id": 101, "file": "x.exe", "degr_ms": null},
            {"ts": 2, "id": 101, "file": "", "degr_ms": 500},
            {"ts": 3, "id": 999, "file": "y.exe", "degr_ms": 500}
        ]});
        let r = parse(&v, 1);
        assert!(r.available);
        assert_eq!(r.reports, 0);
        assert!(r.culprits.is_empty());
        assert!(r.summary.contains("nessun programma"));
    }

    #[test]
    fn unreadable_log_is_not_presented_as_a_clean_boot() {
        let r = parse(&json!({"ok": false, "items": [], "error": "Accesso negato"}), 1);
        assert!(!r.available);
        assert!(r.reason.unwrap().contains("Accesso negato"));
        assert!(r.culprits.is_empty());
    }
}
