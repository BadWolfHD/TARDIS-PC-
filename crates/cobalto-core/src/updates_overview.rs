//! «Aggiornamenti»: BIOS, processore, scheda video, chipset, audio, rete e Windows in un solo colpo d'occhio.
//!
//! Solo lettura: i dati arrivano dall'inventario e dalla scansione dei driver già fatte. Regole:
//! - Cobalto **non** scarica driver e **non** aggiorna il BIOS: indica la pagina ufficiale del tuo modello;
//! - una data vecchia non è un guasto: si «consiglia di controllare» solo per la scheda video
//!   (stessa soglia del controllo di salute) e per Windows (stesse soglie del punteggio);
//! - per i driver inclusi in Windows (Microsoft) la data non ha significato e non viene giudicata;
//! - il processore non ha «driver»: si mostra il microcode letto da Windows, senza giudicarlo.

use crate::drivers::{DriverEntry, DriverScan, OfficialSource, UpdateScan};
use crate::health::{CheckStatus, HealthReport};
use crate::model::Inventory;
use serde::{Deserialize, Serialize};

const YEAR_MS: f64 = 365.25 * 86_400_000.0;
const GENERIC: [&str; 6] = ["system product name", "to be filled by o.e.m.", "default string", "system version", "not applicable", "o.e.m."];

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OverviewItem {
    /// "bios" | "cpu" | "gpu" | "chipset" | "audio" | "network" | "windows"
    #[cfg_attr(test, ts(type = "\"bios\" | \"cpu\" | \"gpu\" | \"chipset\" | \"audio\" | \"network\" | \"windows\""))]
    pub id: String,
    pub label: String,
    /// Valore principale (versione o nome).
    pub value: String,
    pub date_ms: Option<i64>,
    pub age_years: Option<f64>,
    /// "ok" | "check" | "info" | "unknown"
    #[cfg_attr(test, ts(type = "\"ok\" | \"check\" | \"info\" | \"unknown\""))]
    pub status: String,
    /// Una sola frase.
    pub note: String,
    /// Dettagli, mostrati solo su richiesta.
    pub details: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct UpdatesOverview {
    pub items: Vec<OverviewItem>,
    /// Modello da cercare sul sito del produttore.
    pub model: String,
    /// Pagina ufficiale del produttore del PC o della scheda madre.
    pub official: Option<OfficialSource>,
    /// Pagine ufficiali dei driver della scheda video.
    pub gpu_sources: Vec<OfficialSource>,
    /// Precauzioni se si decide di aggiornare il BIOS.
    pub bios_precautions: Vec<String>,
    /// `None`: la scansione dei driver non è ancora stata fatta.
    pub drivers_scanned_ms: Option<i64>,
    pub generated_ms: i64,
}

fn age_years(date_ms: Option<i64>, now_ms: i64) -> Option<f64> {
    date_ms.filter(|d| *d > 0).map(|d| ((now_ms - d) as f64 / YEAR_MS).max(0.0))
}

fn is_generic(s: &str) -> bool {
    let l = s.trim().to_lowercase();
    l.is_empty() || GENERIC.iter().any(|g| l == *g)
}

/// «Marca modello» da cercare sul sito del produttore: il modello del PC se è un prodotto
/// finito (portatili, PC preassemblati), altrimenti quello della scheda madre.
pub fn model_name(inv: &Inventory) -> String {
    let join = |a: &str, b: &str| {
        let (a, b) = (a.trim(), b.trim());
        if b.to_lowercase().starts_with(&a.to_lowercase()) {
            b.to_string()
        } else {
            format!("{a} {b}").trim().to_string()
        }
    };
    if !is_generic(&inv.os.model) {
        return join(if is_generic(&inv.os.manufacturer) { "" } else { &inv.os.manufacturer }, &inv.os.model);
    }
    if !is_generic(&inv.board.product) {
        return join(if is_generic(&inv.board.manufacturer) { "" } else { &inv.board.manufacturer }, &inv.board.product);
    }
    String::new()
}

fn from_windows(e: &DriverEntry) -> bool {
    e.manufacturer.to_lowercase().contains("microsoft") || e.provider.to_lowercase().contains("microsoft")
}

fn driver_item(id: &str, label: &str, scan: Option<&DriverScan>, now_ms: i64) -> OverviewItem {
    let mut it = OverviewItem { id: id.into(), label: label.into(), status: "unknown".into(), ..Default::default() };
    let Some(scan) = scan else {
        it.note = "Premi «Controlla ora» per leggere i driver installati.".into();
        return it;
    };
    let entries: &[DriverEntry] = scan.categories.iter().find(|c| c.id == id).map(|c| c.entries.as_slice()).unwrap_or(&[]);
    if entries.is_empty() {
        it.note = "Windows non ha elencato driver di questo tipo.".into();
        return it;
    }
    let newest = entries.iter().filter(|e| !from_windows(e) && e.date_ms.map(|d| d > 0).unwrap_or(false)).max_by_key(|e| e.date_ms.unwrap_or(0));
    match newest {
        Some(e) => {
            it.value = if e.version.is_empty() { e.name.clone() } else { format!("{} {}", e.name, e.version).trim().to_string() };
            it.date_ms = e.date_ms;
            it.age_years = age_years(e.date_ms, now_ms);
            it.status = "info".into();
            it.note = "Una data lontana non è un problema se tutto funziona.".into();
            it.details =
                entries.iter().filter(|x| !from_windows(x)).take(6).map(|x| format!("{} · {}", x.name, if x.version.is_empty() { "versione n/d".to_string() } else { x.version.clone() })).collect();
        }
        None => {
            it.value = "Driver di Windows".into();
            it.status = "info".into();
            it.note = "Usa i driver inclusi in Windows: vanno bene se tutto funziona.".into();
        }
    }
    it
}

pub fn build(inv: &Inventory, drivers: Option<&DriverScan>, updates: Option<&UpdateScan>, health: &HealthReport, now_ms: i64) -> UpdatesOverview {
    let check = |id: &str| health.categories.iter().flat_map(|c| c.checks.iter()).find(|c| c.id == id).map(|c| c.status);
    let mut items = Vec::new();

    // BIOS
    {
        let b = &inv.board;
        let name = if !b.bios_version.trim().is_empty() { b.bios_version.trim().to_string() } else { b.bios_name.trim().to_string() };
        let date = b.bios_date_ms.filter(|d| *d > 0);
        let mut it = OverviewItem { id: "bios".into(), label: "BIOS".into(), value: name, date_ms: date, age_years: age_years(date, now_ms), ..Default::default() };
        if it.value.is_empty() && date.is_none() {
            it.status = "unknown".into();
            it.note = "Windows non ha dichiarato la versione del BIOS.".into();
        } else {
            it.status = "info".into();
            it.note = "Un BIOS vecchio non è un problema in sé: si aggiorna solo se il produttore corregge qualcosa che ti riguarda.".into();
        }
        if !b.bios_vendor.trim().is_empty() {
            it.details.push(format!("Produttore del BIOS: {}", b.bios_vendor.trim()));
        }
        items.push(it);
    }

    // Processore
    {
        let mut it = OverviewItem { id: "cpu".into(), label: "Processore".into(), value: inv.cpu.name.trim().to_string(), status: "info".into(), ..Default::default() };
        it.note = "Il processore non ha un driver: i suoi aggiornamenti (microcode) arrivano con il BIOS e con Windows Update.".into();
        if inv.cpu.microcode.trim().is_empty() {
            it.details.push("Revisione del microcode: non letta da Windows.".into());
        } else {
            it.details.push(format!("Revisione del microcode letta da Windows: {}", inv.cpu.microcode.trim()));
        }
        if it.value.is_empty() {
            it.status = "unknown".into();
        }
        items.push(it);
    }

    // Scheda video
    let gpus: Vec<_> = inv.gpus.iter().filter(|g| !g.name.trim().is_empty() && !g.name.to_lowercase().contains("basic display")).collect();
    if gpus.is_empty() {
        items.push(OverviewItem { id: "gpu".into(), label: "Scheda video".into(), status: "unknown".into(), note: "Windows non ha elencato una scheda video.".into(), ..Default::default() });
    }
    for g in gpus.iter().take(2) {
        let date = g.driver_date_ms.filter(|d| *d > 0);
        let status = match check("sw_gpu_driver") {
            Some(CheckStatus::Ok) => "ok",
            Some(CheckStatus::Warning) | Some(CheckStatus::Critical) => "check",
            _ => "unknown",
        };
        let note = match status {
            "ok" => "Driver non troppo datato.",
            "check" => "Driver vecchio o generico: controlla se ce n'è uno più recente.",
            _ => "Non valutabile.",
        };
        items.push(OverviewItem {
            id: "gpu".into(),
            label: format!("Scheda video · {}", g.name.trim()),
            value: g.driver_version.trim().to_string(),
            date_ms: date,
            age_years: age_years(date, now_ms),
            status: status.into(),
            note: note.into(),
            details: vec![],
        });
    }

    items.push(driver_item("chipset", "Chipset", drivers, now_ms));
    items.push(driver_item("audio", "Audio", drivers, now_ms));
    items.push(driver_item("network", "Rete", drivers, now_ms));

    // Windows
    {
        let s = &inv.security;
        let date = s.last_update_ms.filter(|d| *d > 0);
        let status = match check("sw_windows_update") {
            Some(CheckStatus::Ok) => "ok",
            Some(CheckStatus::Warning) | Some(CheckStatus::Critical) => "check",
            _ => "unknown",
        };
        let mut it = OverviewItem {
            id: "windows".into(),
            label: "Windows".into(),
            value: inv.os.caption.trim().to_string(),
            date_ms: date,
            age_years: age_years(date, now_ms),
            status: status.into(),
            ..Default::default()
        };
        it.note = match status {
            "ok" => "Aggiornato di recente.".into(),
            "check" => "Aggiornamenti in ritardo: apri Windows Update.".into(),
            _ => "Windows non ha riportato la data dell'ultimo aggiornamento.".into(),
        };
        if s.reboot_pending == Some(true) {
            it.details.push("Windows attende un riavvio per completare un aggiornamento.".into());
        }
        if let Some(u) = updates {
            if let Some(e) = &u.error {
                it.details.push(format!("Ultima ricerca non riuscita: {e}"));
            } else {
                it.details.push(format!("Ultima ricerca (Windows Update): {} aggiornamenti in attesa", u.items.len()));
            }
        }
        items.push(it);
    }

    let gpu_vendors: Vec<String> = inv.gpus.iter().map(|g| g.vendor.clone()).collect();
    let board_vendor = if !is_generic(&inv.os.manufacturer) { inv.os.manufacturer.clone() } else { inv.board.manufacturer.clone() };
    let all = crate::drivers::official_sources(&board_vendor, &gpu_vendors);
    let official = all.iter().find(|s| s.label.starts_with("Supporto")).cloned();
    let gpu_sources = all.iter().filter(|s| s.label.starts_with("Driver") || s.label.starts_with("Intel Driver")).cloned().collect();

    UpdatesOverview {
        items,
        model: model_name(inv),
        official,
        gpu_sources,
        bios_precautions: vec![
            "Collega il PC alla corrente (in un portatile, con la batteria carica) e non spegnerlo durante l'aggiornamento.".into(),
            "Leggi le note di versione sul sito del produttore: aggiorna solo se risolvono qualcosa che ti riguarda.".into(),
            "Usa solo il file del tuo modello esatto, scaricato dal sito ufficiale. Cobalto non aggiorna mai il BIOS da solo.".into(),
        ],
        drivers_scanned_ms: drivers.map(|d| d.scanned_ms),
        generated_ms: now_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drivers::DriverCategory;
    use crate::health::{CategoryScore, Check, CheckClass, HealthConfig};
    use crate::model::{BoardInfo, CpuInfo, GpuInfo, OsInfo, SecurityInfo};

    const NOW: i64 = 1_797_638_400_000; // 19-12-2026
    const YEAR: i64 = 31_557_600_000;

    fn health(checks: Vec<(&str, CheckStatus)>) -> HealthReport {
        let cs: Vec<Check> = checks
            .into_iter()
            .map(|(id, st)| Check {
                id: id.into(),
                category: "x".into(),
                title: id.into(),
                status: st,
                class: CheckClass::Real,
                summary: String::new(),
                evidence: vec![],
                penalty: 0.0,
                learn_id: None,
                fix_hint: None,
            })
            .collect();
        HealthReport {
            generated_ms: NOW,
            total: Some(80),
            label: String::new(),
            coverage_pct: 100,
            categories: vec![CategoryScore { id: "x".into(), name: "X".into(), weight: 1.0, score: Some(80), checks_available: cs.len(), checks_total: cs.len(), note: None, checks: cs }],
            factors: vec![],
            config: HealthConfig::default(),
            method: String::new(),
        }
    }
    fn entry(name: &str, ver: &str, mfr: &str, years_ago: i64) -> DriverEntry {
        DriverEntry { name: name.into(), version: ver.into(), manufacturer: mfr.into(), provider: mfr.into(), date_ms: Some(NOW - years_ago * YEAR), ..Default::default() }
    }
    fn scan(cat: &str, entries: Vec<DriverEntry>) -> DriverScan {
        DriverScan { scanned_ms: NOW, categories: vec![DriverCategory { id: cat.into(), label: cat.into(), entries }], ..Default::default() }
    }
    fn item<'a>(o: &'a UpdatesOverview, id: &str) -> &'a OverviewItem {
        o.items.iter().find(|i| i.id == id).unwrap()
    }

    #[test]
    fn bios_shows_age_and_is_never_judged() {
        let inv = Inventory { board: BoardInfo { bios_version: "F14".into(), bios_date_ms: Some(NOW - 5 * YEAR), ..Default::default() }, ..Default::default() };
        let o = build(&inv, None, None, &health(vec![]), NOW);
        let b = item(&o, "bios");
        assert_eq!(b.value, "F14");
        assert!((b.age_years.unwrap() - 5.0).abs() < 0.05);
        assert_eq!(b.status, "info");
        assert!(b.note.contains("non è un problema in sé"));
    }

    #[test]
    fn missing_bios_is_unknown_not_invented() {
        let o = build(&Inventory::default(), None, None, &health(vec![]), NOW);
        let b = item(&o, "bios");
        assert_eq!(b.status, "unknown");
        assert!(b.date_ms.is_none() && b.age_years.is_none() && b.value.is_empty());
    }

    #[test]
    fn cpu_has_no_driver_and_microcode_is_not_judged() {
        let inv = Inventory { cpu: CpuInfo { name: "AMD Ryzen 5 5600X".into(), microcode: "0xA201016".into(), ..Default::default() }, ..Default::default() };
        let c = build(&inv, None, None, &health(vec![]), NOW);
        let c = item(&c, "cpu");
        assert_eq!(c.status, "info");
        assert!(c.note.contains("non ha un driver"));
        assert!(c.details[0].contains("0xA201016"));
        let none = build(&Inventory { cpu: CpuInfo { name: "X".into(), ..Default::default() }, ..Default::default() }, None, None, &health(vec![]), NOW);
        assert!(item(&none, "cpu").details[0].contains("non letta"));
    }

    #[test]
    fn gpu_status_follows_the_health_check() {
        let inv = Inventory {
            gpus: vec![GpuInfo { name: "GeForce RTX 3060".into(), driver_version: "31.0.15.3623".into(), driver_date_ms: Some(NOW - 3 * YEAR), ..Default::default() }],
            ..Default::default()
        };
        assert_eq!(item(&build(&inv, None, None, &health(vec![("sw_gpu_driver", CheckStatus::Warning)]), NOW), "gpu").status, "check");
        assert_eq!(item(&build(&inv, None, None, &health(vec![("sw_gpu_driver", CheckStatus::Ok)]), NOW), "gpu").status, "ok");
        assert_eq!(item(&build(&inv, None, None, &health(vec![]), NOW), "gpu").status, "unknown");
    }

    #[test]
    fn drivers_from_windows_are_not_dated_or_judged() {
        let s = scan("audio", vec![entry("High Definition Audio Device", "10.0.19041.1", "Microsoft", 20)]);
        let o = build(&Inventory::default(), Some(&s), None, &health(vec![]), NOW);
        let a = item(&o, "audio");
        assert_eq!(a.value, "Driver di Windows");
        assert!(a.date_ms.is_none() && a.age_years.is_none());
        assert_eq!(a.status, "info");
    }

    #[test]
    fn vendor_driver_shows_newest_with_date_but_is_not_judged() {
        let s = scan("chipset", vec![entry("Intel Chipset", "10.1.1", "Intel", 6), entry("Intel Management Engine", "2200", "Intel", 2), entry("PCI Bus", "10.0", "Microsoft", 20)]);
        let o = build(&Inventory::default(), Some(&s), None, &health(vec![]), NOW);
        let c = item(&o, "chipset");
        assert!(c.value.contains("Management Engine"), "{}", c.value);
        assert!((c.age_years.unwrap() - 2.0).abs() < 0.05);
        assert_eq!(c.status, "info");
    }

    #[test]
    fn no_driver_scan_asks_to_run_it() {
        let o = build(&Inventory::default(), None, None, &health(vec![]), NOW);
        assert_eq!(item(&o, "network").status, "unknown");
        assert!(o.drivers_scanned_ms.is_none());
    }

    #[test]
    fn model_prefers_finished_product_then_board_and_skips_placeholders() {
        let laptop = Inventory { os: OsInfo { manufacturer: "ASUSTeK COMPUTER INC.".into(), model: "ROG Strix G513".into(), ..Default::default() }, ..Default::default() };
        assert_eq!(model_name(&laptop), "ASUSTeK COMPUTER INC. ROG Strix G513");
        let diy = Inventory {
            os: OsInfo { manufacturer: "System manufacturer".into(), model: "System Product Name".into(), ..Default::default() },
            board: BoardInfo { manufacturer: "ASUSTeK COMPUTER INC.".into(), product: "PRIME B450M-A".into(), ..Default::default() },
            ..Default::default()
        };
        assert_eq!(model_name(&diy), "ASUSTeK COMPUTER INC. PRIME B450M-A");
        assert_eq!(model_name(&Inventory::default()), "");
    }

    #[test]
    fn official_page_for_the_vendor_and_bios_is_never_automatic() {
        let inv = Inventory { os: OsInfo { manufacturer: "ASUSTeK COMPUTER INC.".into(), model: "X".into(), ..Default::default() }, ..Default::default() };
        let o = build(&inv, None, None, &health(vec![]), NOW);
        assert!(o.official.as_ref().unwrap().url.contains("asus.com"));
        assert!(o.bios_precautions.iter().any(|p| p.contains("non aggiorna mai il BIOS")));
    }

    #[test]
    fn windows_status_and_pending_reboot() {
        let inv = Inventory {
            os: OsInfo { caption: "Windows 11 Pro".into(), ..Default::default() },
            security: SecurityInfo { last_update_ms: Some(NOW - 200 * 86_400_000), reboot_pending: Some(true), ..Default::default() },
            ..Default::default()
        };
        let o = build(&inv, None, None, &health(vec![("sw_windows_update", CheckStatus::Warning)]), NOW);
        let w = item(&o, "windows");
        assert_eq!(w.status, "check");
        assert!(w.details.iter().any(|d| d.contains("riavvio")));
    }
}
