//! Modalità gioco: chiude i programmi che l'utente ha spuntato e, se vuole, passa al piano «Prestazioni elevate».
//! Qui ci sono i tipi e le regole; i comandi stanno in `app/gamemodecmds.rs`.
//!
//! * Si propongono solo programmi noti che possono disturbare un gioco, mai Windows, sicurezza, driver o programmi sconosciuti.
//! * Già spuntato c'è solo ciò che si può chiudere senza perdere nulla; per il resto si dice cosa succede.
//! * Lo stato resta salvato: se Cobalto si chiude a modalità attiva, al riavvio il piano torna quello di prima.

use crate::model::{Inventory, ProcInfo};
use crate::optimizer::HIGH_PERF;
use serde::{Deserialize, Serialize};

/// Programma che si può chiudere prima di giocare.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "GameModeProc"))]
pub struct Proc {
    pub name: String,
    pub class: String,
    pub count: u32,
    pub cpu_pct: f32,
    pub mem_mb: f64,
    /// Già spuntato nella proposta.
    pub suggested: bool,
    /// Cosa si perde chiudendolo: va mostrato accanto alla voce.
    pub warning: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "GameModePlan"))]
pub struct PlanChange {
    pub current: String,
    pub target: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "GameModePreview"))]
pub struct Preview {
    pub close: Vec<Proc>,
    pub power_plan: Option<PlanChange>,
    /// Perché il piano non si può cambiare, quando `power_plan` è `null`.
    pub power_plan_note: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "GameModeStart"))]
pub struct Started {
    /// Quanti programmi sono stati chiusi (non quanti processi).
    pub closed: u32,
    pub failed: Vec<String>,
    pub power_plan_changed: bool,
    /// Se il cambio di piano era richiesto e non è riuscito.
    pub power_plan_error: Option<String>,
    pub started_ms: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "GameModeStop"))]
pub struct Stopped {
    pub restored_power_plan: bool,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "GameModeStatus"))]
pub struct Status {
    pub active: bool,
    pub started_ms: Option<i64>,
    pub closed: Vec<String>,
    pub power_plan_changed: bool,
}

/// Ciò che serve per tornare indietro (impostazione `gamemode_state`).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Saved {
    pub started_ms: i64,
    pub closed: Vec<String>,
    pub power_backup: Option<String>,
}

pub const STATE_KEY: &str = "gamemode_state";

/// `None` = classe che la modalità gioco non tocca; altrimenti (già spuntato, avviso).
fn class_rule(class: &str) -> Option<(bool, Option<&'static str>)> {
    match class {
        "sync" => Some((true, None)),
        "overlay" => Some((false, Some("Se sta registrando perdi la registrazione; se regola le ventole, tornano automatiche."))),
        "communication" => Some((false, Some("Esci da chat e chiamate vocali."))),
        "launcher" => Some((false, Some("I giochi avviati da qui possono chiudersi o non partire."))),
        "peripheral" => Some((false, Some("Luci, macro e profili di mouse e tastiera possono smettere di funzionare."))),
        _ => None,
    }
}

pub fn candidates(procs: &[ProcInfo]) -> Vec<Proc> {
    let mut v: Vec<Proc> = procs
        .iter()
        .filter(|p| p.closable)
        .filter_map(|p| {
            let (suggested, warning) = class_rule(&p.class)?;
            Some(Proc { name: p.name.clone(), class: p.class.clone(), count: p.count, cpu_pct: p.cpu_pct, mem_mb: p.mem_mb, suggested, warning: warning.map(String::from) })
        })
        .collect();
    v.sort_by(|a, b| b.suggested.cmp(&a.suggested).then(b.mem_mb.total_cmp(&a.mem_mb)));
    v
}

/// Il cambio di piano possibile, oppure perché non c'è. Mai sui portatili: calore e batteria.
pub fn power_change(inv: &Inventory) -> Result<PlanChange, String> {
    let p = &inv.power;
    let target = p.plans.iter().find(|x| x.guid.eq_ignore_ascii_case(HIGH_PERF));
    if p.active_guid.is_empty() {
        return Err("Non riesco a leggere il piano di alimentazione.".into());
    }
    if p.has_battery != Some(false) {
        return Err("Sui portatili il piano non si tocca: aumenterebbe calore e consumo della batteria.".into());
    }
    if p.active_guid.eq_ignore_ascii_case(HIGH_PERF) {
        return Err("Il piano «Prestazioni elevate» è già attivo.".into());
    }
    match target {
        Some(t) => Ok(PlanChange { current: p.active_name.clone(), target: t.name.clone() }),
        None => Err("Su questo PC il piano «Prestazioni elevate» non c'è.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PowerInfo, PowerPlan};

    fn p(name: &str, class: &str, closable: bool) -> ProcInfo {
        ProcInfo { name: name.into(), class: class.into(), closable, count: 1, ..Default::default() }
    }

    #[test]
    fn only_known_disturbers_are_offered_and_nothing_risky_is_preselected() {
        let v = candidates(&[
            p("svchost.exe", "system", false),
            p("lavoro.exe", "other", true),
            p("cs2.exe", "game", true),
            p("chrome.exe", "browser", true),
            p("steam.exe", "launcher", true),
            p("obs64.exe", "overlay", true),
            p("discord.exe", "communication", true),
            p("lghub.exe", "peripheral", true),
            p("onedrive.exe", "sync", true),
        ]);
        let on: Vec<&str> = v.iter().filter(|x| x.suggested).map(|x| x.name.as_str()).collect();
        assert_eq!(on, ["onedrive.exe"]);
        assert_eq!(v.len(), 5);
        assert!(v.iter().filter(|x| !x.suggested).all(|x| x.warning.is_some()));
    }

    #[test]
    fn the_power_plan_changes_only_on_a_desktop_that_has_the_plan() {
        let plans = vec![PowerPlan { guid: "b".into(), name: "Bilanciato".into() }, PowerPlan { guid: HIGH_PERF.to_uppercase(), name: "Prestazioni elevate".into() }];
        let mut inv = Inventory { power: PowerInfo { active_guid: "b".into(), active_name: "Bilanciato".into(), plans, has_battery: Some(false) }, ..Default::default() };
        assert_eq!(power_change(&inv).unwrap().target, "Prestazioni elevate");
        inv.power.has_battery = Some(true);
        assert!(power_change(&inv).is_err());
        inv.power.has_battery = None;
        assert!(power_change(&inv).is_err(), "nel dubbio non si tocca");
        inv.power.has_battery = Some(false);
        inv.power.active_guid = HIGH_PERF.into();
        assert!(power_change(&inv).is_err());
    }
}
