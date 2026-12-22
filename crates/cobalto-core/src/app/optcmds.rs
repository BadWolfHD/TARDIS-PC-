//! Ottimizzazione, backup, elenchi di Windows, driver e aggiornamenti.

use super::*;

#[derive(Deserialize)]
struct OptimizerApplyArgs {
    action_id: String,
    #[serde(default)]
    confirmed: bool,
    #[serde(default)]
    restore_point: bool,
    target: Option<String>,
}

#[derive(Deserialize)]
struct OptimizerRestoreArgs {
    backup_id: String,
}

#[derive(Deserialize)]
struct OptimizerHistoryArgs {
    limit: Option<u64>,
}

#[derive(Deserialize)]
struct CloseProcessArgs {
    name: String,
    #[serde(default)]
    confirmed: bool,
}

#[derive(Deserialize)]
struct StorageAnalyzeArgs {
    path: Option<String>,
}

#[derive(Deserialize)]
struct StabilityScanArgs {
    days: Option<u64>,
}

impl Core {
    pub(super) fn cmd_optimizer_scan(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(self.optimizer.scan(&self.inventory()?))?)
    }

    pub(super) fn cmd_optimizer_apply(&self, a: &Value) -> Result<Value> {
        let p: OptimizerApplyArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("Serve la conferma esplicita dell'utente per applicare una modifica.");
        }
        let rp = self.restore_point_if(p.restore_point, "prima di una ottimizzazione")?;
        let mut out = self.optimizer.apply(p.action_id.as_str(), p.target.as_deref(), true)?;
        if let Some(r) = rp {
            out.details.insert(0, format!("Punto di ripristino: {}", r.message));
        }
        Ok(serde_json::to_value(out)?)
    }

    pub(super) fn cmd_optimizer_restore(&self, a: &Value) -> Result<Value> {
        let p: OptimizerRestoreArgs = args(a)?;
        self.require_local(a)?;
        let id = p.backup_id.as_str();
        if let Some(b) = self.backups.get(id)? {
            if let Some(r) = self.restore_game_backup(&b)? {
                return Ok(r);
            }
        }
        Ok(serde_json::to_value(self.optimizer.restore(id)?)?)
    }

    pub(super) fn cmd_care_guides(&self) -> Result<Value> {
        Ok(serde_json::to_value(crate::care::visible(self.has_battery()))?)
    }

    pub(super) fn cmd_optimizer_history(&self, a: &Value) -> Result<Value> {
        let p: OptimizerHistoryArgs = args(a)?;
        Ok(json!(self.optimizer.history(p.limit.unwrap_or(100) as usize)?))
    }

    pub(super) fn cmd_backups_list(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.backups.list(&self.local.id, 200)?)?)
    }

    pub(super) fn cmd_close_process(&self, a: &Value) -> Result<Value> {
        let p: CloseProcessArgs = args(a)?;
        self.require_local(a)?;
        Ok(serde_json::to_value(self.optimizer.close_process(p.name.as_str(), p.confirmed)?)?)
    }

    pub(super) fn cmd_startup_list(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(lists::list_startup(&self.ps)?)?)
    }

    pub(super) fn cmd_services_list(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(lists::list_services(&self.ps)?)?)
    }

    pub(super) fn cmd_apps_list(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(lists::list_apps(&self.ps)?)?)
    }

    pub(super) fn cmd_storage_analyze(&self, a: &Value) -> Result<Value> {
        let p: StorageAnalyzeArgs = args(a)?;
        self.require_local(a)?;
        let p = match p.path.as_deref() {
            Some(p) if !p.is_empty() => PathBuf::from(p),
            _ => PathBuf::from(std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default()),
        };
        Ok(serde_json::to_value(storage::analyze(&p, Duration::from_secs(25))?)?)
    }

    pub(super) fn cmd_drivers_scan(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(self.scan_drivers()?)?)
    }

    pub(super) fn cmd_drivers_get(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.st().drivers.clone())?)
    }

    pub(super) fn cmd_updates_check(&self, a: &Value) -> Result<Value> {
        let now = now_ms();
        self.require_local(a)?;
        if !self.ps.available() {
            bail!("La ricerca di aggiornamenti è disponibile solo su Windows.");
        }
        self.log.info("sistema", "Ricerca aggiornamenti su Windows Update (nessun download)");
        let v = self.ps.run_json(&scripts::WINUPDATE, None, Duration::from_secs(240))?;
        let u = drivers::parse_update_scan(&v, now);
        self.st().updates = Some(u.clone());
        Ok(serde_json::to_value(u)?)
    }

    pub(super) fn cmd_updates_get(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.st().updates.clone())?)
    }

    pub(super) fn cmd_stability_scan(&self, a: &Value) -> Result<Value> {
        let p: StabilityScanArgs = args(a)?;
        self.require_local(a)?;
        Ok(serde_json::to_value(self.scan_stability(p.days.unwrap_or(30).clamp(1, 90) as u32)?)?)
    }

    pub(super) fn cmd_stability_get(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.st().stability.clone())?)
    }
}
