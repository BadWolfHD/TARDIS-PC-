//! Controlli di integrità di Windows, in sola lettura: immagine di Windows (DISM), file di sistema (SFC) ed errori del disco.
//!
//! Regole (coperte da test):
//! * i controlli non cambiano nulla; le riparazioni sono operazioni a parte, con conferma, e solo se il controllo
//!   corrispondente ha trovato un problema;
//! * l'esito viene dedotto solo da risposte che non dipendono dalla lingua (stato dell'immagine, codici di uscita);
//!   il testo di Windows (sfc, chkdsk) è localizzato e viene mostrato com'è, senza interpretarlo;
//! * per sfc un codice diverso da 0 non è «guasto»: può voler dire anche «riavvio in attesa». Per questo diciamo
//!   «da leggere» e non «danneggiato».

use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Copy, Debug)]
pub struct Op {
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    pub how_long: &'static str,
    pub timeout_secs: u64,
    pub repair: bool,
}

pub const OPS: [Op; 5] = [
    Op {
        id: "image_check",
        title: "Immagine di Windows: controllo rapido",
        blurb: "Chiede a Windows se i suoi componenti risultano già segnati come danneggiati.",
        how_long: "meno di un minuto",
        timeout_secs: 300,
        repair: false,
    },
    Op {
        id: "image_scan",
        title: "Immagine di Windows: controllo completo",
        blurb: "Windows rilegge i propri componenti e cerca danni veri.",
        how_long: "da 5 a 15 minuti",
        timeout_secs: 2400,
        repair: false,
    },
    Op { id: "sfc", title: "File di sistema (SFC)", blurb: "Windows confronta i suoi file con le copie originali. Non cambia nulla.", how_long: "da 5 a 20 minuti", timeout_secs: 3600, repair: false },
    Op { id: "disk", title: "Errori del disco di Windows", blurb: "Controllo del file system in sola lettura, senza correggere.", how_long: "da 1 a 10 minuti", timeout_secs: 3600, repair: false },
    Op {
        id: "image_repair",
        title: "Ripara l'immagine di Windows",
        blurb: "Windows sostituisce i componenti danneggiati con copie buone, scaricate da Windows Update.",
        how_long: "da 10 a 30 minuti",
        timeout_secs: 3600,
        repair: true,
    },
];
pub const SFC_REPAIR: Op = Op {
    id: "sfc_repair",
    title: "Ripara i file di sistema",
    blurb: "Windows sostituisce i file di sistema danneggiati con le copie originali.",
    how_long: "da 10 a 30 minuti",
    timeout_secs: 3600,
    repair: true,
};

pub fn op(id: &str) -> Option<Op> {
    OPS.iter().copied().chain(std::iter::once(SFC_REPAIR)).find(|o| o.id == id)
}

/// Un controllo (non una riparazione) che deve aver trovato un problema perché la riparazione sia consentita.
pub fn check_for_repair(repair_id: &str) -> Option<&'static [&'static str]> {
    match repair_id {
        "image_repair" => Some(&["image_check", "image_scan"]),
        "sfc_repair" => Some(&["sfc"]),
        _ => None,
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "IntegrityOutcome"))]
pub struct Outcome {
    pub op: String,
    /// "ok" | "problem" | "unknown" (da leggere) | "need_admin" | "error"
    #[cfg_attr(test, ts(type = "\"ok\" | \"problem\" | \"unknown\" | \"need_admin\" | \"error\""))]
    pub state: String,
    pub headline: String,
    /// Cosa fare adesso, in italiano semplice.
    pub advice: Option<String>,
    /// Testo di Windows, com'è (può essere in un'altra lingua o vuoto).
    pub windows_text: String,
    pub code: Option<i64>,
    /// Si può proporre la riparazione corrispondente.
    pub repair: Option<String>,
}

fn clean(t: &str) -> String {
    let t: String = t.chars().filter(|c| *c != '\0' && *c != '\r').collect();
    let t = t.trim().to_string();
    if t.chars().count() > 3000 {
        let cut: String = t.chars().take(3000).collect();
        format!("{cut}…")
    } else {
        t
    }
}

pub fn interpret(op_id: &str, v: &Value) -> Outcome {
    let text = clean(v["text"].as_str().unwrap_or(""));
    let code = v["code"].as_i64();
    let mut o = Outcome { op: op_id.to_string(), state: "unknown".into(), headline: String::new(), advice: None, windows_text: text, code, repair: None };
    if v["need_admin"].as_bool().unwrap_or(false) {
        o.state = "need_admin".into();
        o.headline = "Serve l'avvio come amministratore.".into();
        o.advice = Some("Windows permette questo controllo solo agli amministratori: riavvia Cobalto come amministratore e riprova.".into());
        return o;
    }
    match op_id {
        "image_check" | "image_scan" => match v["image_state"].as_str().unwrap_or("") {
            "Healthy" => {
                o.state = "ok".into();
                o.headline = "Windows non ha trovato componenti danneggiati.".into();
            }
            "Repairable" => {
                o.state = "problem".into();
                o.headline = "Windows ha trovato componenti danneggiati che sa riparare.".into();
                o.advice = Some("Puoi chiedere a Windows di ripararli (serve internet: li scarica da Windows Update). Prima, se puoi, crea un punto di ripristino.".into());
                o.repair = Some("image_repair".into());
            }
            "NonRepairable" => {
                o.state = "problem".into();
                o.headline = "Windows ha trovato danni che non riesce a riparare da solo.".into();
                o.advice =
                    Some("Una riparazione automatica non basta: serve una «reinstallazione che mantiene i file» di Windows o l'aiuto di un tecnico. Fai prima una copia dei dati importanti.".into());
            }
            _ => {
                o.headline = "Windows non ha dato un esito chiaro.".into();
            }
        },
        "sfc" | "sfc_repair" => match code {
            Some(0) => {
                o.state = "ok".into();
                o.headline = if op_id == "sfc" { "Windows ha finito il controllo e non ha segnalato problemi." } else { "Windows ha finito e non ha segnalato problemi." }.into();
            }
            Some(c) => {
                o.headline = format!("Windows ha risposto con il codice {c}: leggi il suo messaggio qui sotto.");
                o.advice = Some("Il codice da solo non dice se i file sono danneggiati (può anche voler dire che serve un riavvio). Il messaggio di Windows lo spiega.".into());
                if op_id == "sfc" {
                    o.repair = Some("sfc_repair".into());
                }
            }
            None => o.headline = "Windows non ha dato un esito.".into(),
        },
        "disk" => match code {
            Some(0) => {
                o.state = "ok".into();
                o.headline = "Nessun errore trovato nel file system del disco di Windows.".into();
            }
            Some(3) => {
                o.state = "problem".into();
                o.headline = "Windows ha segnalato errori nel file system, oppure non ha potuto controllarlo.".into();
                o.advice = Some("Fai subito una copia dei dati importanti. La correzione la fa Windows al prossimo avvio, dal «Prompt dei comandi» come amministratore con «chkdsk C: /f»: Cobalto non la lancia da solo.".into());
            }
            Some(c) => o.headline = format!("Windows ha risposto con il codice {c}: leggi il suo messaggio qui sotto."),
            None => o.headline = "Windows non ha dato un esito.".into(),
        },
        "image_repair" => match v["image_state"].as_str().unwrap_or("") {
            "Healthy" => {
                o.state = "ok".into();
                o.headline = "Windows ha riparato i componenti: ora risultano a posto.".into();
            }
            "" => o.headline = "Windows non ha dato un esito chiaro: ripeti il controllo.".into(),
            _ => {
                o.state = "problem".into();
                o.headline = "Dopo la riparazione Windows segnala ancora danni.".into();
                o.advice = Some("Riavvia il PC e ripeti il controllo completo. Se resta così, serve una reinstallazione che mantiene i file o un tecnico.".into());
            }
        },
        _ => {
            o.headline = "Controllo non riconosciuto.".into();
            o.state = "error".into();
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn image_state_does_not_depend_on_language() {
        assert_eq!(interpret("image_check", &json!({"image_state": "Healthy"})).state, "ok");
        let r = interpret("image_scan", &json!({"image_state": "Repairable"}));
        assert_eq!(r.state, "problem");
        assert_eq!(r.repair.as_deref(), Some("image_repair"));
        let n = interpret("image_scan", &json!({"image_state": "NonRepairable"}));
        assert_eq!(n.state, "problem");
        assert!(n.repair.is_none(), "se Windows non può ripararla, Cobalto non offre un pulsante che non servirebbe");
        assert_eq!(interpret("image_check", &json!({})).state, "unknown");
    }

    #[test]
    fn sfc_non_zero_is_to_be_read_not_declared_broken() {
        let ok = interpret("sfc", &json!({"code": 0, "text": "ok"}));
        assert_eq!(ok.state, "ok");
        assert!(ok.repair.is_none());
        let r = interpret("sfc", &json!({"code": 1, "text": "Windows Resource Protection…"}));
        assert_eq!(r.state, "unknown", "il codice 1 non basta per dire «danneggiato»");
        assert!(r.headline.contains("codice 1"));
        assert_eq!(r.repair.as_deref(), Some("sfc_repair"));
        assert!(r.windows_text.contains("Resource"));
    }

    #[test]
    fn disk_check_exit_codes() {
        assert_eq!(interpret("disk", &json!({"code": 0})).state, "ok");
        let p = interpret("disk", &json!({"code": 3}));
        assert_eq!(p.state, "problem");
        assert!(p.advice.unwrap().contains("copia dei dati"));
        assert!(p.repair.is_none(), "chkdsk /f richiede il riavvio: si spiega, non si lancia");
        assert_eq!(interpret("disk", &json!({"code": 2})).state, "unknown");
    }

    #[test]
    fn without_admin_nothing_is_concluded() {
        let o = interpret("sfc", &json!({"need_admin": true}));
        assert_eq!(o.state, "need_admin");
        assert!(o.repair.is_none() && o.advice.is_some());
    }

    #[test]
    fn windows_text_is_cleaned_and_cut() {
        let o = interpret("sfc", &json!({"code": 0, "text": format!("a\0b\r\n{}", "x".repeat(5000))}));
        assert!(o.windows_text.starts_with("ab\n"));
        assert!(o.windows_text.chars().count() <= 3001);
        assert!(!o.windows_text.contains('\0'));
    }

    #[test]
    fn repairs_are_tied_to_a_failed_check() {
        assert_eq!(check_for_repair("image_repair"), Some(&["image_check", "image_scan"][..]));
        assert_eq!(check_for_repair("sfc_repair"), Some(&["sfc"][..]));
        assert!(check_for_repair("disk").is_none());
        assert!(op("sfc_repair").unwrap().repair && op("image_repair").unwrap().repair);
        assert!(!op("sfc").unwrap().repair);
        assert!(op("format_c").is_none());
    }
}
