//! Giochi rilevati, sessioni registrate e League of Legends.

use super::*;

#[derive(Deserialize)]
struct GameRequirementsArgs {
    app_id: String,
    #[serde(default)]
    consent: bool,
}

#[derive(Deserialize)]
struct SessionStartArgs {
    game: String,
    process: String,
    label: Option<String>,
}

#[derive(Deserialize)]
struct SessionListArgs {
    limit: Option<u64>,
}

#[derive(Deserialize)]
struct SessionGetArgs {
    id: String,
}

#[derive(Deserialize)]
struct SessionDeleteArgs {
    id: String,
}

#[derive(Deserialize)]
struct LolCleanLogsArgs {
    #[serde(default)]
    confirmed: bool,
}

impl Core {
    pub(super) fn cmd_games_list(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(games::detect(&Roots::from_env(self.volume_roots())))?)
    }

    pub(super) fn cmd_game_requirements(&self, a: &Value) -> Result<Value> {
        let p: GameRequirementsArgs = args(a)?;
        if !p.consent || self.db.setting_get("steam_requirements_optin")?.as_deref() != Some("1") {
            bail!("Serve il consenso: la ricerca invia a Steam solo il numero dell'app. Attivalo nelle Impostazioni e conferma.");
        }
        let id = p.app_id.as_str();
        let v = self.ps.run_json(&scripts::STEAMREQ, Some(&json!({ "app_id": id })), Duration::from_secs(30))?;
        Ok(serde_json::to_value(games::parse_steam_requirements(&v["raw"], id))?)
    }

    pub(super) fn cmd_session_start(&self, a: &Value) -> Result<Value> {
        let p: SessionStartArgs = args(a)?;
        self.require_local(a)?;
        Ok(json!({ "id": self.recorder.start(p.game.as_str(), p.process.as_str(), p.label.as_deref().unwrap_or(""))? }))
    }

    pub(super) fn cmd_session_status(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.recorder.status())?)
    }

    pub(super) fn cmd_session_stop(&self) -> Result<Value> {
        let gpus = self.st().inv.as_ref().map(|i| i.gpus.clone()).unwrap_or_default();
        let sess = self.recorder.stop(&gpus)?;
        let d = self.build_diagnosis(&sess.summary, true)?;
        self.db.cache_set(&format!("diag:{}", sess.id), &serde_json::to_string(&d)?)?;
        Ok(json!({ "session": sess, "diagnosis": d }))
    }

    pub(super) fn cmd_session_list(&self, a: &Value) -> Result<Value> {
        let p: SessionListArgs = args(a)?;
        Ok(json!(self.recorder.list(p.limit.unwrap_or(50) as usize)?))
    }

    pub(super) fn cmd_session_get(&self, a: &Value) -> Result<Value> {
        let p: SessionGetArgs = args(a)?;
        let sess = self.recorder.get(p.id.as_str())?.ok_or_else(|| anyhow!("Sessione non trovata."))?;
        let d = self.diagnose(&sess)?;
        Ok(json!({ "session": sess, "diagnosis": d }))
    }

    pub(super) fn cmd_session_delete(&self, a: &Value) -> Result<Value> {
        let p: SessionDeleteArgs = args(a)?;
        self.recorder.delete(p.id.as_str())?;
        Ok(json!(true))
    }

    pub(super) fn cmd_lol_analyze(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let r = self.analyze_lol();
        let procs = lol::check_processes(&self.running_counts());
        let plan = lol::repair_plan(&r, &procs, self.lol_running());
        Ok(json!({ "report": r, "processes": procs, "plan": plan, "running": self.lol_running() }))
    }

    pub(super) fn cmd_lol_clean_logs(&self, a: &Value) -> Result<Value> {
        let p: LolCleanLogsArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("Serve la conferma esplicita.");
        }
        let dir = self.lol_install_dir();
        let r = lol::clean_old_logs(&dir, self.lol_running())?;
        self.log.info("azione", &format!("LoL: eliminati {} log vecchi ({} byte)", r.deleted_files, r.freed_bytes));
        Ok(json!({ "deleted_files": r.deleted_files, "freed_bytes": r.freed_bytes, "skipped": r.skipped_files }))
    }

    pub(super) fn cmd_lol_open_client(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let pd = crate::paths::program_data().ok_or_else(|| anyhow!("Cartella dati di Windows non trovata."))?;
        lol::open_riot_client(&pd, self.is_admin)?;
        self.log.info("azione", "Aperto il Riot Client");
        Ok(json!(true))
    }
}
