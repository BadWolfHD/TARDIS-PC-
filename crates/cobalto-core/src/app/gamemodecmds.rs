//! Modalità gioco: anteprima, avvio, fine e ripresa dopo una chiusura improvvisa.

use super::*;
use crate::gamemode::{candidates, power_change, Preview, Saved, Started, Status, Stopped, STATE_KEY};
use crate::optimizer::HIGH_PERF;

#[derive(Deserialize)]
struct StartArgs {
    #[serde(default)]
    close: Vec<String>,
    #[serde(default)]
    power_plan: bool,
    #[serde(default)]
    confirmed: bool,
}

impl Core {
    fn gamemode_saved(&self) -> Result<Option<Saved>> {
        Ok(self.db.setting_get(STATE_KEY)?.filter(|v| !v.is_empty()).and_then(|v| serde_json::from_str(&v).ok()))
    }

    fn gamemode_save(&self, s: Option<&Saved>) -> Result<()> {
        self.db.setting_set(STATE_KEY, &s.map(serde_json::to_string).transpose()?.unwrap_or_default())
    }

    pub(super) fn gamemode_active(&self) -> bool {
        matches!(self.gamemode_saved(), Ok(Some(_)))
    }

    pub(super) fn cmd_gamemode_preview(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let plan = self.inventory().map_err(|e| e.to_string()).and_then(|i| power_change(&i));
        let (power_plan, power_plan_note) = match plan {
            Ok(p) => (Some(p), None),
            Err(why) => (None, Some(why)),
        };
        Ok(serde_json::to_value(Preview { close: candidates(&self.monitor.top_processes()), power_plan, power_plan_note })?)
    }

    pub(super) fn cmd_gamemode_status(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let s = match self.gamemode_saved()? {
            Some(s) => Status { active: true, started_ms: Some(s.started_ms), power_plan_changed: s.power_backup.is_some(), closed: s.closed },
            None => Status::default(),
        };
        Ok(serde_json::to_value(s)?)
    }

    pub(super) fn cmd_gamemode_start(&self, a: &Value) -> Result<Value> {
        let p: StartArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("Serve la conferma esplicita: i programmi scelti si chiudono subito e ciò che non è salvato va perso.");
        }
        let _one = self.gamemode_gate.lock().unwrap_or_else(|e| e.into_inner());
        if self.gamemode_active() {
            bail!("La modalità gioco è già attiva.");
        }
        // Si chiude solo ciò che l'anteprima propone adesso, qualunque cosa chieda l'interfaccia.
        let allowed = candidates(&self.monitor.top_processes());
        let mut names: Vec<&str> = vec![];
        for n in &p.close {
            let c = allowed.iter().find(|c| c.name.eq_ignore_ascii_case(n)).ok_or_else(|| anyhow!("«{n}» non è tra i programmi che la modalità gioco può chiudere: aggiorna l'elenco."))?;
            if !names.contains(&c.name.as_str()) {
                names.push(&c.name);
            }
        }
        let mut saved = Saved { started_ms: now_ms(), ..Default::default() };
        // Lo stato si salva a ogni passo: se Cobalto si interrompe a metà, al riavvio sa cosa rimettere a posto.
        self.gamemode_save(Some(&saved))?;
        let mut power_plan_error = None;
        if p.power_plan {
            let changed = self.inventory().and_then(|inv| {
                power_change(&inv).map_err(|e| anyhow!(e))?;
                self.optimizer.allow_plans(&inv);
                self.optimizer.apply("power_plan", Some(HIGH_PERF), true)
            });
            match changed {
                Ok(o) => {
                    saved.power_backup = o.backup_id;
                    self.gamemode_save(Some(&saved))?;
                }
                Err(e) => power_plan_error = Some(format!("{e:#}")),
            }
        }
        let mut failed = vec![];
        for n in names {
            match self.optimizer.close_process(n, true) {
                Ok(i) if i.closed > 0 => saved.closed.push(n.to_string()),
                _ => failed.push(n.to_string()),
            }
        }
        self.gamemode_save(Some(&saved))?;
        self.log.info(
            "azione",
            &format!("Modalità gioco attivata: programmi chiusi {}, non riusciti {}, piano cambiato: {}", saved.closed.len(), failed.len(), if saved.power_backup.is_some() { "sì" } else { "no" }),
        );
        Ok(serde_json::to_value(Started { closed: saved.closed.len() as u32, failed, power_plan_changed: saved.power_backup.is_some(), power_plan_error, started_ms: saved.started_ms })?)
    }

    pub(super) fn cmd_gamemode_stop(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(self.gamemode_end()?)?)
    }

    fn gamemode_end(&self) -> Result<Stopped> {
        let _one = self.gamemode_gate.lock().unwrap_or_else(|e| e.into_inner());
        let Some(s) = self.gamemode_saved()? else { bail!("La modalità gioco non è attiva.") };
        let mut msg = String::from("Modalità gioco finita.");
        let mut restored = false;
        if let Some(id) = &s.power_backup {
            // Se il ripristino non riesce lo stato resta: si può riprovare, e Cobalto riprova da solo al prossimo avvio.
            restored = self.optimizer.restore_power_if_still(id, HIGH_PERF).context("Il piano di alimentazione non è tornato quello di prima")?;
            msg += if restored { " Il piano di alimentazione è tornato quello di prima." } else { " Il piano di alimentazione era già stato cambiato: l'ho lasciato com'è." };
        }
        self.gamemode_save(None)?;
        if !s.closed.is_empty() {
            msg += " I programmi chiusi non si riaprono da soli: riaprili tu se ti servono.";
        }
        self.log.info("azione", &msg);
        Ok(Stopped { restored_power_plan: restored, message: msg })
    }

    /// All'avvio: Cobalto si era chiuso a modalità attiva, quindi si rimette a posto il piano di alimentazione.
    pub(super) fn gamemode_recover(&self) {
        if self.gamemode_active() {
            self.log.warn_if_err("Modalità gioco rimasta attiva: ripristino all'avvio", self.gamemode_end());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_mode_needs_confirmation_closes_only_listed_programs_and_ends_cleanly() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let call = |c: &str, a: Value| core.dispatch(c, &a);
        assert!(call("gamemode_start", json!({ "close": [] })).unwrap_err().to_string().contains("conferma"));
        assert!(call("gamemode_start", json!({ "close": ["explorer.exe"], "confirmed": true })).is_err());
        assert_eq!(call("gamemode_status", json!({})).unwrap()["active"], false, "un rifiuto non lascia la modalità attiva");
        assert!(call("gamemode_stop", json!({})).is_err());

        let r = call("gamemode_start", json!({ "confirmed": true })).unwrap();
        assert_eq!((r["closed"].as_u64(), r["power_plan_changed"].as_bool()), (Some(0), Some(false)));
        assert!(call("gamemode_start", json!({ "confirmed": true })).unwrap_err().to_string().contains("già attiva"));
        assert_eq!(call("gamemode_status", json!({})).unwrap()["active"], true);
        core.gamemode_recover();
        assert_eq!(call("gamemode_status", json!({})).unwrap()["active"], false);
    }
}
