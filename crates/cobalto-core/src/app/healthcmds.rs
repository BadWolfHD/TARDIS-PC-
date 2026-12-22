//! Comandi «Nel tempo» e «Controlli di Windows»: storico, batteria, tempo di avvio e controlli di integrità.
//! I controlli sono lavori in sottofondo (possono durare decine di minuti): l'interfaccia li avvia e poi ne legge lo stato.

use super::*;
use crate::{battery, bootslow, history, integrity, reliability, signatures, updateinstall};

#[derive(Deserialize)]
struct HistoryClearArgs {
    #[serde(default)]
    confirmed: bool,
}

#[derive(Deserialize)]
struct ReliabilityGetArgs {
    #[serde(default)]
    refresh: bool,
    days: Option<u64>,
}

#[derive(Deserialize)]
struct BootslowGetArgs {
    #[serde(default)]
    refresh: bool,
    days: Option<u64>,
}

#[derive(Deserialize)]
struct StartupSigRunArgs {
    #[serde(default)]
    confirmed: bool,
}

#[derive(Deserialize)]
struct IntegrityStartArgs {
    op: String,
    #[serde(default)]
    confirmed: bool,
    #[serde(default)]
    restore_point: bool,
}

#[derive(Deserialize)]
struct UpdatesInstallArgs {
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    confirmed: bool,
    #[serde(default)]
    restore_point: bool,
}

impl Core {
    /// Registra le misure lente che non vengono dal monitor: usura dei dischi e spazio libero.
    pub(super) fn record_inventory_history(&self, inv: &Inventory) {
        self.log.warn_if_err("Storico non salvato", history::record_inventory(&self.db, inv, now_ms()));
    }

    pub(super) fn has_battery(&self) -> Option<bool> {
        self.st().inv.as_ref().and_then(|i| i.power.has_battery)
    }

    /// Batteria e avvii di Windows: una lettura in sola lettura, e subito nello storico.
    pub(super) fn collect_slow_history(&self) {
        if !self.ps.available() {
            return;
        }
        if self.has_battery() != Some(false) {
            match self.ps.run_json(&scripts::BATTERY, None, Duration::from_secs(60)) {
                Ok(v) => {
                    let b = battery::parse(&v);
                    if b.present {
                        self.log.warn_if_err("Storico non salvato", history::record_battery(&self.db, b.health_pct, b.cycles, now_ms()));
                        self.log.warn_if_err("Risultato non salvato", self.db.cache_set("battery", &serde_json::to_string(&b).unwrap_or_default()));
                    }
                }
                Err(e) => self.log.info("sistema", &format!("Batteria non letta: {e:#}")),
            }
        }
        match self.ps.run_json(&scripts::BOOT, None, Duration::from_secs(60)) {
            Ok(v) => self.log.warn_if_err("Storico degli avvii non salvato", history::record_boots(&self.db, &history::parse_boots(&v))),
            Err(e) => self.log.info("sistema", &format!("Tempi di avvio non letti: {e:#}")),
        }
        self.log.warn_if_err("Storico non ripulito", history::prune(&self.db, now_ms()));
    }

    pub(super) fn cmd_history_get(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let cpu_t = self.monitor.latest().map(|s| s.cpu_temp_c.value.is_some()).unwrap_or(false);
        let t = history::build(&self.db, now_ms(), self.has_battery(), cpu_t)?;
        let mut v = serde_json::to_value(t)?;
        v["monitor_running_ms"] = json!(now_ms() - self.monitor.started_ms());
        Ok(v)
    }

    pub(super) fn cmd_history_clear(&self, a: &Value) -> Result<Value> {
        let p: HistoryClearArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("Serve la conferma esplicita.");
        }
        history::clear(&self.db)?;
        self.log.info("azione", "Storico «Nel tempo» cancellato su richiesta dell'utente");
        Ok(json!(true))
    }

    pub(super) fn cmd_battery_get(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        if !self.ps.available() {
            return Ok(json!({ "present": false, "available": false }));
        }
        let v = self.ps.run_json(&scripts::BATTERY, None, Duration::from_secs(60))?;
        let b = battery::parse(&v);
        if b.present {
            self.log.warn_if_err("Storico non salvato", history::record_battery(&self.db, b.health_pct, b.cycles, now_ms()));
        }
        let mut out = serde_json::to_value(&b)?;
        out["available"] = json!(true);
        Ok(out)
    }

    // ───────── stabilità di Windows, rallentamenti all'avvio, firme digitali ─────────

    /// Una scansione lenta già fatta di recente, se esiste ed è ancora fresca.
    fn fresh_cache(&self, key: &str, max_age_ms: i64) -> Option<Value> {
        let (ts, j) = self.db.cache_get(key).ok().flatten()?;
        if now_ms() - ts > max_age_ms {
            return None;
        }
        serde_json::from_str(&j).ok()
    }

    pub(super) fn cmd_reliability_get(&self, a: &Value) -> Result<Value> {
        let p: ReliabilityGetArgs = args(a)?;
        self.require_local(a)?;
        if !self.ps.available() {
            return Ok(serde_json::to_value(reliability::unavailable("Questi dati li tiene Windows: su questo sistema non ci sono.", now_ms()))?);
        }
        let days = p.days.unwrap_or(30).clamp(7, 90);
        let key = format!("reliability:{days}");
        if !p.refresh {
            if let Some(v) = self.fresh_cache(&key, 30 * 60 * 1000) {
                return Ok(v);
            }
        }
        let rep = match self.ps.run_json(&scripts::RELIABILITY, Some(&json!({ "days": days })), Duration::from_secs(90)) {
            Ok(v) => reliability::parse(&v, now_ms()),
            Err(e) => reliability::unavailable(&format!("Non sono riuscito a leggere la cronologia di stabilità: {e:#}"), now_ms()),
        };
        let out = serde_json::to_value(&rep)?;
        // Un errore non si memorizza: la volta dopo si riprova.
        if rep.available {
            self.log.warn_if_err("Risultato non salvato", self.db.cache_set(&key, &out.to_string()));
        }
        Ok(out)
    }

    pub(super) fn cmd_bootslow_get(&self, a: &Value) -> Result<Value> {
        let p: BootslowGetArgs = args(a)?;
        self.require_local(a)?;
        if !self.ps.available() {
            let r = bootslow::BootSlow { available: false, reason: Some("Questi dati li tiene Windows: su questo sistema non ci sono.".into()), generated_ms: now_ms(), ..Default::default() };
            return Ok(serde_json::to_value(r)?);
        }
        let days = p.days.unwrap_or(60).clamp(7, 180);
        let key = format!("bootslow:{days}");
        if !p.refresh {
            if let Some(v) = self.fresh_cache(&key, 30 * 60 * 1000) {
                return Ok(v);
            }
        }
        let rep = match self.ps.run_json(&scripts::BOOTSLOW, Some(&json!({ "days": days })), Duration::from_secs(90)) {
            Ok(v) => bootslow::parse(&v, now_ms()),
            Err(e) => bootslow::BootSlow {
                available: false,
                reason: Some(format!("Non sono riuscito a leggere i rallentamenti all'avvio: {e:#}")),
                window_days: days as u32,
                generated_ms: now_ms(),
                ..Default::default()
            },
        };
        let out = serde_json::to_value(&rep)?;
        if rep.available {
            self.log.warn_if_err("Risultato non salvato", self.db.cache_set(&key, &out.to_string()));
        }
        Ok(out)
    }

    /// Ultimo controllo delle firme (o niente, se non è mai stato fatto).
    pub(super) fn cmd_startup_sig_get(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        match self.db.cache_get("startup_sig")? {
            Some((ts, j)) => {
                let mut v: Value = serde_json::from_str(&j)?;
                v["checked_ms"] = json!(ts);
                Ok(v)
            }
            None => Ok(json!({ "items": [], "checked_ms": null })),
        }
    }

    /// Controlla le firme dei programmi all'avvio. Windows può contattare i server dei certificati per farlo:
    /// per questo parte solo con la conferma esplicita dell'utente.
    pub(super) fn cmd_startup_sig_run(&self, a: &Value) -> Result<Value> {
        let p: StartupSigRunArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("Serve la conferma esplicita: per controllare le firme Windows può contattare i server dei certificati.");
        }
        if !self.ps.available() {
            bail!("Il controllo delle firme richiede Windows.");
        }
        let entries = crate::lists::list_startup(&self.ps)?;
        let paths = signatures::candidate_paths(&entries);
        let v = self.ps.run_json(&scripts::STARTUP_SIG, Some(&json!({ "paths": paths })), Duration::from_secs(240))?;
        let items = signatures::parse(&v, &paths);
        self.db.cache_set("startup_sig", &json!({ "items": items }).to_string())?;
        self.log.info("azione", &format!("Firme digitali controllate su richiesta: {} file di avvio", items.len()));
        self.cmd_startup_sig_get(a)
    }

    // ───────── controlli di integrità ─────────

    fn integrity_last(&self, op_id: &str) -> Option<Value> {
        let (ts, j) = self.db.cache_get(&format!("integrity:{op_id}")).ok().flatten()?;
        let mut v: Value = serde_json::from_str(&j).ok()?;
        v["finished_ms"] = json!(ts);
        Some(v)
    }

    fn repair_offered(&self, repair_id: &str) -> bool {
        integrity::check_for_repair(repair_id).unwrap_or(&[]).iter().any(|c| self.integrity_last(c).map(|l| l["repair"] == json!(repair_id)).unwrap_or(false))
    }

    pub(super) fn cmd_integrity_get(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let ops: Vec<Value> = integrity::OPS
            .iter()
            .copied()
            .chain(std::iter::once(integrity::SFC_REPAIR))
            .map(|o| {
                json!({
                    "id": o.id, "title": o.title, "blurb": o.blurb, "how_long": o.how_long, "repair": o.repair,
                    "running_since_ms": self.jobs.since(o.id), "last": self.integrity_last(o.id),
                })
            })
            .collect();
        Ok(json!({ "ops": ops, "is_admin": self.is_admin, "available": self.ps.available() }))
    }

    pub(super) fn cmd_integrity_start(&self, a: &Value) -> Result<Value> {
        let p: IntegrityStartArgs = args(a)?;
        self.require_local(a)?;
        let id = p.op.clone();
        let op = integrity::op(&id).ok_or_else(|| anyhow!("Controllo sconosciuto."))?;
        if op.repair {
            if !p.confirmed {
                bail!("Una riparazione parte solo con la tua conferma esplicita.");
            }
            // La riparazione è consentita solo se un controllo precedente ha davvero segnalato qualcosa da riparare.
            if !self.repair_offered(&id) {
                bail!("Prima fai il controllo: la riparazione si propone solo se il controllo ha trovato qualcosa da riparare.");
            }
        }
        if !self.ps.available() {
            bail!("I controlli di Windows sono disponibili solo su Windows.");
        }
        if !self.is_admin {
            bail!("Serve l'avvio come amministratore: Windows permette questi controlli solo agli amministratori.");
        }
        // Il posto si occupa prima del punto di ripristino, che può durare minuti: un secondo clic intanto viene rifiutato.
        let job = self.jobs.reserve(&id)?;
        // Se l'utente lo ha chiesto, il punto di ripristino si crea PRIMA: se non riesce, la riparazione non parte.
        let rp = if op.repair { self.restore_point_if(p.restore_point, "prima di una riparazione di Windows")? } else { None };
        self.log.info("azione", &format!("Avviato «{}»", op.title));
        let (ps, log, db) = (self.ps.clone(), self.log.clone(), self.db.clone());
        std::thread::spawn(move || {
            let script = if op.repair { &scripts::ACT_INTEGRITY } else { &scripts::INTEGRITY };
            let r = ps.run_json(script, Some(&json!({ "op": op.id })), Duration::from_secs(op.timeout_secs));
            let outcome = match r {
                Ok(v) => integrity::interpret(op.id, &v),
                Err(e) => integrity::Outcome {
                    op: op.id.into(),
                    state: "error".into(),
                    headline: "Il controllo non si è concluso.".into(),
                    advice: Some("Riprova più tardi. Se continua, il motivo è nel registro dei comandi (Impostazioni).".into()),
                    windows_text: format!("{e:#}"),
                    code: None,
                    repair: None,
                },
            };
            let level = if outcome.state == "ok" { "info" } else { "warn" };
            log.record(level, "azione", &format!("«{}»: {}", op.title, outcome.headline), "");
            log.warn_if_err("Risultato non salvato", db.cache_set(&format!("integrity:{}", op.id), &serde_json::to_string(&outcome).unwrap_or_default()));
            drop(job);
        });
        Ok(json!({ "started": true, "op": id, "restore_point": rp.map(|r| r.message) }))
    }

    fn install_last(&self) -> Option<Value> {
        let (ts, j) = self.db.cache_get("winupdate:install").ok().flatten()?;
        let mut v: Value = serde_json::from_str(&j).ok()?;
        v["finished_ms"] = json!(ts);
        Some(v)
    }

    pub(super) fn cmd_updates_install_get(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let running = self.jobs.since(UPDATE_JOB);
        Ok(json!({ "running_since_ms": running, "busy_with_other": self.jobs.busy() && running.is_none(), "last": self.install_last(), "is_admin": self.is_admin, "available": self.ps.available() }))
    }

    /// Installa gli aggiornamenti scelti. Solo con conferma, solo ciò che l'ultima ricerca ha mostrato, solo da Windows Update.
    pub(super) fn cmd_updates_install(&self, a: &Value) -> Result<Value> {
        let p: UpdatesInstallArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("L'installazione parte solo con la tua conferma esplicita.");
        }
        let mut ids: Vec<String> = p.ids.iter().map(|t| t.to_lowercase()).collect();
        ids.sort();
        ids.dedup();
        if ids.is_empty() || ids.len() > updateinstall::MAX_IDS {
            bail!("Scegli da 1 a {} aggiornamenti.", updateinstall::MAX_IDS);
        }
        if ids.iter().any(|i| !updateinstall::valid_id(i)) {
            bail!("Aggiornamento non valido.");
        }
        let shown: Vec<(String, bool)> = match &self.st().updates {
            Some(u) => u.items.iter().map(|i| (i.id.to_lowercase(), updateinstall::is_firmware(&i.title, &i.categories))).collect(),
            None => bail!("Prima cerca gli aggiornamenti: Cobalto installa solo quelli che ti ha mostrato."),
        };
        if ids.iter().any(|i| !shown.iter().any(|(k, _)| k == i)) {
            bail!("Un aggiornamento scelto non risulta nell'ultima ricerca: cerca di nuovo.");
        }
        if ids.iter().any(|i| shown.iter().any(|(k, fw)| k == i && *fw)) {
            bail!("Gli aggiornamenti di firmware o BIOS non si installano da Cobalto: si fanno a mano, dal sito del produttore.");
        }
        if !self.ps.available() {
            bail!("L'installazione di aggiornamenti è disponibile solo su Windows.");
        }
        if !self.is_admin {
            bail!("Serve l'avvio come amministratore: Windows permette di installare aggiornamenti solo agli amministratori.");
        }
        let job = self.jobs.reserve(UPDATE_JOB)?;
        let rp = self.restore_point_if(p.restore_point, "prima di installare aggiornamenti")?;
        self.log.info("azione", &format!("Installazione di {} aggiornamenti scelti da Windows Update", ids.len()));
        let (ps, log, db) = (self.ps.clone(), self.log.clone(), self.db.clone());
        let n = ids.len();
        std::thread::spawn(move || {
            let r = ps.run_json(&scripts::ACT_WINUPDATE, Some(&json!({ "ids": ids })), Duration::from_secs(7200));
            let outcome = match r {
                Ok(v) => updateinstall::interpret(&v),
                Err(e) => updateinstall::Outcome {
                    state: "error".into(),
                    headline: "L'installazione non si è conclusa.".into(),
                    advice: Some("Riprova più tardi. Se continua, il motivo è nel registro dei comandi (Impostazioni).".into()),
                    items: vec![],
                    reboot_required: false,
                    windows_text: format!("{e:#}"),
                },
            };
            log.record(if outcome.state == "ok" { "info" } else { "warn" }, "azione", &format!("Aggiornamenti ({n} scelti): {}", outcome.headline), "");
            log.warn_if_err("Risultato non salvato", db.cache_set("winupdate:install", &serde_json::to_string(&outcome).unwrap_or_default()));
            drop(job);
        });
        Ok(json!({ "started": true, "restore_point": rp.map(|r| r.message) }))
    }
}

/// Chiave con cui l'installazione di aggiornamenti compare tra i lavori lunghi in corso.
const UPDATE_JOB: &str = "winupdate_install";
