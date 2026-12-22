//! Punto di ripristino di Windows (Protezione sistema), da creare prima di modifiche o pulizie profonde.
//!
//! Limiti reali di Windows, dichiarati all'utente: serve l'amministratore, la «Protezione sistema» deve essere
//! attiva sul disco di Windows e, per impostazione predefinita, Windows ne crea al massimo uno ogni 24 ore.

use crate::ps::{scripts, Runner};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RestoreStatus {
    pub readable: bool,
    pub last_ms: Option<i64>,
    pub last_desc: String,
    pub count: Option<u64>,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RestoreOutcome {
    /// `true` se è stato creato un punto nuovo.
    pub created: bool,
    /// `true` se Windows ha rifiutato perché ne esiste uno recente (limite di 24 ore): la protezione c'è comunque.
    pub already_recent: bool,
    pub last_ms: Option<i64>,
    pub message: String,
}

fn last(v: &Value) -> (Option<i64>, String, Option<u64>) {
    let l = &v["last"];
    (l["ms"].as_i64(), l["desc"].as_str().unwrap_or("").to_string(), l["count"].as_u64())
}

pub fn status(runner: &dyn Runner) -> Result<RestoreStatus> {
    if !runner.available() {
        bail!("I punti di ripristino sono disponibili solo su Windows.");
    }
    let v = runner.run_json(&scripts::ACT_RESTOREPOINT, Some(&json!({ "mode": "status" })), Duration::from_secs(60))?;
    if v["readable"].as_bool() != Some(true) {
        return Ok(RestoreStatus { readable: false, error: v["error"].as_str().map(String::from), ..Default::default() });
    }
    let (ms, desc, count) = last(&v);
    Ok(RestoreStatus { readable: true, last_ms: ms, last_desc: desc, count: count.or(Some(0)), error: None })
}

/// Descrizione sicura (solo lettere, cifre, spazi e pochi segni), al massimo 64 caratteri.
pub fn description(reason: &str) -> String {
    let clean: String = reason.chars().map(|c| if c.is_ascii_alphanumeric() || c == ' ' || c == '-' { c } else { ' ' }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let d = if clean.is_empty() { "Cobalto".to_string() } else { format!("Cobalto - {clean}") };
    d.chars().take(64).collect()
}

pub fn create(runner: &dyn Runner, is_admin: bool, reason: &str) -> Result<RestoreOutcome> {
    if !runner.available() {
        bail!("I punti di ripristino sono disponibili solo su Windows.");
    }
    if !is_admin {
        bail!("Per creare un punto di ripristino serve avviare Cobalto come amministratore (Impostazioni → Sensori → Riavvia come amministratore).");
    }
    let v = runner.run_json(&scripts::ACT_RESTOREPOINT, Some(&json!({ "mode": "create", "description": description(reason) })), Duration::from_secs(180))?;
    let (ms, _, _) = last(&v);
    if v["created"].as_bool() == Some(true) {
        return Ok(RestoreOutcome { created: true, already_recent: false, last_ms: ms, message: "Punto di ripristino creato.".into() });
    }
    if v["throttled"].as_bool() == Some(true) {
        return Ok(RestoreOutcome {
            created: false,
            already_recent: true,
            last_ms: ms,
            message: "Windows crea al massimo un punto di ripristino ogni 24 ore: ne esiste già uno recente, quindi la protezione c'è.".into(),
        });
    }
    let why = v["error"].as_str().unwrap_or("motivo non indicato da Windows");
    bail!("Punto di ripristino non creato: {why}. Controlla che «Protezione sistema» sia attiva sul disco di Windows (Pannello di controllo → Ripristino → Configura ripristino configurazione di sistema).")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ps::Script;

    struct Fake(Value, bool);
    impl Runner for Fake {
        fn available(&self) -> bool {
            self.1
        }
        fn run_json(&self, _s: &Script, _p: Option<&Value>, _t: Duration) -> Result<Value> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn description_is_sanitized_and_short() {
        assert_eq!(description("Pulizia; rm -rf /"), "Cobalto - Pulizia rm -rf");
        assert_eq!(description(""), "Cobalto");
        assert!(description(&"x".repeat(300)).len() <= 64);
    }

    #[test]
    fn create_distinguishes_created_throttled_and_failure() {
        let ok = Fake(json!({"created": true, "last": {"ms": 5, "seq": 9}}), true);
        let o = create(&ok, true, "prova").unwrap();
        assert!(o.created && o.last_ms == Some(5));
        let th = Fake(json!({"created": false, "throttled": true, "last": {"ms": 7}}), true);
        let o = create(&th, true, "prova").unwrap();
        assert!(!o.created && o.already_recent && o.last_ms == Some(7));
        let bad = Fake(json!({"created": false, "error": "Protezione sistema disattivata"}), true);
        let e = create(&bad, true, "prova").unwrap_err().to_string();
        assert!(e.contains("Protezione sistema disattivata") && e.contains("non creato"));
        assert!(create(&ok, false, "prova").is_err(), "senza amministratore non si prova nemmeno");
        assert!(create(&Fake(json!({}), false), true, "prova").is_err());
    }

    #[test]
    fn status_reads_last_point_or_reports_unreadable() {
        let s = status(&Fake(json!({"readable": true, "last": {"ms": 11, "desc": "Cobalto - x", "count": 3}}), true)).unwrap();
        assert!(s.readable && s.last_ms == Some(11) && s.count == Some(3));
        let s = status(&Fake(json!({"readable": true, "last": null}), true)).unwrap();
        assert!(s.readable && s.last_ms.is_none() && s.count == Some(0));
        let s = status(&Fake(json!({"readable": false, "error": "Accesso negato"}), true)).unwrap();
        assert!(!s.readable && s.error.as_deref() == Some("Accesso negato"));
    }
}
