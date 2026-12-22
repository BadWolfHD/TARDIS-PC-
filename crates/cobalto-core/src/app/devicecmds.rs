//! PC conosciuti, inventario, salute, verdetto, aggiornamenti in panoramica e promemoria di manutenzione.

use super::*;

#[derive(Deserialize)]
struct DeviceRenameArgs {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct DeviceSetPsuArgs {
    id: String,
    model: Option<String>,
    watts: Option<u64>,
}

#[derive(Deserialize)]
struct DeviceSetNotesArgs {
    id: String,
    notes: Option<String>,
}

#[derive(Deserialize)]
struct DeviceDeleteArgs {
    id: String,
}

#[derive(Deserialize)]
struct DeviceExportArgs {
    id: String,
}

#[derive(Deserialize)]
struct DeviceImportArgs {
    text: String,
}

#[derive(Deserialize)]
struct InventoryGetArgs {
    device_id: Option<String>,
}

#[derive(Deserialize)]
struct HealthGetArgs {
    device_id: Option<String>,
    #[serde(default)]
    save: bool,
}

#[derive(Deserialize)]
struct MaintenanceMarkArgs {
    id: String,
    date_ms: Option<i64>,
}

#[derive(Deserialize)]
struct MaintenanceClearArgs {
    id: String,
}

#[derive(Deserialize)]
struct HealthHistoryArgs {
    device_id: Option<String>,
    limit: Option<u64>,
}

#[derive(Deserialize)]
struct HealthConfigSetArgs {
    config: HealthConfig,
}

impl Core {
    pub(super) fn cmd_app_info(&self) -> Result<Value> {
        let (pm_ok, pm_note) = self.recorder.presentmon_status();
        let scan = self.st().scan_state.clone();
        Ok(json!({
            "version": APP_VERSION, "is_windows": cfg!(windows), "is_admin": self.is_admin, "powershell": self.ps.available(),
            "data_dir": self.paths.data_dir, "local_device_id": self.local.id, "scan_state": scan,
            "presentmon": { "available": pm_ok, "note": pm_note },
            "theme": self.db.setting_get("theme")?.unwrap_or_else(|| "dark".into()),
        }))
    }

    pub(super) fn cmd_devices_list(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.devices.list()?)?)
    }

    pub(super) fn cmd_device_rename(&self, a: &Value) -> Result<Value> {
        let p: DeviceRenameArgs = args(a)?;
        self.devices.rename(p.id.as_str(), p.name.as_str())?;
        Ok(json!(true))
    }

    pub(super) fn cmd_device_set_psu(&self, a: &Value) -> Result<Value> {
        let p: DeviceSetPsuArgs = args(a)?;
        self.devices.set_psu(p.id.as_str(), p.model.as_deref().unwrap_or(""), p.watts.map(|w| w as u32))?;
        Ok(json!(true))
    }

    pub(super) fn cmd_device_set_notes(&self, a: &Value) -> Result<Value> {
        let p: DeviceSetNotesArgs = args(a)?;
        self.devices.set_notes(p.id.as_str(), p.notes.as_deref().unwrap_or(""))?;
        Ok(json!(true))
    }

    pub(super) fn cmd_device_delete(&self, a: &Value) -> Result<Value> {
        let p: DeviceDeleteArgs = args(a)?;
        self.devices.delete(p.id.as_str())?;
        self.log.info("sistema", "Dispositivo importato eliminato");
        Ok(json!(true))
    }

    pub(super) fn cmd_device_export(&self, a: &Value) -> Result<Value> {
        let p: DeviceExportArgs = args(a)?;
        let now = now_ms();
        let id = p.id.as_str();
        let opt = if id == self.local.id { self.optimizer.history(100)? } else { vec![] };
        let text = self.devices.export_bundle(id, opt)?;
        let name: String = self.devices.get(id)?.map(|d| d.name).unwrap_or_default().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        std::fs::create_dir_all(&self.paths.exports_dir)?;
        let file = self.paths.exports_dir.join(format!("{}-{}.cobalto", if name.is_empty() { "PC".into() } else { name }, report::fmt_ts(now, 0).replace([' ', ':'], "-")));
        std::fs::write(&file, &text)?;
        self.log.info("sistema", &format!("Pacchetto esportato: {}", file.display()));
        Ok(json!({ "path": file, "bytes": text.len() }))
    }

    pub(super) fn cmd_device_import(&self, a: &Value) -> Result<Value> {
        let p: DeviceImportArgs = args(a)?;
        let d = self.devices.import_bundle(p.text.as_str())?;
        self.log.info("sistema", &format!("Pacchetto importato: {}", d.name));
        Ok(serde_json::to_value(d)?)
    }

    pub(super) fn cmd_inventory_get(&self, a: &Value) -> Result<Value> {
        let p: InventoryGetArgs = args(a)?;
        if let Some(id) = p.device_id.as_deref().filter(|id| *id != self.local.id) {
            return Ok(match self.devices.latest_snapshot(id)? {
                Some((ts, inv)) => json!({ "inventory": inv, "collected_ms": ts, "remote": true }),
                None => json!({ "inventory": null, "remote": true }),
            });
        }
        let st = self.st();
        let verdicts = st.inv.as_ref().map(|i| crate::diskverdict::verdicts(&i.disks, &crate::health::Thresholds::default())).unwrap_or_default();
        Ok(json!({ "inventory": st.inv, "collected_ms": st.inv.as_ref().map(|i| i.collected_ms), "remote": false, "scan_state": st.scan_state, "disk_verdicts": verdicts }))
    }

    pub(super) fn cmd_inventory_refresh(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(self.refresh_inventory()?)?)
    }

    pub(super) fn cmd_health_get(&self, a: &Value) -> Result<Value> {
        let p: HealthGetArgs = args(a)?;
        if let Some(id) = p.device_id.as_deref().filter(|id| *id != self.local.id) {
            let rows = self.devices.analyses(id, 1, true)?;
            return Ok(json!({ "report": rows.first().map(|r| r.report.clone()), "remote": true }));
        }
        let r = self.compute_health()?;
        if p.save {
            self.devices.save_analysis(&self.local.id, r.total, &serde_json::to_value(&r)?)?;
        }
        Ok(json!({ "report": r, "remote": false }))
    }

    pub(super) fn cmd_verdict_get(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let health = self.compute_health()?;
        let inv = self.inventory()?;
        // Ultima partita registrata, se c'è: serve solo per il giudizio sulla potenza.
        let last = match self.recorder.list(1)?.first().and_then(|r| r["id"].as_str().map(String::from)) {
            Some(id) => self.recorder.get(&id)?,
            None => None,
        };
        let diag: Option<crate::diagnose::Diagnosis> = match &last {
            Some(sess) => Some(serde_json::from_value(self.diagnose(sess)?).context("Diagnosi della partita non leggibile")?),
            None => None,
        };
        let session = match (&last, &diag) {
            (Some(sess), Some(d)) => Some(verdict::SessionInput { id: &sess.id, game: &sess.game, ended_ms: sess.ended_ms, summary: &sess.summary, diagnosis: d }),
            _ => None,
        };
        Ok(serde_json::to_value(verdict::build(&verdict::VerdictInput { health: &health, inv: &inv, session, now_ms: now_ms() }))?)
    }

    pub(super) fn cmd_updates_overview(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let health = self.compute_health()?;
        let inv = self.inventory()?;
        let (drv, upd) = {
            let st = self.st();
            (st.drivers.clone(), st.updates.clone())
        };
        Ok(serde_json::to_value(updates_overview::build(&inv, drv.as_ref(), upd.as_ref(), &health, now_ms()))?)
    }

    pub(super) fn maintenance_items(&self, now: i64) -> Vec<maintenance::Item> {
        maintenance::build(|k| self.db.setting_get(k).ok().flatten(), now, self.has_battery())
    }

    pub(super) fn cmd_maintenance_get(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(self.maintenance_items(now_ms()))?)
    }

    pub(super) fn cmd_maintenance_mark(&self, a: &Value) -> Result<Value> {
        let p: MaintenanceMarkArgs = args(a)?;
        self.require_local(a)?;
        let id = p.id.as_str();
        if !maintenance::is_known(id) {
            bail!("Voce di manutenzione sconosciuta.");
        }
        let now = now_ms();
        let when = match p.date_ms {
            Some(d) => maintenance::check_date(d, now).map_err(|e| anyhow!(e))?,
            None => now,
        };
        self.db.setting_set(&maintenance::key(id), &when.to_string())?;
        Ok(serde_json::to_value(self.maintenance_items(now))?)
    }

    pub(super) fn cmd_maintenance_clear(&self, a: &Value) -> Result<Value> {
        let p: MaintenanceClearArgs = args(a)?;
        self.require_local(a)?;
        let id = p.id.as_str();
        if !maintenance::is_known(id) {
            bail!("Voce di manutenzione sconosciuta.");
        }
        self.db.setting_set(&maintenance::key(id), "")?;
        Ok(serde_json::to_value(self.maintenance_items(now_ms()))?)
    }

    pub(super) fn cmd_health_history(&self, a: &Value) -> Result<Value> {
        let p: HealthHistoryArgs = args(a)?;
        let id = p.device_id.as_deref().unwrap_or(&self.local.id);
        Ok(serde_json::to_value(self.devices.analyses(id, p.limit.unwrap_or(60) as usize, false)?)?)
    }

    pub(super) fn cmd_health_config_get(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.health_cfg())?)
    }

    pub(super) fn cmd_health_config_set(&self, a: &Value) -> Result<Value> {
        let cfg = args::<HealthConfigSetArgs>(a)?.config;
        let w = &cfg.weights;
        if [w.hardware, w.temperature, w.performance, w.storage, w.software, w.security].iter().any(|x| !x.is_finite() || *x < 0.0 || *x > 100.0)
            || cfg.penalty_warning < 0.0
            || cfg.penalty_critical < cfg.penalty_warning
            || cfg.possible_factor < 0.0
            || cfg.possible_factor > 1.0
        {
            bail!("Valori fuori intervallo (pesi 0–100, penalità critica ≥ avviso, fattore «possibile» 0–1).");
        }
        self.db.setting_set("health_config", &serde_json::to_string(&cfg)?)?;
        Ok(json!(true))
    }

    pub(super) fn cmd_health_config_reset(&self) -> Result<Value> {
        self.db.setting_set("health_config", &serde_json::to_string(&HealthConfig::default())?)?;
        Ok(serde_json::to_value(HealthConfig::default())?)
    }
}
