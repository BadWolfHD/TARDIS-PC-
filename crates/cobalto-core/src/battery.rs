//! Batteria dei portatili: capacità attuale contro capacità di progetto, e cicli di carica, come li dichiara Windows.
//! Sola lettura. Cobalto non cambia la soglia di carica (non si può fare in modo uguale per tutti i produttori):
//! se la batteria è consumata lo dice e spiega cosa aiuta.

use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct BatteryInfo {
    pub present: bool,
    pub name: String,
    pub design_mwh: Option<u64>,
    pub full_mwh: Option<u64>,
    pub cycles: Option<u32>,
    pub charge_pct: Option<f64>,
    /// Capacità attuale in percentuale di quella di progetto (al massimo 100).
    pub health_pct: Option<f64>,
    /// Perché la salute non si può calcolare (valori mancanti o incoerenti).
    pub note: Option<String>,
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
    .filter(|x| x.is_finite() && *x > 0.0)
}

pub fn parse(v: &Value) -> BatteryInfo {
    let present = v["present"].as_bool().unwrap_or(false);
    if !present {
        return BatteryInfo::default();
    }
    let design = num(&v["design_mwh"]).map(|x| x as u64);
    let full = num(&v["full_mwh"]).map(|x| x as u64);
    let cycles = num(&v["cycles"]).map(|x| x as u32);
    let (health, note) = match (design, full) {
        (Some(d), Some(f)) => {
            let pct = f as f64 * 100.0 / d as f64;
            if pct > 115.0 {
                (None, Some("Windows ha dato valori incoerenti (la capacità attuale supera molto quella di progetto): non calcolo la salute.".to_string()))
            } else {
                (Some(pct.min(100.0)), None)
            }
        }
        _ => (None, Some("Windows non dichiara la capacità di progetto o quella attuale di questa batteria.".to_string())),
    };
    BatteryInfo { present, name: v["name"].as_str().unwrap_or("").to_string(), design_mwh: design, full_mwh: full, cycles, charge_pct: num(&v["charge_pct"]), health_pct: health, note }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn health_is_capacity_over_design() {
        let b = parse(&json!({"present": true, "name": "BAT0", "design_mwh": 50000, "full_mwh": 41000, "cycles": 212, "charge_pct": 80}));
        assert_eq!(b.health_pct.map(|h| h.round()), Some(82.0));
        assert_eq!(b.cycles, Some(212));
        assert!(b.note.is_none());
    }

    #[test]
    fn missing_or_incoherent_values_give_no_health() {
        let b = parse(&json!({"present": true, "design_mwh": 0, "full_mwh": 41000}));
        assert!(b.health_pct.is_none() && b.note.is_some());
        let b = parse(&json!({"present": true, "design_mwh": 10000, "full_mwh": 90000}));
        assert!(b.health_pct.is_none(), "valori impossibili non diventano un voto");
    }

    #[test]
    fn a_new_battery_slightly_above_design_is_capped_at_100() {
        let b = parse(&json!({"present": true, "design_mwh": "50000", "full_mwh": "51500"}));
        assert_eq!(b.health_pct, Some(100.0));
    }

    #[test]
    fn no_battery_is_not_an_error() {
        let b = parse(&json!({"present": false}));
        assert!(!b.present && b.health_pct.is_none() && b.note.is_none());
        assert_eq!(parse(&json!({})), BatteryInfo::default());
    }
}
