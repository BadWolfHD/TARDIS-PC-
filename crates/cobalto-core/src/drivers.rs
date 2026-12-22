//! Driver e Windows Update.
//!
//! * Elenco driver installati e dispositivi con errori: letti da Windows (sola lettura).
//! * Aggiornamenti disponibili: **solo** quelli confermati da Windows Update (Microsoft).
//!   Per i driver dei produttori (NVIDIA, AMD, Intel, scheda madre) Cobalto non indovina la
//!   versione più recente: indica la fonte ufficiale dove verificarla.
//! * Il programma non scarica driver dai siti dei produttori e non aggiorna il BIOS. L'unica installazione possibile è quella di
//!   aggiornamenti scelti dall'utente da Windows Update (modulo `updateinstall`), mai firmware o BIOS.

use crate::lenient::{lb, li, ls, lu, lv};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct DriverEntry {
    #[serde(deserialize_with = "ls::deserialize")]
    pub name: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub class: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub version: String,
    #[serde(deserialize_with = "li::deserialize")]
    pub date_ms: Option<i64>,
    #[serde(deserialize_with = "ls::deserialize")]
    pub manufacturer: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub provider: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub inf: String,
    #[serde(deserialize_with = "lb::deserialize")]
    pub signed: Option<bool>,
    #[serde(deserialize_with = "ls::deserialize")]
    pub device_id: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct ProblemDevice {
    #[serde(deserialize_with = "ls::deserialize")]
    pub name: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub class: String,
    #[serde(deserialize_with = "lu::deserialize")]
    pub code: Option<u64>,
    #[serde(deserialize_with = "ls::deserialize")]
    pub status: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub device_id: String,
    /// Compilato dal core.
    pub explanation: String,
    pub is_real_problem: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DriverCategory {
    pub id: String,
    pub label: String,
    pub entries: Vec<DriverEntry>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OfficialSource {
    pub label: String,
    pub vendor: String,
    pub url: String,
    pub note: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DriverScan {
    pub scanned_ms: i64,
    pub categories: Vec<DriverCategory>,
    pub problems: Vec<ProblemDevice>,
    pub sources: Vec<OfficialSource>,
    pub total_drivers: usize,
    pub notes: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct UpdateItem {
    /// Identificatore dell'aggiornamento in Windows Update (GUID): serve a installare solo ciò che l'utente ha scelto.
    #[serde(deserialize_with = "ls::deserialize")]
    pub id: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub title: String,
    /// "driver" o "software". Lo script lo chiama `type`; l'interfaccia riceve `kind` e su questo decide cosa preselezionare.
    #[serde(alias = "type", deserialize_with = "ls::deserialize")]
    pub kind: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub categories: String,
    #[serde(deserialize_with = "lb::deserialize")]
    pub reboot: Option<bool>,
    #[serde(deserialize_with = "ls::deserialize")]
    pub kb: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub driver_manufacturer: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub driver_model: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub severity: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UpdateScan {
    pub scanned_ms: i64,
    pub items: Vec<UpdateItem>,
    pub error: Option<String>,
    /// Fonte che ha verificato gli aggiornamenti.
    pub verified_by: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawDrivers {
    #[serde(deserialize_with = "lv::deserialize")]
    drivers: Vec<DriverEntry>,
    #[serde(deserialize_with = "lv::deserialize")]
    problems: Vec<ProblemDevice>,
    errors: serde_json::Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawUpdates {
    #[serde(deserialize_with = "lv::deserialize")]
    updates: Vec<UpdateItem>,
    #[serde(deserialize_with = "ls::deserialize")]
    error: String,
}

/// Significato dei codici di errore di Gestione dispositivi (`ConfigManagerErrorCode`).
pub fn problem_explanation(code: u64) -> &'static str {
    match code {
        1 => "Il dispositivo non è configurato correttamente.",
        3 => "Il driver potrebbe essere danneggiato o la memoria di sistema è insufficiente.",
        10 => "Il dispositivo non riesce ad avviarsi (spesso un driver da reinstallare o aggiornare).",
        12 => "Conflitto di risorse con un altro dispositivo.",
        14 => "Serve un riavvio per completare l'installazione del dispositivo.",
        18 => "I driver del dispositivo vanno reinstallati.",
        19 => "Configurazione del dispositivo incompleta o danneggiata nel registro.",
        21 => "Windows sta rimuovendo il dispositivo.",
        22 => "Il dispositivo è disabilitato (può essere una scelta voluta).",
        24 => "Dispositivo non presente o non funzionante correttamente.",
        28 => "Driver non installato.",
        29 => "Dispositivo disabilitato dal firmware.",
        31 => "Il dispositivo non funziona correttamente: Windows non riesce a caricare il driver.",
        32 => "Il servizio del driver è disabilitato.",
        37 => "Il driver ha restituito un errore durante l'inizializzazione.",
        39 => "Windows non riesce a caricare il driver (potrebbe mancare o essere danneggiato).",
        40 => "Mancano informazioni nel registro per il servizio del driver.",
        41 => "Il driver è stato caricato ma il dispositivo non risulta presente.",
        43 => "Windows ha fermato il dispositivo perché ha segnalato un problema.",
        45 => "Il dispositivo non è collegato al momento.",
        48 => "Il driver è stato bloccato da Windows perché noto per problemi.",
        52 => "Windows non riesce a verificare la firma digitale del driver.",
        _ => "Windows segnala un problema con questo dispositivo.",
    }
}

/// I codici 22 (disabilitato), 45 (non collegato) e 47 (pronto per la rimozione) non sono guasti.
pub fn is_real_problem(code: u64) -> bool {
    !matches!(code, 22 | 45 | 47)
}

pub fn categorize(class: &str, manufacturer: &str, name: &str) -> &'static str {
    let c = class.to_uppercase();
    let m = manufacturer.to_lowercase();
    let n = name.to_lowercase();
    match c.as_str() {
        "DISPLAY" => "gpu",
        "MEDIA" | "AUDIOENDPOINT" | "SOUND" => "audio",
        "NET" | "NETWORK" => "network",
        "SYSTEM" if (m.contains("intel") || m.contains("advanced micro") || m.contains("amd")) && !n.contains("dptf") => "chipset",
        "SYSTEM" if n.contains("chipset") || n.contains("smbus") || n.contains("pci express root") || n.contains("lpc") => "chipset",
        "HIDCLASS" | "USB" | "KEYBOARD" | "MOUSE" | "BLUETOOTH" | "CAMERA" | "IMAGE" | "PRINTER" | "HIDCLASS " => "peripherals",
        _ => "other",
    }
}

pub fn category_label(id: &str) -> &'static str {
    match id {
        "gpu" => "Scheda video",
        "chipset" => "Chipset",
        "audio" => "Audio",
        "network" => "Rete",
        "peripherals" => "Periferiche",
        _ => "Altri dispositivi",
    }
}

pub fn parse_driver_scan(v: &serde_json::Value, now_ms: i64, board_vendor: &str, gpu_vendors: &[String]) -> DriverScan {
    let raw: RawDrivers = serde_json::from_value(v.clone()).unwrap_or_default();
    let mut notes = Vec::new();
    if let serde_json::Value::Object(m) = &raw.errors {
        for (k, e) in m {
            notes.push(format!("{k}: {}", e.as_str().unwrap_or("errore")));
        }
    }
    let total = raw.drivers.len();
    let ids = ["gpu", "chipset", "audio", "network", "peripherals", "other"];
    let mut categories: Vec<DriverCategory> = ids.iter().map(|i| DriverCategory { id: (*i).into(), label: category_label(i).into(), entries: vec![] }).collect();
    for d in raw.drivers {
        let id = categorize(&d.class, &d.manufacturer, &d.name);
        if let Some(c) = categories.iter_mut().find(|c| c.id == id) {
            c.entries.push(d);
        }
    }
    for c in &mut categories {
        c.entries.sort_by(|a, b| a.name.cmp(&b.name));
        c.entries.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    }
    // «Altri dispositivi» sono migliaia di voci: restano consultabili ma l'interfaccia le comprime.
    let problems = raw
        .problems
        .into_iter()
        .map(|mut p| {
            let code = p.code.unwrap_or(0);
            p.explanation = problem_explanation(code).to_string();
            p.is_real_problem = is_real_problem(code);
            p
        })
        .collect();
    DriverScan { scanned_ms: now_ms, categories, problems, sources: official_sources(board_vendor, gpu_vendors), total_drivers: total, notes }
}

pub fn parse_update_scan(v: &serde_json::Value, now_ms: i64) -> UpdateScan {
    let raw: RawUpdates = serde_json::from_value(v.clone()).unwrap_or_default();
    UpdateScan { scanned_ms: now_ms, items: raw.updates, error: if raw.error.is_empty() { None } else { Some(raw.error) }, verified_by: "Windows Update (Microsoft)".into() }
}

pub fn official_sources(board_vendor: &str, gpu_vendors: &[String]) -> Vec<OfficialSource> {
    let mut out = Vec::new();
    let mut add = |label: &str, vendor: &str, url: &str, note: &str| {
        if !out.iter().any(|s: &OfficialSource| s.url == url) {
            out.push(OfficialSource { label: label.into(), vendor: vendor.into(), url: url.into(), note: note.into() });
        }
    };
    for v in gpu_vendors {
        let l = v.to_lowercase();
        if l.contains("nvidia") {
            add("Driver NVIDIA", "NVIDIA", "https://www.nvidia.com/en-us/drivers/", "Pagina ufficiale: cerca il tuo modello di scheda video.");
        } else if l.contains("advanced micro") || l.contains("amd") || l.contains("ati") {
            add("Driver AMD", "AMD", "https://www.amd.com/en/support/download/drivers.html", "Pagina ufficiale AMD per driver e software Radeon.");
        } else if l.contains("intel") {
            add("Intel Driver & Support Assistant", "Intel", "https://www.intel.com/content/www/us/en/support/detect.html", "Strumento ufficiale Intel che riconosce i tuoi componenti.");
        }
    }
    let b = board_vendor.to_lowercase();
    let board = [
        ("asus", "ASUS", "https://www.asus.com/support/"),
        ("micro-star", "MSI", "https://www.msi.com/support"),
        ("msi", "MSI", "https://www.msi.com/support"),
        ("gigabyte", "Gigabyte", "https://www.gigabyte.com/Support"),
        ("asrock", "ASRock", "https://www.asrock.com/support/index.asp"),
        ("dell", "Dell", "https://www.dell.com/support/home"),
        ("hewlett", "HP", "https://support.hp.com/"),
        ("hp", "HP", "https://support.hp.com/"),
        ("lenovo", "Lenovo", "https://support.lenovo.com/"),
        ("acer", "Acer", "https://www.acer.com/support"),
    ];
    if let Some((_, name, url)) = board.iter().find(|(k, _, _)| b.contains(k)) {
        add(
            &format!("Supporto {name} (chipset, audio, rete, BIOS)"),
            name,
            url,
            "Pagina ufficiale del produttore della scheda madre/del PC: cerca il tuo modello esatto. Il BIOS non viene mai aggiornato da Cobalto.",
        );
    } else if !board_vendor.is_empty() {
        add("Supporto del produttore della scheda madre", board_vendor, "https://www.microsoft.com/windows/drivers", "Cerca il modello esatto sul sito del produttore.");
    }
    add("Windows Update", "Microsoft", "ms-settings:windowsupdate", "Aggiornamenti di Windows e driver verificati da Microsoft.");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_can_tell_drivers_from_other_updates() {
        let scan = parse_update_scan(&serde_json::json!({ "updates": [{ "id": "x", "title": "Scheda audio", "type": "driver" }] }), 1);
        assert_eq!(serde_json::to_value(&scan).unwrap()["items"][0]["kind"], "driver");
    }

    #[test]
    fn categorizes_and_flags_problems() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"drivers":[
                {"name":"NVIDIA GeForce RTX 3060","class":"DISPLAY","version":"32.0.15.6094","manufacturer":"NVIDIA"},
                {"name":"Realtek Audio","class":"MEDIA","version":"6.0.9"},
                {"name":"Intel(R) SMBus","class":"SYSTEM","manufacturer":"Intel"},
                {"name":"Ethernet","class":"NET"}
              ],
              "problems":[{"name":"Dispositivo X","code":10},{"name":"Scheda disabilitata","code":22}],
              "errors":{}}"#,
        )
        .unwrap();
        let s = parse_driver_scan(&v, 1, "ASUSTeK COMPUTER INC.", &["NVIDIA".to_string()]);
        assert_eq!(s.total_drivers, 4);
        let get = |id: &str| s.categories.iter().find(|c| c.id == id).unwrap().entries.len();
        assert_eq!((get("gpu"), get("audio"), get("chipset"), get("network")), (1, 1, 1, 1));
        assert_eq!(s.problems.iter().filter(|p| p.is_real_problem).count(), 1);
        assert!(s.sources.iter().any(|x| x.vendor == "NVIDIA"));
        assert!(s.sources.iter().any(|x| x.vendor == "ASUS"));
        assert!(s.problems[0].explanation.contains("avviarsi"));
    }

    #[test]
    fn update_scan_keeps_error_text() {
        let u = parse_update_scan(&serde_json::json!({"error":"rete assente"}), 9);
        assert_eq!(u.error.as_deref(), Some("rete assente"));
        assert!(u.items.is_empty());
    }
}
