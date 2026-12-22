//! Lavoro in sottofondo a intervalli: controllo settimanale e avvisi. Il guscio chiama `background_tick` ogni minuto.

use super::*;
use crate::autocheck::{self, Config, Info, Last};
use crate::notices::{self, Notice};

const CLEAN_WORTH: u64 = 512 * 1024 * 1024;

impl Core {
    /// Impostazione sì/no («1»/«0»); se manca o non si legge vale `default`.
    pub fn flag(&self, key: &str, default: bool) -> bool {
        self.db.setting_get(key).ok().flatten().map(|v| v == "1").unwrap_or(default)
    }

    fn auto_config(&self) -> Config {
        self.db.setting_get(autocheck::CONFIG_KEY).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn auto_state(&self) -> autocheck::State {
        self.db.setting_get(autocheck::STATE_KEY).ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub(super) fn cmd_auto_check_get(&self) -> Result<Value> {
        Ok(serde_json::to_value(Info { config: self.auto_config(), last: self.auto_state().last })?)
    }

    pub(super) fn cmd_auto_check_set(&self, a: &Value) -> Result<Value> {
        let c: Config = args(a)?;
        if !c.valid() {
            bail!("Giorno o ora non validi.");
        }
        // Una scelta nuova vale dal prossimo orario: non fa partire subito il controllo di un orario già passato.
        let st = autocheck::State { done_until_ms: now_ms(), ..self.auto_state() };
        self.db.setting_set(autocheck::STATE_KEY, &serde_json::to_string(&st)?)?;
        self.db.setting_set(autocheck::CONFIG_KEY, &serde_json::to_string(&c)?)?;
        self.cmd_auto_check_get()
    }

    /// Si gioca, si registra o c'è un lavoro lungo: né controlli né avvisi.
    fn do_not_disturb(&self) -> bool {
        self.recorder.status().active || self.gamemode_active() || self.jobs.busy() || self.st().scan_state.values().any(|s| s == "running")
    }

    pub fn background_tick(&self) -> Vec<Notice> {
        if self.do_not_disturb() {
            return vec![];
        }
        let mut out = vec![];
        let now = now_ms();
        if autocheck::due(&self.auto_config(), &self.auto_state(), now, crate::winsys::local_offset_min()) {
            match self.auto_check_run(now) {
                Ok(l) => out.push(notices::weekly(l.todo)),
                Err(e) => self.log.info("sistema", &format!("Controllo settimanale non riuscito: {e:#}")),
            }
        }
        if !self.flag("notify_enabled", true) {
            return vec![];
        }
        let mut offer = |kind: &str, n: Option<Notice>| {
            if let Some(n) = n {
                match notices::take_turn(&self.db, kind, now) {
                    Ok(true) => out.push(n),
                    Ok(false) => {}
                    Err(e) => self.log.info("sistema", &format!("Avviso non registrato: {e:#}")),
                }
            }
        };
        offer("disk", crate::monitor::system_disk().and_then(|(total, free)| notices::disk_low(total, free)));
        let due: Vec<String> = self.maintenance_items(now).into_iter().filter(|m| m.state == "due").map(|m| m.title).collect();
        offer("maintenance", notices::maintenance_due(&due));
        out
    }

    /// Gli stessi dati di «Controlla il PC», in sola lettura. Un tentativo per orario, anche se non riesce.
    fn auto_check_run(&self, now: i64) -> Result<Last> {
        let mut st = self.auto_state();
        st.done_until_ms = now;
        self.db.setting_set(autocheck::STATE_KEY, &serde_json::to_string(&st)?)?;
        self.log.info("sistema", "Controllo settimanale (sola lettura)");
        self.refresh_inventory()?;
        let r = self.compute_health()?;
        self.devices.save_analysis(&self.local.id, r.total, &serde_json::to_value(&r)?)?;
        let freeable_bytes = if cfg!(windows) { Some(self.freeable_bytes()?) } else { None };
        let checks = r.categories.iter().flat_map(|c| &c.checks).filter(|c| matches!(c.status, health::CheckStatus::Warning | health::CheckStatus::Critical)).count();
        let maint = self.maintenance_items(now).iter().filter(|m| m.state == "due").count();
        let clean = usize::from(freeable_bytes.unwrap_or(0) >= CLEAN_WORTH);
        let last = Last { ts: now, total: r.total, todo: (checks + maint + clean) as u32, freeable_bytes };
        st.last = Some(last.clone());
        self.db.setting_set(autocheck::STATE_KEY, &serde_json::to_string(&st)?)?;
        Ok(last)
    }

    /// Come la Home: le voci già spuntate che si possono pulire con i diritti attuali.
    fn freeable_bytes(&self) -> Result<u64> {
        self.cmd_clean_scan(&json!({}))?;
        let st = self.st();
        let entries = st.clean_cache.as_ref().map(|c| c.1.as_slice()).unwrap_or_default();
        Ok(entries.iter().filter(|e| e.selected && e.available && (self.is_admin || !e.needs_admin)).filter_map(|e| e.bytes).sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missed_weekly_check_runs_once_and_respects_the_users_choices() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        assert!(core.dispatch("auto_check_set", &json!({ "enabled": true, "weekday": 7, "hour": 9 })).is_err());
        core.dispatch("auto_check_set", &json!({ "enabled": true, "weekday": 1, "hour": 9 })).unwrap();
        let last = || core.dispatch("auto_check_get", &json!({})).unwrap()["last"].clone();
        core.background_tick();
        assert!(last().is_null(), "attivarlo non lo fa partire subito");
        // Come se il PC fosse rimasto spento per due settimane.
        core.db.setting_set(autocheck::STATE_KEY, "{}").unwrap();
        core.dispatch("gamemode_start", &json!({ "confirmed": true })).unwrap();
        assert!(core.background_tick().is_empty() && last().is_null(), "mai mentre si gioca");
        core.dispatch("gamemode_stop", &json!({})).unwrap();
        assert!(core.background_tick().iter().any(|n| n.title.contains("settimanale")));
        let first = last()["ts"].clone();
        assert!(first.is_i64());
        assert!(!core.background_tick().iter().any(|n| n.title.contains("settimanale")));
        assert_eq!(last()["ts"], first);
    }

    #[test]
    fn notices_can_be_switched_off() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let old = now_ms() - 400 * 86_400_000;
        core.dispatch("maintenance_mark", &json!({ "id": "dust", "date_ms": old })).unwrap();
        core.dispatch("settings_set", &json!({ "key": "notify_enabled", "value": "0" })).unwrap();
        assert!(core.background_tick().is_empty());
        core.dispatch("settings_set", &json!({ "key": "notify_enabled", "value": "1" })).unwrap();
        assert!(core.background_tick().iter().any(|n| n.hash == "#/maintenance"));
    }
}
