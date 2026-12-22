//! Controllo automatico settimanale: quando tocca farlo e com'è andato. Legge soltanto, non applica né pulisce nulla.
//! Gira solo mentre Cobalto è aperto (anche solo come icona): se l'ora è passata a PC spento, si fa alla prima occasione.

use serde::{Deserialize, Serialize};

pub const CONFIG_KEY: &str = "auto_check_config";
pub const STATE_KEY: &str = "auto_check_state";
const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "AutoCheckConfig"))]
pub struct Config {
    pub enabled: bool,
    /// Come `Date.getDay()`: 0 = domenica … 6 = sabato.
    pub weekday: u8,
    /// Ora locale, 0–23.
    pub hour: u8,
}

impl Default for Config {
    fn default() -> Self {
        Config { enabled: false, weekday: 0, hour: 18 }
    }
}

impl Config {
    pub fn valid(&self) -> bool {
        self.weekday <= 6 && self.hour <= 23
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "AutoCheckLast"))]
pub struct Last {
    pub ts: i64,
    pub total: Option<u32>,
    /// Controlli da guardare, promemoria scaduti e pulizia utile (da mezzo GB in su).
    pub todo: u32,
    /// `null` = non misurabile qui.
    pub freeable_bytes: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "AutoCheckInfo"))]
pub struct Info {
    pub config: Config,
    pub last: Option<Last>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct State {
    /// Fin qui è tutto a posto: un orario precedente non si recupera (controllo già tentato, o scelta appena fatta).
    #[serde(default)]
    pub done_until_ms: i64,
    #[serde(default)]
    pub last: Option<Last>,
}

/// L'ultimo orario previsto non successivo ad adesso.
pub fn last_slot(cfg: &Config, now_ms: i64, tz_offset_min: i64) -> i64 {
    let local = now_ms + tz_offset_min * 60_000;
    let day = local.div_euclid(DAY_MS);
    // 1 gennaio 1970: giovedì (4).
    let weekday = (day + 4).rem_euclid(7);
    let back = (weekday - cfg.weekday as i64).rem_euclid(7);
    let mut slot = (day - back) * DAY_MS + cfg.hour as i64 * HOUR_MS;
    if slot > local {
        slot -= 7 * DAY_MS;
    }
    slot - tz_offset_min * 60_000
}

pub fn due(cfg: &Config, st: &State, now_ms: i64, tz_offset_min: i64) -> bool {
    cfg.enabled && cfg.valid() && last_slot(cfg, now_ms, tz_offset_min) > st.done_until_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    // Martedì 22-12-2026, 15:00 UTC = 16:00 in Italia.
    const NOW: i64 = 1_797_951_600_000;
    const IT: i64 = 60;

    fn cfg(weekday: u8, hour: u8) -> Config {
        Config { enabled: true, weekday, hour }
    }

    #[test]
    fn the_slot_is_in_local_time_and_never_in_the_future() {
        assert_eq!(last_slot(&cfg(2, 16), NOW, IT), NOW);
        assert_eq!(last_slot(&cfg(2, 17), NOW, IT), NOW - 7 * DAY_MS + HOUR_MS);
        assert_eq!(last_slot(&cfg(1, 16), NOW, IT), NOW - DAY_MS);
        assert_eq!(last_slot(&cfg(3, 16), NOW, IT), NOW - 6 * DAY_MS);
    }

    #[test]
    fn a_missed_check_runs_once_and_a_new_choice_does_not_start_at_once() {
        let c = cfg(1, 16);
        assert!(due(&c, &State { done_until_ms: NOW - 8 * DAY_MS, last: None }, NOW, IT), "perso a PC spento");
        let after = State { done_until_ms: NOW, last: None };
        assert!(!due(&c, &after, NOW + HOUR_MS, IT));
        assert!(due(&c, &after, NOW + 7 * DAY_MS, IT));
        assert!(!due(&Config { enabled: false, ..c }, &State::default(), NOW, IT));
    }
}
