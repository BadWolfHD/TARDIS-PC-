//! Manutenzione: un promemoria che compili tu.
//!
//! Cobalto non può sapere se hai pulito il PC o fatto un backup: quindi non lo indovina.
//! Tu segni quando l'hai fatto; Cobalto ti ricorda quando passa il tempo indicato.
//! I dati restano solo su questo PC (tabella delle impostazioni) e non vengono inviati altrove.
//! Se non hai mai segnato una voce, non c'è nessun promemoria: non sappiamo se sia da fare.

use serde::{Deserialize, Serialize};

const MONTH_MS: f64 = 30.4375 * 86_400_000.0;
const DAY_MS: i64 = 86_400_000;
/// 1 gennaio 2000: prima di questa data un valore è certamente un errore.
const MIN_DATE_MS: i64 = 946_684_800_000;

/// (id, titolo, frase di aiuto, mesi dopo i quali ricordarlo)
pub const ITEMS: [(&str, &str, &str, u32); 5] = [
    ("dust", "Ventole e filtri", "Pulizia dalla polvere di ventole, dissipatori e filtri del case.", 6),
    ("paste", "Pasta termica del processore", "Si rifà solo se le temperature salgono: il promemoria serve a ricordarti di controllarle.", 12),
    ("backup", "Backup dei dati", "Una copia dei file importanti su un altro disco o servizio.", 6),
    ("updates", "Controllo di BIOS e driver", "Guarda se il produttore ha novità che ti riguardano.", 12),
    ("battery", "Controllo batteria", "Guarda quanta capacità è rimasta e come la carichi (solo portatili).", 3),
];

/// Voci che hanno senso solo su un portatile.
pub const LAPTOP_ONLY: [&str; 1] = ["battery"];

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "MaintItem"))]
pub struct Item {
    #[cfg_attr(test, ts(type = "\"dust\" | \"paste\" | \"backup\" | \"updates\" | \"battery\""))]
    pub id: String,
    pub title: String,
    pub hint: String,
    /// Dopo quanti mesi dall'ultima volta compare il promemoria.
    pub months: u32,
    pub last_ms: Option<i64>,
    /// Quando scade il promemoria (solo se hai segnato una data).
    pub due_ms: Option<i64>,
    /// Mesi passati dall'ultima volta.
    pub months_ago: Option<f64>,
    /// "never" (mai segnata: nessun promemoria) | "ok" | "due"
    #[cfg_attr(test, ts(type = "\"never\" | \"ok\" | \"due\""))]
    pub state: String,
}

pub fn key(id: &str) -> String {
    format!("maint.{id}")
}

pub fn is_known(id: &str) -> bool {
    ITEMS.iter().any(|i| i.0 == id)
}

/// Legge il valore salvato: vuoto o non valido = nessuna data.
pub fn parse(value: Option<&str>) -> Option<i64> {
    value.and_then(|v| v.trim().parse::<i64>().ok()).filter(|d| *d >= MIN_DATE_MS)
}

/// Controlla la data scelta: non prima del 2000, non nel futuro (con un giorno di tolleranza per il fuso orario).
pub fn check_date(date_ms: i64, now_ms: i64) -> Result<i64, String> {
    if date_ms < MIN_DATE_MS {
        return Err("La data è troppo vecchia.".into());
    }
    if date_ms > now_ms + DAY_MS {
        return Err("La data non può essere nel futuro.".into());
    }
    Ok(date_ms.min(now_ms))
}

/// `has_battery`: `Some(false)` = desktop sicuro → le voci solo-portatile non si mostrano; `None` = non lo sappiamo → si mostrano.
pub fn build(get: impl Fn(&str) -> Option<String>, now_ms: i64, has_battery: Option<bool>) -> Vec<Item> {
    ITEMS
        .iter()
        .filter(|(id, ..)| has_battery != Some(false) || !LAPTOP_ONLY.contains(id))
        .map(|(id, title, hint, months)| {
            let last = parse(get(&key(id)).as_deref());
            let due = last.map(|l| l + (*months as f64 * MONTH_MS) as i64);
            let state = match due {
                None => "never",
                Some(d) if now_ms >= d => "due",
                Some(_) => "ok",
            };
            Item {
                id: (*id).into(),
                title: (*title).into(),
                hint: (*hint).into(),
                months: *months,
                last_ms: last,
                due_ms: due,
                months_ago: last.map(|l| ((now_ms - l) as f64 / MONTH_MS).max(0.0)),
                state: state.into(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const NOW: i64 = 1_797_638_400_000; // 19-12-2026

    fn store(pairs: &[(&str, i64)]) -> HashMap<String, String> {
        pairs.iter().map(|(id, ms)| (key(id), ms.to_string())).collect()
    }
    fn run(m: &HashMap<String, String>) -> Vec<Item> {
        build(|k| m.get(k).cloned(), NOW, None)
    }
    fn get<'a>(v: &'a [Item], id: &str) -> &'a Item {
        v.iter().find(|i| i.id == id).unwrap()
    }

    #[test]
    fn never_marked_gives_no_reminder() {
        let v = run(&HashMap::new());
        assert_eq!(v.len(), 5);
        assert!(v.iter().all(|i| i.state == "never" && i.last_ms.is_none() && i.due_ms.is_none() && i.months_ago.is_none()));
    }

    #[test]
    fn due_after_the_interval() {
        let m = store(&[("dust", NOW - (7.0 * MONTH_MS) as i64), ("backup", NOW - (5.0 * MONTH_MS) as i64), ("paste", NOW - (7.0 * MONTH_MS) as i64)]);
        let v = run(&m);
        assert_eq!(get(&v, "dust").state, "due"); // 6 mesi
        assert_eq!(get(&v, "backup").state, "ok");
        assert_eq!(get(&v, "paste").state, "ok"); // 12 mesi
        assert!((get(&v, "dust").months_ago.unwrap() - 7.0).abs() < 0.01);
    }

    #[test]
    fn junk_values_are_ignored() {
        let mut m = HashMap::new();
        m.insert(key("dust"), "abc".to_string());
        m.insert(key("backup"), "".to_string());
        m.insert(key("paste"), "12".to_string());
        assert!(run(&m).iter().all(|i| i.state == "never"));
    }

    #[test]
    fn date_checks() {
        assert_eq!(check_date(NOW - 1000, NOW), Ok(NOW - 1000));
        assert!(check_date(NOW + 3 * DAY_MS, NOW).is_err());
        assert!(check_date(1000, NOW).is_err());
        // un giorno di tolleranza per il fuso orario, ma mai oltre «adesso»
        assert_eq!(check_date(NOW + DAY_MS / 2, NOW), Ok(NOW));
    }

    #[test]
    fn battery_reminder_is_hidden_on_desktops_only() {
        let none = |_: &str| None;
        assert!(build(none, NOW, Some(false)).iter().all(|i| i.id != "battery"));
        assert!(build(none, NOW, Some(true)).iter().any(|i| i.id == "battery"));
        // Se non sappiamo se è un portatile, non si nasconde nulla.
        assert!(build(none, NOW, None).iter().any(|i| i.id == "battery"));
        assert_eq!(build(none, NOW, Some(false)).len(), 4);
    }

    #[test]
    fn only_known_ids() {
        assert!(is_known("dust") && is_known("updates"));
        assert!(!is_known("../x") && !is_known(""));
    }
}
