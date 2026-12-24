//! Cronologia della stabilità di Windows, come la tiene il Monitor affidabilità (sola lettura).
//!
//! Cobalto non calcola nessun indice proprio: legge l'indice 1–10 e gli eventi che Windows stesso
//! registra, li raggruppa per giorno e mette fianco a fianco guasti e installazioni. Una
//! coincidenza nello stesso giorno non prova un legame: è soltanto il primo posto dove guardare.

use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Che tipo di evento è, in base alla fonte che lo ha scritto. Le fonti non note finiscono in `Altro`.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ReliabilityKind"))]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Un programma si è chiuso da solo o si è bloccato.
    App,
    /// Windows stesso: blocco con schermata blu, spegnimento anomalo, riavvio imprevisto.
    Windows,
    /// Installazione o aggiornamento di un programma o di Windows.
    Install,
    Altro,
}

pub fn classify(source: &str, id: u32) -> Kind {
    let s = source.trim().to_lowercase();
    match s.as_str() {
        "application error" | "application hang" => Kind::App,
        "bugcheck" | "microsoft-windows-wer-systemerrorreporting" => Kind::Windows,
        "microsoft-windows-kernel-power" if id == 41 => Kind::Windows,
        "eventlog" if id == 6008 => Kind::Windows,
        "msiinstaller" | "microsoft-windows-windowsupdateclient" | "microsoft-windows-servicing" => Kind::Install,
        _ => Kind::Altro,
    }
}

#[derive(Serialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ReliabilityDay"))]
pub struct Day {
    /// Giorno locale, «AAAA-MM-GG».
    pub date: String,
    pub ts: i64,
    /// Indice di stabilità di Windows alla fine del giorno (1–10). `None` = Windows non l'ha misurato quel giorno.
    pub index: Option<f64>,
    pub app: u32,
    pub windows: u32,
    pub installs: u32,
}

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ReliabilityEvent"))]
pub struct Event {
    pub ts: i64,
    pub date: String,
    pub kind: Kind,
    pub source: String,
    pub product: String,
    pub summary: String,
}

#[derive(Serialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ReliabilityReport"))]
pub struct Report {
    pub available: bool,
    /// Perché non ci sono dati (solo se `available` è falso).
    pub reason: Option<String>,
    pub window_days: u32,
    pub days: Vec<Day>,
    /// Guasti e installazioni, dal più recente (al massimo 80).
    pub events: Vec<Event>,
    pub latest_index: Option<f64>,
    pub lowest_index: Option<f64>,
    pub lowest_date: Option<String>,
    pub days_with_app_failures: u32,
    pub days_with_windows_failures: u32,
    /// Giorni in cui sono capitati sia un guasto sia un'installazione (al massimo 5, i più recenti).
    pub coincidences: Vec<String>,
    pub summary: String,
    pub generated_ms: i64,
}

fn idx(v: &Value) -> Option<f64> {
    let x = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    }?;
    // Windows scrive 0 quando non ha misurato nulla: non è un indice, è un buco.
    (x.is_finite() && x > 0.0 && x <= 10.0).then_some(x)
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}

fn rows(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(a) => a.iter().collect(),
        o @ Value::Object(_) => vec![o],
        _ => vec![],
    }
}

fn valid_day(d: &str) -> bool {
    d.len() == 10 && d.chars().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() })
}

pub fn unavailable(reason: &str, now_ms: i64) -> Report {
    Report { available: false, reason: Some(reason.to_string()), generated_ms: now_ms, ..Default::default() }
}

pub fn parse(v: &Value, now_ms: i64) -> Report {
    let window = v["days"].as_u64().unwrap_or(30).clamp(7, 90) as u32;
    let mut by: BTreeMap<String, Day> = BTreeMap::new();
    let mut last_metric_ts: BTreeMap<String, i64> = BTreeMap::new();
    for m in rows(&v["metrics"]) {
        let day = text(&m["day"]);
        if !valid_day(&day) {
            continue;
        }
        let ts = m["ts"].as_i64().unwrap_or(0);
        let d = by.entry(day.clone()).or_insert_with(|| Day { date: day.clone(), ts, ..Default::default() });
        d.ts = d.ts.max(ts);
        // Per ogni giorno vale l'ultima misura: è lo stato a fine giornata, come nel grafico di Windows.
        if let Some(i) = idx(&m["idx"]) {
            if ts >= *last_metric_ts.get(&day).unwrap_or(&i64::MIN) {
                d.index = Some(i);
                last_metric_ts.insert(day, ts);
            }
        }
    }
    let mut events: Vec<Event> = Vec::new();
    for e in rows(&v["events"]) {
        let day = text(&e["day"]);
        if !valid_day(&day) {
            continue;
        }
        let ts = e["ts"].as_i64().unwrap_or(0);
        let source = text(&e["source"]);
        let kind = classify(&source, e["id"].as_u64().unwrap_or(0) as u32);
        let d = by.entry(day.clone()).or_insert_with(|| Day { date: day.clone(), ts, ..Default::default() });
        d.ts = d.ts.max(ts);
        match kind {
            Kind::App => d.app += 1,
            Kind::Windows => d.windows += 1,
            Kind::Install => d.installs += 1,
            Kind::Altro => continue,
        }
        events.push(Event { ts, date: day, kind, source, product: text(&e["product"]), summary: text(&e["msg"]) });
    }
    events.sort_by_key(|e| std::cmp::Reverse(e.ts));
    events.truncate(80);
    let days: Vec<Day> = by.into_values().collect();

    if days.is_empty() {
        let why = text(&v["error"]);
        let reason = if why.is_empty() {
            "Windows non ha registrato nulla in questo periodo. Il Monitor affidabilità può essere spento oppure il PC è appena stato installato: nessun dato, nessun giudizio.".to_string()
        } else {
            format!("Windows non ha dato la cronologia di stabilità ({why}). Su alcuni PC il Monitor affidabilità è disattivato da un criterio di sistema.")
        };
        return Report { window_days: window, ..unavailable(&reason, now_ms) };
    }

    let latest_index = days.iter().rev().find_map(|d| d.index);
    let low = days.iter().filter_map(|d| d.index.map(|i| (i, d.date.clone()))).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let days_with_app_failures = days.iter().filter(|d| d.app > 0).count() as u32;
    let days_with_windows_failures = days.iter().filter(|d| d.windows > 0).count() as u32;
    let mut coincidences: Vec<String> = days.iter().filter(|d| d.installs > 0 && d.app + d.windows > 0).map(|d| d.date.clone()).collect();
    coincidences.reverse();
    coincidences.truncate(5);

    let summary = if days_with_app_failures + days_with_windows_failures == 0 {
        format!("Negli ultimi {window} giorni Windows non ha registrato programmi chiusi da soli né problemi di sistema.")
    } else {
        let mut parts = Vec::new();
        if days_with_windows_failures > 0 {
            parts.push(format!("{days_with_windows_failures} giorni con problemi di Windows (blocchi o spegnimenti anomali)"));
        }
        if days_with_app_failures > 0 {
            parts.push(format!("{days_with_app_failures} giorni con programmi chiusi o bloccati"));
        }
        format!("Negli ultimi {window} giorni: {}.", parts.join(" e "))
    };
    Report {
        available: true,
        reason: None,
        window_days: window,
        days,
        events,
        latest_index,
        lowest_index: low.as_ref().map(|x| x.0),
        lowest_date: low.map(|x| x.1),
        days_with_app_failures,
        days_with_windows_failures,
        coincidences,
        summary,
        generated_ms: now_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sources_are_classified_conservatively() {
        assert_eq!(classify("Application Error", 1000), Kind::App);
        assert_eq!(classify("application hang", 1002), Kind::App);
        assert_eq!(classify("Microsoft-Windows-Kernel-Power", 41), Kind::Windows);
        assert_eq!(classify("Microsoft-Windows-Kernel-Power", 105), Kind::Altro, "solo l'evento 41 è un guasto");
        assert_eq!(classify("EventLog", 6008), Kind::Windows);
        assert_eq!(classify("EventLog", 6005), Kind::Altro);
        assert_eq!(classify("MsiInstaller", 11707), Kind::Install);
        assert_eq!(classify("Qualcosa di sconosciuto", 1), Kind::Altro, "una fonte non nota non diventa un guasto");
    }

    #[test]
    fn days_merge_metrics_and_events_and_keep_the_last_index_of_the_day() {
        let v = json!({
            "days": 30,
            "metrics": [
                {"day": "2026-12-18", "ts": 100, "idx": 9.0},
                {"day": "2026-12-18", "ts": 300, "idx": 7.5},
                {"day": "2026-12-18", "ts": 200, "idx": 8.0},
                {"day": "2026-12-19", "ts": 400, "idx": 0}
            ],
            "events": [
                {"day": "2026-12-18", "ts": 250, "source": "Application Error", "id": 1000, "product": "gioco.exe", "msg": "chiuso"},
                {"day": "2026-12-18", "ts": 260, "source": "MsiInstaller", "id": 11707, "product": "Programma", "msg": "installato"},
                {"day": "2026-12-19", "ts": 410, "source": "Altro", "id": 1, "product": "", "msg": ""}
            ]
        });
        let r = parse(&v, 1000);
        assert!(r.available);
        assert_eq!(r.days.len(), 2);
        let d18 = &r.days[0];
        assert_eq!(d18.index, Some(7.5), "vale l'ultima misura del giorno, non la media né la prima");
        assert_eq!((d18.app, d18.installs, d18.windows), (1, 1, 0));
        assert_eq!(r.days[1].index, None, "0 non è un indice: è un buco");
        assert_eq!(r.events.len(), 2, "le fonti sconosciute non finiscono nell'elenco");
        assert_eq!(r.coincidences, vec!["2026-12-18".to_string()]);
        assert_eq!(r.lowest_index, Some(7.5));
        assert_eq!(r.lowest_date.as_deref(), Some("2026-12-18"));
    }

    #[test]
    fn empty_answer_says_why_instead_of_inventing_a_calm_history() {
        let r = parse(&json!({"days": 30, "metrics": [], "events": [], "error": ""}), 5);
        assert!(!r.available);
        assert!(r.reason.unwrap().contains("nessun giudizio"));
        let r = parse(&json!({"days": 30, "metrics": [], "events": [], "error": "Non disponibile"}), 5);
        assert!(r.reason.unwrap().contains("Non disponibile"));
    }

    #[test]
    fn a_quiet_period_is_reported_as_quiet_only_when_windows_gave_data() {
        let v = json!({"days": 30, "metrics": [{"day": "2026-12-01", "ts": 1, "idx": 10.0}], "events": []});
        let r = parse(&v, 9);
        assert!(r.available);
        assert!(r.summary.contains("non ha registrato"));
        assert_eq!(r.latest_index, Some(10.0));
    }

    #[test]
    fn malformed_rows_are_skipped_not_fatal() {
        let v = json!({"days": 500, "metrics": [{"day": "ieri", "ts": 1, "idx": 5}, "x", {"day": "2026-12-02", "ts": 2, "idx": "6,5"}], "events": [{"source": "Application Error"}]});
        let r = parse(&v, 9);
        assert_eq!(r.window_days, 90, "la finestra è limitata a 90 giorni");
        assert_eq!(r.days.len(), 1);
        assert_eq!(r.days[0].index, Some(6.5));
    }
}
