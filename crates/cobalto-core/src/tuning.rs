//! Controlli di configurazione «a costo zero»: velocità della RAM (XMP/EXPO) e frequenza di aggiornamento dello schermo.
//! Non modificano nulla: spiegano cosa risulta e come cambiarlo. Nessun dato inventato: se non si riesce a leggere, lo dicono.

use crate::model::Inventory;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TuneItem {
    pub id: String,
    pub title: String,
    /// "ok" | "suggest" | "info" | "unavailable"
    #[cfg_attr(test, ts(type = "\"ok\" | \"suggest\" | \"info\" | \"unavailable\""))]
    pub state: String,
    pub summary: String,
    pub evidence: Vec<String>,
    pub steps: Vec<String>,
    /// Pagina delle Impostazioni di Windows da aprire (vedi `open_windows_setting`).
    pub setting: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct DisplayInfo {
    pub device: String,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub hz: u32,
    pub rates: Vec<u32>,
    pub max_any: u32,
}

pub fn parse_displays(v: &Value) -> Vec<DisplayInfo> {
    let num = |x: &Value| x.as_u64().or_else(|| x.as_f64().map(|f| f as u64)).unwrap_or(0) as u32;
    v["displays"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|d| DisplayInfo {
                    device: d["device"].as_str().unwrap_or("").into(),
                    name: d["name"].as_str().unwrap_or("").into(),
                    w: num(&d["w"]),
                    h: num(&d["h"]),
                    hz: num(&d["hz"]),
                    rates: match &d["rates"] {
                        Value::Array(a) => a.iter().map(num).collect(),
                        x if x.is_number() => vec![num(x)],
                        _ => vec![],
                    },
                    max_any: num(&d["max_any"]),
                })
                .filter(|d| d.w > 0 && d.hz > 0)
                .collect()
        })
        .unwrap_or_default()
}

fn gb(b: u64) -> String {
    format!("{} GB", (b as f64 / 1_073_741_824.0).round() as u64)
}

pub fn ram_item(inv: &Inventory) -> TuneItem {
    let mut it = TuneItem { id: "ram_speed".into(), title: "Velocità della memoria RAM".into(), ..Default::default() };
    let mods = &inv.memory.modules;
    if mods.is_empty() {
        it.state = "unavailable".into();
        it.summary = if inv.is_windows { "Windows non ha restituito i dati dei moduli RAM.".into() } else { "Disponibile solo su Windows.".into() };
        return it;
    }
    let kind = mods[0].type_label();
    let mut mismatch = false;
    let mut cfg_min: Option<u64> = None;
    for m in mods {
        let run = m.configured.or(m.speed);
        if let (Some(c), Some(s)) = (m.configured, m.speed) {
            if c * 100 < s * 95 {
                mismatch = true;
            }
        }
        if let Some(r) = run {
            cfg_min = Some(cfg_min.map_or(r, |x| x.min(r)));
        }
        let cap = m.capacity.map(gb).unwrap_or_else(|| "capacità n.d.".into());
        let sp = match (m.configured, m.speed) {
            (Some(c), Some(s)) if c != s => format!("funziona a {c} MT/s, il modulo dichiara fino a {s} MT/s"),
            (Some(c), _) => format!("funziona a {c} MT/s"),
            (None, Some(s)) => format!("velocità dichiarata {s} MT/s (velocità reale non letta)"),
            _ => "velocità non letta".into(),
        };
        let part = m.part.trim();
        it.evidence.push(format!(
            "{}: {} {} · {}{}",
            if m.slot.is_empty() { "modulo" } else { &m.slot },
            cap,
            m.type_label(),
            sp,
            if part.is_empty() { String::new() } else { format!(" · codice {part}") }
        ));
    }
    let baseline = match (kind.as_str(), cfg_min) {
        ("DDR4", Some(c)) => c <= 2666,
        ("DDR5", Some(c)) => c <= 4800,
        ("DDR3", Some(c)) => c <= 1600,
        _ => false,
    };
    let single = mods.len() == 1 && inv.memory.slots.unwrap_or(0) >= 2;
    if single {
        it.evidence.push(format!("Un solo modulo su {} slot: con due moduli uguali la memoria lavora in doppio canale e la banda raddoppia.", inv.memory.slots.unwrap_or(0)));
    }
    it.steps = vec![
        "Riavvia il PC ed entra nel BIOS/UEFI (di solito premendo Canc o F2 durante l'avvio).".into(),
        "Cerca «XMP» (Intel) oppure «EXPO» o «DOCP» (AMD): spesso è nelle sezioni Ai Tweaker, OC o Memory.".into(),
        "Attiva il profilo 1, salva ed esci (F10).".into(),
        "Se dopo il cambio il PC non si avvia in modo stabile, nel BIOS scegli «Load Optimized Defaults» per tornare ai valori standard.".into(),
    ];
    if mismatch {
        it.state = "suggest".into();
        it.summary = "I moduli funzionano a una velocità inferiore a quella che dichiarano: il profilo XMP/EXPO del BIOS potrebbe essere spento.".into();
    } else if baseline {
        it.state = "info".into();
        it.summary = format!("La {kind} sta funzionando alla velocità standard del tipo di memoria. Se i tuoi moduli sono venduti come più veloci (controlla la sigla sull'etichetta o il codice qui sotto), il profilo XMP/EXPO nel BIOS è spento. Se è un portatile o un PC di serie, può essere normale.");
    } else if single {
        it.state = "info".into();
        it.summary = "La velocità è oltre lo standard, ma c'è un solo modulo: potresti avere più banda con due moduli uguali.".into();
    } else {
        it.state = "ok".into();
        it.summary = "La memoria lavora oltre la velocità standard: il profilo XMP/EXPO risulta già attivo o non serve.".into();
        it.steps.clear();
    }
    it
}

pub fn display_item(inv: &Inventory, scan: Result<Vec<DisplayInfo>, String>) -> TuneItem {
    let mut it = TuneItem { id: "display_refresh".into(), title: "Frequenza di aggiornamento dello schermo".into(), setting: Some("display_advanced".into()), ..Default::default() };
    if !inv.is_windows {
        it.state = "unavailable".into();
        it.summary = "Disponibile solo su Windows.".into();
        it.setting = None;
        return it;
    }
    it.steps = vec![
        "Apri Impostazioni → Sistema → Schermo → Schermo avanzate (il pulsante qui sotto ci va direttamente).".into(),
        "In «Scegli una frequenza di aggiornamento» seleziona il valore più alto indicato.".into(),
        "Conferma quando Windows lo chiede: se lo schermo diventa nero, dopo qualche secondo torna da solo al valore precedente.".into(),
        "Se il valore più alto non compare, controlla il cavo (meglio DisplayPort o HDMI 2.x) e la porta usata.".into(),
    ];
    match scan {
        Ok(list) if !list.is_empty() => {
            let mut below = false;
            for d in &list {
                let max = d.rates.iter().copied().max().unwrap_or(d.hz);
                let name = if d.name.is_empty() { d.device.clone() } else { format!("{} ({})", d.device, d.name) };
                if d.hz + 1 < max {
                    below = true;
                    it.evidence.push(format!("{name}: {}×{} a {} Hz, ma Windows elenca fino a {max} Hz a questa risoluzione.", d.w, d.h, d.hz));
                } else {
                    it.evidence.push(format!("{name}: {}×{} a {} Hz (il massimo elencato da Windows a questa risoluzione).", d.w, d.h, d.hz));
                }
            }
            if below {
                it.state = "suggest".into();
                it.summary = "Uno schermo non usa la frequenza più alta che Windows riconosce. A frequenza maggiore movimento e mouse risultano più fluidi, soprattutto nei giochi.".into();
            } else {
                it.state = "ok".into();
                it.summary = "Gli schermi usano già la frequenza più alta riconosciuta da Windows.".into();
                it.steps.clear();
                it.setting = None;
            }
        }
        other => {
            let why = match other {
                Err(e) => e,
                _ => "nessuno schermo restituito".into(),
            };
            let hz: Vec<u64> = inv.gpus.iter().filter_map(|g| g.refresh_hz).filter(|h| *h > 1).collect();
            it.state = "info".into();
            it.summary = if hz.is_empty() {
                format!("Non sono riuscito a leggere le frequenze dello schermo ({why}). Controllale in Impostazioni → Schermo → Schermo avanzate.")
            } else {
                format!("Windows indica {} Hz come frequenza attuale, ma non sono riuscito a leggere quelle supportate ({why}). Controlla in Impostazioni → Schermo → Schermo avanzate se il tuo schermo ne supporta una più alta.", hz.iter().map(|h| h.to_string()).collect::<Vec<_>>().join(" / "))
            };
        }
    }
    it
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{GpuInfo, MemoryInfo, RamModule};
    use serde_json::json;

    fn m(slot: &str, speed: u64, cfg: u64, t: u64) -> RamModule {
        RamModule { slot: slot.into(), capacity: Some(17_179_869_184), speed: Some(speed), configured: Some(cfg), part: "CMK32GX4M2D3600C18".into(), smbios_type: Some(t), ..Default::default() }
    }
    fn inv(mods: Vec<RamModule>, slots: u64) -> Inventory {
        Inventory { is_windows: true, memory: MemoryInfo { modules: mods, slots: Some(slots), ..Default::default() }, ..Default::default() }
    }

    #[test]
    fn ram_mismatch_is_a_suggestion_with_real_numbers() {
        let it = ram_item(&inv(vec![m("DIMM_A2", 3600, 2133, 26), m("DIMM_B2", 3600, 2133, 26)], 4));
        assert_eq!(it.state, "suggest");
        assert!(it.evidence[0].contains("funziona a 2133 MT/s") && it.evidence[0].contains("fino a 3600"));
        assert!(it.steps.iter().any(|s| s.contains("XMP")));
    }

    #[test]
    fn ram_at_baseline_is_info_not_an_accusation_and_fast_is_ok() {
        let base = ram_item(&inv(vec![m("A", 2133, 2133, 26), m("B", 2133, 2133, 26)], 4));
        assert_eq!(base.state, "info");
        assert!(base.summary.contains("Se è un portatile"));
        let ddr5_base = ram_item(&inv(vec![m("A", 4800, 4800, 34), m("B", 4800, 4800, 34)], 4));
        assert_eq!(ddr5_base.state, "info");
        let fast = ram_item(&inv(vec![m("A", 3600, 3600, 26), m("B", 3600, 3600, 26)], 4));
        assert_eq!(fast.state, "ok");
        assert!(fast.steps.is_empty());
        let single = ram_item(&inv(vec![m("A", 3600, 3600, 26)], 4));
        assert_eq!(single.state, "info");
        assert!(single.evidence.iter().any(|e| e.contains("doppio canale")));
    }

    #[test]
    fn ram_without_data_is_unavailable_not_invented() {
        let it = ram_item(&Inventory { is_windows: true, ..Default::default() });
        assert_eq!(it.state, "unavailable");
    }

    #[test]
    fn display_below_max_is_suggested_and_at_max_is_ok() {
        let v = json!({"displays": [{"device": "\\\\.\\DISPLAY1", "name": "Monitor generico", "w": 2560, "h": 1440, "hz": 60, "rates": [60, 120, 165], "max_any": 165}]});
        let list = parse_displays(&v);
        assert_eq!(list.len(), 1);
        let it = display_item(&inv(vec![], 0), Ok(list));
        assert_eq!(it.state, "suggest");
        assert!(it.evidence[0].contains("a 60 Hz") && it.evidence[0].contains("fino a 165 Hz"));
        assert_eq!(it.setting.as_deref(), Some("display_advanced"));
        let ok = parse_displays(&json!({"displays": [{"device": "D1", "name": "", "w": 1920, "h": 1080, "hz": 144, "rates": [60, 144]}]}));
        let it = display_item(&inv(vec![], 0), Ok(ok));
        assert_eq!(it.state, "ok");
        // un solo schermo con rates come numero singolo (PowerShell appiattisce gli array di un elemento)
        let one = parse_displays(&json!({"displays": [{"device": "D1", "w": 1920, "h": 1080, "hz": 60, "rates": 60}]}));
        assert_eq!(one[0].rates, vec![60]);
    }

    #[test]
    fn display_scan_failure_falls_back_to_current_rate_honestly() {
        let mut i = inv(vec![], 0);
        i.gpus = vec![GpuInfo { refresh_hz: Some(60), ..Default::default() }];
        let it = display_item(&i, Err("Add-Type bloccato".into()));
        assert_eq!(it.state, "info");
        assert!(it.summary.contains("60 Hz") && it.summary.contains("non sono riuscito"));
        assert_eq!(display_item(&Inventory::default(), Ok(vec![])).state, "unavailable");
    }
}
