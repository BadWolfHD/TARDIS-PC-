//! Eventi di stabilità del registro di sistema (WHEA, errori disco, riavvii anomali, TDR video).
//! Sono prove concrete lasciate da Windows: valgono più di qualunque stima.

use crate::lenient::{li, lu};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct EventCount {
    #[serde(deserialize_with = "lu::deserialize")]
    pub count: Option<u64>,
    #[serde(deserialize_with = "li::deserialize")]
    pub last_ms: Option<i64>,
    pub sample: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct StabilityReport {
    pub scanned_ms: i64,
    pub days: u64,
    pub whea: Option<EventCount>,
    pub disk: Option<EventCount>,
    pub ntfs: Option<EventCount>,
    pub kernel_power: Option<EventCount>,
    pub bugcheck: Option<EventCount>,
    pub display_tdr: Option<EventCount>,
    /// Categorie che non si sono potute leggere, con il motivo.
    pub errors: Vec<(String, String)>,
}

impl StabilityReport {
    pub fn from_json(v: &Value, now_ms: i64) -> StabilityReport {
        let get = |k: &str| v.get(k).and_then(|x| serde_json::from_value::<EventCount>(x.clone()).ok());
        let mut errors = Vec::new();
        if let Some(Value::Object(m)) = v.get("errors") {
            for (k, e) in m {
                errors.push((k.clone(), e.as_str().unwrap_or("errore").to_string()));
            }
        }
        StabilityReport {
            scanned_ms: now_ms,
            days: v.get("days").and_then(|d| d.as_u64()).unwrap_or(30),
            whea: get("whea"),
            disk: get("disk"),
            ntfs: get("ntfs"),
            kernel_power: get("kernel_power"),
            bugcheck: get("bugcheck"),
            display_tdr: get("display_tdr"),
            errors,
        }
    }
}

pub fn count(e: &Option<EventCount>) -> Option<u64> {
    e.as_ref().and_then(|x| x.count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_counts_and_keeps_unreadable_as_none() {
        let v: Value =
            serde_json::from_str(r#"{"days":30,"whea":{"count":2,"last_ms":1700000000000,"sample":"Errore hardware corretto"},"disk":{"count":0},"errors":{"bugcheck":"Accesso negato"}}"#).unwrap();
        let r = StabilityReport::from_json(&v, 5);
        assert_eq!(count(&r.whea), Some(2));
        assert_eq!(count(&r.disk), Some(0));
        assert_eq!(count(&r.bugcheck), None, "non letto ≠ zero");
        assert_eq!(r.errors.len(), 1);
    }
}
