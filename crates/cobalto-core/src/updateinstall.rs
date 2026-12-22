//! Installazione degli aggiornamenti di Windows Update scelti dall'utente.
//!
//! Regole (coperte da test):
//! * parte solo con una conferma esplicita e solo per aggiornamenti che comparivano nell'ultima ricerca fatta da Cobalto
//!   (Cobalto non installa nulla che non abbia mostrato prima);
//! * la fonte è sempre Windows Update (Microsoft), tramite l'API di Windows: Cobalto non scarica da nessun altro sito;
//! * Cobalto non riavvia il PC: se Windows dice che serve un riavvio, lo scrive e basta;
//! * gli aggiornamenti di firmware, BIOS/UEFI e microcodice NON si installano mai da qui (decisione del progetto: il BIOS si aggiorna
//!   solo a mano, con le precauzioni della pagina Aggiornamenti); il controllo è fatto nel nucleo e ripetuto nello script;
//! * l'esito per ogni aggiornamento è quello dichiarato da Windows (codice di risultato), non dedotto.

use serde::Serialize;
use serde_json::Value;

/// Al massimo tanti aggiornamenti per volta: un'installazione resta leggibile e interrompibile da Windows.
pub const MAX_IDS: usize = 20;

/// Aggiornamenti di firmware, BIOS/UEFI o microcodice: li offre a volte Windows Update, ma Cobalto non li installa mai.
/// (Stessa regola dello script `act_winupdate.ps1` e di `src/lib/updates.ts`.)
pub fn is_firmware(title: &str, categories: &str) -> bool {
    let t = format!("{title} {categories}").to_lowercase();
    ["firmware", "bios", "uefi", "microcode", "microcodice"].iter().any(|k| t.contains(k))
}

/// Un identificatore valido è un GUID: lo stesso formato che Windows Update assegna.
pub fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() == 36 && b.iter().enumerate().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { *c == b'-' } else { c.is_ascii_hexdigit() })
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "InstallItem"))]
pub struct Item {
    pub id: String,
    pub title: String,
    /// "ok" | "partial" | "failed" | "aborted" | "unknown"
    #[cfg_attr(test, ts(type = "\"ok\" | \"partial\" | \"failed\" | \"aborted\" | \"unknown\""))]
    pub state: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "InstallResult"))]
pub struct Outcome {
    /// "ok" | "problem" | "need_admin" | "error"
    #[cfg_attr(test, ts(type = "\"ok\" | \"problem\" | \"need_admin\" | \"error\""))]
    pub state: String,
    pub headline: String,
    pub advice: Option<String>,
    pub items: Vec<Item>,
    pub reboot_required: bool,
    /// Testo grezzo dell'errore, se Windows ne ha dato uno.
    pub windows_text: String,
}

fn item_state(code: i64) -> &'static str {
    // OperationResultCode di Windows Update: 2 riuscito · 3 riuscito con errori · 4 fallito · 5 interrotto.
    match code {
        2 => "ok",
        3 => "partial",
        4 => "failed",
        5 => "aborted",
        _ => "unknown",
    }
}

pub fn interpret(v: &Value) -> Outcome {
    let mut o = Outcome { state: "error".into(), headline: String::new(), advice: None, items: vec![], reboot_required: v["reboot"].as_bool().unwrap_or(false), windows_text: String::new() };
    if v["need_admin"].as_bool().unwrap_or(false) {
        o.state = "need_admin".into();
        o.headline = "Serve l'avvio come amministratore.".into();
        o.advice = Some("Windows permette di installare aggiornamenti solo agli amministratori: riavvia Cobalto come amministratore e riprova.".into());
        return o;
    }
    for it in v["items"].as_array().cloned().unwrap_or_default() {
        o.items.push(Item {
            id: it["id"].as_str().unwrap_or("").to_string(),
            title: it["title"].as_str().unwrap_or("").to_string(),
            state: item_state(it["result_code"].as_i64().unwrap_or(-1)).into(),
        });
    }
    let missing = v["missing"].as_array().map(|m| m.len()).unwrap_or(0);
    let blocked = v["blocked"].as_array().map(|m| m.len()).unwrap_or(0);
    if let Some(e) = v["error"].as_str().filter(|e| !e.is_empty()) {
        o.windows_text = e.chars().take(1500).collect();
        o.headline = "Windows Update non ha completato l'installazione.".into();
        o.advice = Some("Controlla la connessione a internet e riprova più tardi. Il messaggio di Windows è qui sotto.".into());
        return o;
    }
    let n = o.items.len();
    if n == 0 {
        o.headline = "Nessun aggiornamento è stato installato.".into();
        o.advice = Some(
            if missing > 0 {
                "Quelli scelti non risultano più disponibili (forse già installati): cerca di nuovo."
            } else {
                "Windows non ha restituito alcun risultato: cerca di nuovo gli aggiornamenti."
            }
            .into(),
        );
        return o;
    }
    let ok = o.items.iter().filter(|i| i.state == "ok").count();
    if ok == n {
        o.state = "ok".into();
        o.headline = if n == 1 { "Windows ha installato l'aggiornamento.".to_string() } else { format!("Windows ha installato tutti e {n} gli aggiornamenti.") };
    } else {
        o.state = "problem".into();
        o.headline = format!("Windows ne ha installati {ok} su {n}: per gli altri legge il risultato qui sotto.");
        o.advice = Some("Un aggiornamento fallito si può riprovare più tardi; se fallisce ancora, cerca il suo nome (o il numero KB) sul sito di assistenza Microsoft.".into());
    }
    if o.reboot_required {
        let a = o.advice.take().map(|a| format!("{a} ")).unwrap_or_default();
        o.advice = Some(format!("{a}Per completare l'installazione serve riavviare il PC: Cobalto non lo fa da solo, scegli tu quando."));
    }
    if missing > 0 {
        let a = o.advice.take().map(|a| format!("{a} ")).unwrap_or_default();
        o.advice = Some(format!("{a}{missing} aggiornamenti scelti non erano più disponibili."));
    }
    if blocked > 0 {
        let a = o.advice.take().map(|a| format!("{a} ")).unwrap_or_default();
        o.advice = Some(format!("{a}{blocked} aggiornamenti di firmware o BIOS non sono stati installati: Cobalto non li installa mai."));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids_must_be_guids() {
        assert!(valid_id("0a1b2c3d-4e5f-6789-abcd-ef0123456789"));
        assert!(!valid_id("0a1b2c3d-4e5f-6789-abcd-ef012345678"));
        assert!(!valid_id("0a1b2c3d4e5f6789abcdef0123456789abcd"));
        assert!(!valid_id("'; calc; '0a1b2c3d-4e5f-6789-abcd-ef01234567"));
        assert!(!valid_id(""));
    }

    #[test]
    fn success_is_declared_only_when_windows_says_every_item_succeeded() {
        let all = interpret(&json!({"items": [{"id": "a", "title": "KB1", "result_code": 2}, {"id": "b", "title": "KB2", "result_code": 2}], "reboot": false}));
        assert_eq!(all.state, "ok");
        assert!(all.headline.contains("tutti e 2"));
        assert!(!all.reboot_required && all.advice.is_none());
        let some = interpret(&json!({"items": [{"id": "a", "title": "KB1", "result_code": 2}, {"id": "b", "title": "KB2", "result_code": 4}], "reboot": false}));
        assert_eq!(some.state, "problem");
        assert!(some.headline.contains("1 su 2"));
        assert_eq!(some.items[1].state, "failed");
        let partial = interpret(&json!({"items": [{"id": "a", "title": "KB1", "result_code": 3}]}));
        assert_eq!(partial.state, "problem", "«riuscito con errori» non è un successo pieno");
        let unknown = interpret(&json!({"items": [{"id": "a", "title": "KB1"}]}));
        assert_eq!(unknown.state, "problem");
        assert_eq!(unknown.items[0].state, "unknown");
    }

    #[test]
    fn a_reboot_is_reported_never_performed() {
        let o = interpret(&json!({"items": [{"id": "a", "title": "KB1", "result_code": 2}], "reboot": true}));
        assert!(o.reboot_required);
        assert!(o.advice.unwrap().contains("Cobalto non lo fa da solo"));
    }

    #[test]
    fn nothing_installed_and_errors_are_not_called_success() {
        let none = interpret(&json!({"items": [], "missing": ["a"]}));
        assert_eq!(none.state, "error");
        assert!(none.advice.unwrap().contains("non risultano più disponibili"));
        let e = interpret(&json!({"error": "0x80240438"}));
        assert_eq!(e.state, "error");
        assert!(e.windows_text.contains("0x80240438"));
        assert_eq!(interpret(&json!({"need_admin": true})).state, "need_admin");
    }

    #[test]
    fn firmware_and_bios_updates_are_never_installable() {
        assert!(is_firmware("System Firmware Update - 1.2.3", "Driver"));
        assert!(is_firmware("Intel - Firmware - 12.0", ""));
        assert!(is_firmware("Aggiornamento del BIOS", ""));
        assert!(is_firmware("Intel Corporation - Processor - Microcode Update", "Driver"));
        assert!(is_firmware("Realtek Audio", "UEFI Drivers"));
        assert!(!is_firmware("Aggiornamento cumulativo 2026-12 per Windows 11", "Aggiornamenti di sicurezza"));
        assert!(!is_firmware("NVIDIA - Display - 32.0.15.7", "Driver"));
        let o = interpret(&json!({"items": [{"id": "a", "title": "KB1", "result_code": 2}], "blocked": ["x"]}));
        assert!(o.advice.unwrap().contains("non li installa mai"));
    }
}
