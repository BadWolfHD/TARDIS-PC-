//! Monitoraggio dal vivo, sensori e impostazioni.

use super::*;

#[derive(Deserialize)]
struct LiveHistoryArgs {
    window_secs: Option<u64>,
    max_points: Option<u64>,
}

#[derive(Deserialize)]
struct LiveExtremesArgs {
    window_secs: Option<u64>,
    since_ms: Option<i64>,
}

#[derive(Deserialize)]
struct LiveExportCsvArgs {
    window_secs: Option<u64>,
    since_ms: Option<i64>,
    tz_offset_min: Option<i64>,
}

#[derive(Deserialize)]
struct LiveStatsArgs {
    window_secs: Option<u64>,
}

#[derive(Deserialize)]
struct SettingsSetArgs {
    key: String,
    value: String,
}

impl Core {
    pub(super) fn cmd_live_latest(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.monitor.latest())?)
    }

    pub(super) fn cmd_live_history(&self, a: &Value) -> Result<Value> {
        let p: LiveHistoryArgs = args(a)?;
        Ok(serde_json::to_value(self.monitor.history(p.window_secs.unwrap_or(300), p.max_points.unwrap_or(300) as usize))?)
    }

    pub(super) fn cmd_live_extremes(&self, a: &Value) -> Result<Value> {
        let p: LiveExtremesArgs = args(a)?;
        Ok(serde_json::to_value(crate::monitor::extremes_of(&self.monitor.history_range(p.window_secs.unwrap_or(300), p.since_ms)))?)
    }

    pub(super) fn cmd_live_export_csv(&self, a: &Value) -> Result<Value> {
        let p: LiveExportCsvArgs = args(a)?;
        self.require_local(a)?;
        let pts = self.monitor.history_range(p.window_secs.unwrap_or(300), p.since_ms);
        if pts.is_empty() {
            bail!("Non ci sono ancora misure da salvare in questa finestra.");
        }
        let tz = p.tz_offset_min.unwrap_or(0);
        std::fs::create_dir_all(&self.paths.exports_dir)?;
        let filename = format!("Cobalto_misure_{}.csv", report::fmt_ts_secs(now_ms(), tz).replace([' ', ':'], "-"));
        let path = self.paths.exports_dir.join(&filename);
        std::fs::write(&path, crate::monitor::to_csv(&pts, tz))?;
        self.log.info("sistema", &format!("Misure del monitor salvate in CSV: {} ({} righe)", path.display(), pts.len()));
        Ok(json!({ "path": path, "filename": filename, "rows": pts.len() }))
    }

    pub(super) fn cmd_live_stats(&self, a: &Value) -> Result<Value> {
        let p: LiveStatsArgs = args(a)?;
        Ok(serde_json::to_value(self.monitor.stats(p.window_secs.unwrap_or(300)))?)
    }

    pub(super) fn cmd_top_processes(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.monitor.top_processes())?)
    }

    pub(super) fn cmd_sensors_status(&self) -> Result<Value> {
        let inv = self.st().inv.clone().unwrap_or_default();
        let slow = self.monitor.latest().and_then(|l| l.gpus.first().map(|g| (g.temp_slowdown_c, g.temp_max_operating_c))).unwrap_or((None, None));
        Ok(json!({ "status": self.hub.status(), "cpu_profile": thermal::cpu_profile(&inv.cpu.name), "gpu_profile": thermal::gpu_profile(slow.0, slow.1), "cpu_temp": self.hub.cpu_temp() }))
    }

    pub(super) fn cmd_settings_get(&self) -> Result<Value> {
        let mut m = serde_json::Map::new();
        for (k, v) in self.db.settings_all()? {
            if k != "health_config" {
                m.insert(k, json!(v));
            }
        }
        Ok(Value::Object(m))
    }

    pub(super) fn cmd_settings_set(&self, a: &Value) -> Result<Value> {
        let p: SettingsSetArgs = args(a)?;
        let (k, v) = (p.key.as_str(), p.value.as_str());
        let ok = match k {
            "theme" => matches!(v, "dark" | "light"),
            "anim" => matches!(v, "vivid" | "calm"),
            "monitor_window" => matches!(v, "300" | "900" | "3600" | "0"),
            "steam_requirements_optin" | "learn_hints" | "tutorial_done" | "home_intro_dismissed" | "tray_enabled" | "close_to_tray" | "notify_enabled" | "overlay_hotkey" => matches!(v, "0" | "1"),
            "overlay_corner" => matches!(v, "tl" | "tr" | "bl" | "br"),
            "crashfix_done" => crashfix_done_valid(v),
            "dashboard_sections" => v.len() <= 64 && v.split(',').all(|x| matches!(x, "improve" | "live" | "disks" | "procs" | "unavail" | "none")),
            _ => false,
        };
        if !ok {
            bail!("Impostazione o valore non valido.");
        }
        self.db.setting_set(k, v)?;
        Ok(json!(true))
    }
}
