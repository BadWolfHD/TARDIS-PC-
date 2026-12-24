//! Avvisi da mostrare come notifiche di Windows. Il nucleo decide cosa dire e quando; il guscio li mostra. Niente rete.

use crate::db::Db;
use anyhow::Result;

const DAY_MS: i64 = 86_400_000;
/// Un avviso su una situazione che dura (disco pieno, promemoria scaduto) torna al massimo una volta a settimana.
const REPEAT_MS: i64 = 7 * DAY_MS;

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    /// Pagina da aprire con un clic.
    pub hash: &'static str,
}

/// Se è passato abbastanza dall'ultimo avviso di questo tipo, segna adesso e risponde sì.
pub fn take_turn(db: &Db, kind: &str, now_ms: i64) -> Result<bool> {
    let key = format!("notice_last.{kind}");
    let last = db.setting_get(&key)?.and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    // Orologio spostato indietro: un valore nel futuro non deve zittire gli avvisi per sempre.
    if last <= now_ms && now_ms - last < REPEAT_MS {
        return Ok(false);
    }
    db.setting_set(&key, &now_ms.to_string())?;
    Ok(true)
}

/// Disco di sistema sotto il 10% libero.
pub fn disk_low(total: u64, free: u64) -> Option<Notice> {
    if total == 0 || free as f64 / total as f64 >= 0.10 {
        return None;
    }
    Some(Notice { title: "Disco quasi pieno".into(), body: format!("Sul disco di Windows restano {} liberi.", crate::optimizer::human(free)), hash: "#/tidy" })
}

pub fn maintenance_due(titles: &[String]) -> Option<Notice> {
    let first = titles.first()?;
    let body = if titles.len() == 1 { format!("{first}: è ora di rifarlo.") } else { format!("{first} e altre {} voci da rifare.", titles.len() - 1) };
    Some(Notice { title: "Promemoria di manutenzione".into(), body, hash: "#/maintenance" })
}

pub fn weekly(todo: u32) -> Notice {
    let (title, hash) = ("Controllo settimanale finito".to_string(), "#/dashboard");
    let body = match todo {
        0 => "Il tuo PC sta bene.".to_string(),
        1 => "C'è una cosa da guardare.".to_string(),
        n => format!("Ci sono {n} cose da guardare."),
    };
    Notice { title, body, hash }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_warning_does_not_come_back_every_day() {
        let db = Db::open_in_memory().unwrap();
        let t = 1_797_951_600_000;
        assert!(take_turn(&db, "disk", t).unwrap());
        assert!(!take_turn(&db, "disk", t + DAY_MS).unwrap());
        assert!(take_turn(&db, "maintenance", t).unwrap(), "ogni tipo ha il suo turno");
        assert!(take_turn(&db, "disk", t + REPEAT_MS).unwrap());
        assert!(take_turn(&db, "disk", t - DAY_MS).unwrap(), "orologio spostato indietro");
    }

    #[test]
    fn the_disk_warning_needs_a_real_measure() {
        assert!(disk_low(0, 0).is_none());
        assert!(disk_low(100, 10).is_none());
        assert!(disk_low(100, 9).is_some());
    }
}
