//! PC Optimizer: elenco di interventi con spiegazione completa e applicazione con backup.
//!
//! Regole che il codice fa rispettare (non solo l'interfaccia):
//! * le azioni sono definite qui: l'interfaccia può solo scegliere un'azione e, per quelle
//!   parametriche, un bersaglio che viene RIVERIFICATO su dati letti al momento;
//! * nessuna modifica parte senza `confirmed = true`;
//! * lo stato precedente viene letto e salvato nel backup PRIMA di modificare;
//! * dopo la modifica si rilegge il valore: se non corrisponde si ripristina e si segnala;
//! * voci protette (Windows, sicurezza, driver) non vengono mai proposte né accettate;
//! * la pulizia dei file è l'unica azione non reversibile e lo dichiara prima.

use crate::backup::BackupStore;
use crate::cleaner::{self, CleanTarget};
use crate::db::{now_ms, Db};
use crate::lists::{self, ServiceInfo, StartupEntry};
use crate::model::Inventory;
use crate::oplog::OpLog;
use crate::processes;
use crate::ps::{scripts, Runner};
use anyhow::{anyhow, bail, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const T: Duration = Duration::from_secs(90);
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const HIGH_PERF: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ActionInfo {
    pub id: String,
    pub target: Option<String>,
    pub title: String,
    /// "A" sicura · "B" consigliata · "C" avanzata · "D" rischiosa
    pub tier: String,
    pub category: String,
    pub problem: String,
    pub why: String,
    pub changes: String,
    pub benefits: String,
    pub risks: String,
    pub restore: String,
    pub reversible: bool,
    pub requires_admin: bool,
    pub requires_restart: bool,
    /// "applicable" | "already_applied" | "info" | "unavailable"
    pub state: String,
    pub state_reason: String,
    pub evidence: Vec<String>,
    /// Per le pulizie: byte stimati liberabili.
    pub estimated_bytes: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ScanOutput {
    pub actions: Vec<ActionInfo>,
    pub notes: Vec<String>,
    pub is_admin: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ApplyOutcome {
    pub ok: bool,
    pub action_id: String,
    pub title: String,
    pub message: String,
    pub backup_id: Option<String>,
    pub freed_bytes: Option<u64>,
    pub requires_restart: bool,
    pub details: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ClosedInfo {
    pub name: String,
    pub closed: u32,
    pub failed: u32,
}

pub struct Optimizer {
    runner: Arc<dyn Runner>,
    db: Arc<Db>,
    backups: Arc<BackupStore>,
    log: Arc<OpLog>,
    device_id: String,
    is_admin: bool,
    clean_targets: Vec<CleanTarget>,
    known_plans: Mutex<Vec<String>>,
}

struct RegItem {
    path: &'static str,
    name: &'static str,
    value: i64,
}

fn reg_items(action: &str) -> Option<Vec<RegItem>> {
    match action {
        "gamedvr_off" => Some(vec![
            RegItem { path: r"HKCU:\System\GameConfigStore", name: "GameDVR_Enabled", value: 0 },
            RegItem { path: r"HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR", name: "AppCaptureEnabled", value: 0 },
        ]),
        "gamemode_on" => Some(vec![
            RegItem { path: r"HKCU:\Software\Microsoft\GameBar", name: "AutoGameModeEnabled", value: 1 },
            RegItem { path: r"HKCU:\Software\Microsoft\GameBar", name: "AllowAutoGameMode", value: 1 },
        ]),
        _ => None,
    }
}

fn is_guid(s: &str) -> bool {
    let b: Vec<char> = s.chars().collect();
    if b.len() != 36 {
        return false;
    }
    b.iter().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { *c == '-' } else { c.is_ascii_hexdigit() })
}

fn startup_approved_ok(p: &str) -> bool {
    let low = p.to_lowercase();
    (low.starts_with(r"hkcu:\software\microsoft\windows\currentversion\explorer\startupapproved\") || low.starts_with(r"hklm:\software\microsoft\windows\currentversion\explorer\startupapproved\")) && !low.contains("..")
}

fn mode_to_sc(previous_mode: &str, delayed: bool) -> &'static str {
    match previous_mode.to_lowercase().as_str() {
        "auto" if delayed => "delayed-auto",
        "auto" => "auto",
        "manual" => "demand",
        "disabled" => "disabled",
        _ => "demand",
    }
}

impl Optimizer {
    pub fn new(runner: Arc<dyn Runner>, db: Arc<Db>, backups: Arc<BackupStore>, log: Arc<OpLog>, device_id: String, is_admin: bool) -> Optimizer {
        Optimizer { runner, db, backups, log, device_id, is_admin, clean_targets: cleaner::targets(), known_plans: Mutex::new(Vec::new()) }
    }

    #[cfg(test)]
    fn with_clean_targets(mut self, t: Vec<CleanTarget>) -> Self {
        self.clean_targets = t;
        self
    }

    fn record(&self, action_id: &str, title: &str, status: &str, backup_id: Option<&str>, details: &str) {
        let ts = now_ms();
        let _ = self.db.with(|c| {
            c.execute(
                "INSERT INTO optimizations(device_id,ts,action_id,title,status,backup_id,details) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![self.device_id, ts, action_id, title, status, backup_id, details],
            )?;
            Ok(())
        });
        self.log.record(if status == "fallita" { "error" } else { "info" }, "azione", &format!("{title}: {status}"), details);
    }

    pub fn history(&self, limit: usize) -> Result<Vec<Value>> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT id,ts,action_id,title,status,backup_id,details FROM optimizations WHERE device_id=?1 ORDER BY ts DESC, id DESC LIMIT ?2")?;
            let rows = st.query_map(params![self.device_id, limit.clamp(1, 500) as i64], |r| {
                Ok(json!({ "id": r.get::<_, i64>(0)?, "ts": r.get::<_, i64>(1)?, "action_id": r.get::<_, String>(2)?, "title": r.get::<_, String>(3)?, "status": r.get::<_, String>(4)?, "backup_id": r.get::<_, Option<String>>(5)?, "details": r.get::<_, String>(6)? }))
            })?;
            Ok(rows.filter_map(|r| r.ok()).collect())
        })
    }

    // ───────────────────────────── Analisi ─────────────────────────────

    pub fn scan(&self, inv: &Inventory) -> ScanOutput {
        let mut out = ScanOutput { is_admin: self.is_admin, ..Default::default() };
        if let Ok(mut k) = self.known_plans.lock() {
            *k = inv.power.plans.iter().map(|p| p.guid.to_lowercase()).collect();
        }
        self.scan_gaming(inv, &mut out);
        self.scan_power(inv, &mut out);
        self.scan_startup(&mut out);
        self.scan_services(&mut out);
        self.scan_clean(&mut out);
        self.scan_group(&mut out);
        let order = |t: &str| match t {
            "A" => 0,
            "B" => 1,
            "C" => 2,
            _ => 3,
        };
        let st = |s: &str| match s {
            "applicable" => 0,
            "info" => 1,
            "already_applied" => 2,
            _ => 3,
        };
        out.actions.sort_by(|a, b| st(&a.state).cmp(&st(&b.state)).then(order(&a.tier).cmp(&order(&b.tier))).then(a.title.cmp(&b.title)));
        out
    }

    fn scan_gaming(&self, inv: &Inventory, out: &mut ScanOutput) {
        let g = &inv.gaming;
        let mut dvr = ActionInfo {
            id: "gamedvr_off".into(),
            title: "Disattiva la registrazione in background di Xbox Game Bar".into(),
            tier: "B".into(),
            category: "Giochi".into(),
            problem: "La registrazione in background (Game DVR) può restare attiva mentre giochi e usa una parte di CPU, GPU e disco.".into(),
            why: "Se non registri clip di gioco con Xbox Game Bar, la funzione consuma risorse senza darti nulla.".into(),
            changes: "Imposta a 0 due valori dell'utente corrente: GameDVR_Enabled e AppCaptureEnabled.".into(),
            benefits: "Meno lavoro in background durante il gioco. L'entità dipende dal PC: non è garantito un aumento di FPS.".into(),
            risks: "Non potrai più registrare clip con Win+Alt+R finché non riattivi la funzione.".into(),
            restore: "Ripristino automatico dal backup, oppure riattiva «Cattura» in Impostazioni > Giochi.".into(),
            reversible: true,
            ..Default::default()
        };
        let needs = g.dvr_enabled == Some(1) || g.app_capture == Some(1);
        dvr.evidence = vec![format!("GameDVR_Enabled = {}", opt(g.dvr_enabled)), format!("AppCaptureEnabled = {}", opt(g.app_capture))];
        if !self.runner.available() {
            dvr.state = "unavailable".into();
            dvr.state_reason = "Disponibile solo su Windows.".into();
        } else if needs {
            dvr.state = "applicable".into();
            dvr.state_reason = "La registrazione in background risulta attiva.".into();
        } else if g.dvr_enabled.is_some() || g.app_capture.is_some() {
            dvr.state = "already_applied".into();
            dvr.state_reason = "È già disattivata.".into();
        } else {
            dvr.state = "info".into();
            dvr.state_reason = "Windows non ha un'impostazione esplicita: la funzione non risulta configurata.".into();
        }
        out.actions.push(dvr);

        let mut gm = ActionInfo {
            id: "gamemode_on".into(),
            title: "Attiva la Modalità Gioco di Windows".into(),
            tier: "A".into(),
            category: "Giochi".into(),
            problem: "Se la Modalità Gioco è disattivata, Windows non dà priorità al gioco rispetto alle attività in background.".into(),
            why: "Con la Modalità Gioco Windows evita di far partire aggiornamenti e driver durante il gioco.".into(),
            changes: "Imposta a 1 AutoGameModeEnabled e AllowAutoGameMode per l'utente corrente.".into(),
            benefits: "Meno interruzioni da attività di Windows durante il gioco. Effetto di solito modesto.".into(),
            risks: "Nessun rischio noto; in rari giochi vecchi può causare incompatibilità: puoi disattivarla.".into(),
            restore: "Ripristino automatico dal backup.".into(),
            reversible: true,
            evidence: vec![format!("AutoGameModeEnabled = {}", opt(g.game_mode_auto)), format!("AllowAutoGameMode = {}", opt(g.game_mode_allow))],
            ..Default::default()
        };
        if !self.runner.available() {
            gm.state = "unavailable".into();
            gm.state_reason = "Disponibile solo su Windows.".into();
        } else if g.game_mode_auto == Some(0) || g.game_mode_allow == Some(0) {
            gm.state = "applicable".into();
            gm.state_reason = "È disattivata in modo esplicito.".into();
        } else if g.game_mode_auto == Some(1) || g.game_mode_allow == Some(1) {
            gm.state = "already_applied".into();
            gm.state_reason = "È già attiva.".into();
        } else {
            gm.state = "info".into();
            gm.state_reason = "Non è impostata esplicitamente: nelle versioni recenti di Windows il valore predefinito è «attiva».".into();
        }
        out.actions.push(gm);

        // HAGS: solo informazione, TARDIS PC non la modifica.
        out.actions.push(ActionInfo {
            id: "hags_info".into(),
            title: "Pianificazione GPU accelerata via hardware (HAGS)".into(),
            tier: "D".into(),
            category: "Giochi".into(),
            problem: "È un'opzione di Windows che sposta parte della gestione della memoria video sulla scheda.".into(),
            why: "Su alcuni PC migliora la fluidità, su altri la peggiora o crea instabilità: dipende da scheda e driver.".into(),
            changes: "TARDIS PC non la modifica.".into(),
            benefits: "Non misurabile in modo affidabile senza confronto sul tuo PC.".into(),
            risks: "Effetti variabili con scheda e driver.".into(),
            restore: "Si cambia da Impostazioni > Sistema > Schermo > Grafica; richiede un riavvio.".into(),
            requires_restart: true,
            state: "info".into(),
            state_reason: match g.hags {
                Some(2) => "Risulta attiva.".into(),
                Some(1) => "Risulta disattivata.".into(),
                Some(v) => format!("Valore letto: {v}."),
                None => "Windows non espone il valore su questo PC.".into(),
            },
            ..Default::default()
        });
    }

    fn scan_power(&self, inv: &Inventory, out: &mut ScanOutput) {
        let p = &inv.power;
        if p.active_guid.is_empty() {
            return;
        }
        let has = |g: &str| p.plans.iter().any(|x| x.guid.eq_ignore_ascii_case(g));
        let plan_name = |g: &str| p.plans.iter().find(|x| x.guid.eq_ignore_ascii_case(g)).map(|x| x.name.clone()).unwrap_or_default();
        let laptop = p.has_battery == Some(true);
        let active = p.active_guid.to_lowercase();
        let mk = |target: &str, title: String, problem: &str, risks: &str| ActionInfo {
            id: "power_plan".into(),
            target: Some(target.into()),
            title,
            tier: "B".into(),
            category: "Alimentazione".into(),
            problem: problem.into(),
            why: "Il piano di alimentazione decide quanto la CPU può salire di frequenza e quanto subito.".into(),
            changes: format!("Imposta come attivo il piano «{}», già presente in Windows. Non crea e non modifica piani.", plan_name(target)),
            benefits: "Risposta più pronta della CPU sotto carico.".into(),
            risks: risks.into(),
            restore: "Ripristino automatico del piano precedente dal backup.".into(),
            reversible: true,
            state: if self.runner.available() { "applicable".into() } else { "unavailable".into() },
            state_reason: if self.runner.available() { String::new() } else { "Disponibile solo su Windows.".into() },
            evidence: vec![format!("Piano attivo: {}", p.active_name)],
            ..Default::default()
        };
        if active == POWER_SAVER && !laptop && has(BALANCED) {
            out.actions.push(mk(BALANCED, "Passa dal piano «Risparmio energia» a «Bilanciato»".into(), "Il piano «Risparmio energia» limita la CPU anche su un PC fisso.", "Consumi leggermente più alti; nessun rischio per l'hardware."));
        } else if active == POWER_SAVER && laptop && has(BALANCED) {
            out.actions.push(mk(BALANCED, "Passa a «Bilanciato» (portatile)".into(), "Il Risparmio energia limita le prestazioni; su batteria è normale, collegato al caricatore no.", "Sul portatile la batteria dura meno e le ventole possono salire di più."));
        }
        if has(HIGH_PERF) && active != HIGH_PERF && !laptop {
            let mut a = mk(HIGH_PERF, "Usa il piano «Prestazioni elevate»".into(), "Con «Bilanciato» la CPU scende di frequenza a riposo e risale con un piccolo ritardo.", "Più consumi e calore a riposo. Su un PC fisso ben raffreddato di solito va bene.");
            a.tier = "C".into();
            out.actions.push(a);
        }
    }

    fn scan_startup(&self, out: &mut ScanOutput) {
        if !self.runner.available() {
            out.notes.push("Programmi all'avvio: disponibile solo su Windows.".into());
            return;
        }
        match lists::list_startup(self.runner.as_ref()) {
            Err(e) => out.notes.push(format!("Programmi all'avvio non leggibili: {e}")),
            Ok(list) => {
                for e in list.into_iter().filter(|e| e.candidate && e.enabled != Some(false)) {
                    out.actions.push(self.startup_action(&e));
                }
            }
        }
    }

    fn startup_action(&self, e: &StartupEntry) -> ActionInfo {
        ActionInfo {
            id: "startup_disable".into(),
            target: Some(format!("{}::{}", e.id, e.name)),
            title: format!("Non avviare «{}» con Windows", e.name),
            tier: if e.exists == Some(false) { "A".into() } else { "B".into() },
            category: "Avvio".into(),
            problem: e.candidate_reason.clone(),
            why: "Ogni programma all'avvio allunga il tempo prima che il PC sia pronto e occupa memoria anche quando non lo usi.".into(),
            changes: "Segna la voce come disattivata, come fa Gestione attività. La voce e il programma restano dove sono.".into(),
            benefits: "Avvio un po' più rapido e meno memoria occupata subito dopo l'accensione.".into(),
            risks: "Il programma non partirà da solo: aprilo a mano quando serve. Se sincronizza dati, lo farà solo da aperto.".into(),
            restore: "Ripristino automatico dal backup, oppure riattivalo da Gestione attività > Avvio.".into(),
            reversible: true,
            requires_admin: e.requires_admin,
            state: "applicable".into(),
            evidence: vec![format!("Comando: {}", e.command), format!("Tipo: {}", e.class_label)],
            ..Default::default()
        }
    }

    fn scan_services(&self, out: &mut ScanOutput) {
        if !self.runner.available() {
            return;
        }
        match lists::list_services(self.runner.as_ref()) {
            Err(e) => out.notes.push(format!("Servizi non leggibili: {e}")),
            Ok(list) => {
                for s in list.into_iter().filter(|s| s.candidate) {
                    out.actions.push(self.service_action(&s));
                }
            }
        }
    }

    fn service_action(&self, s: &ServiceInfo) -> ActionInfo {
        ActionInfo {
            id: "service_manual".into(),
            target: Some(s.name.clone()),
            title: format!("Avvio manuale per il servizio «{}»", s.display),
            tier: "C".into(),
            category: "Servizi".into(),
            problem: s.reason.clone(),
            why: "I servizi di programmi di terze parti avviati in automatico restano in esecuzione anche quando non usi il programma.".into(),
            changes: "Cambia il tipo di avvio da «Automatico» a «Manuale». Non ferma il servizio ora e non lo elimina.".into(),
            benefits: "Meno processi in background dopo il prossimo avvio.".into(),
            risks: "Il programma potrebbe non aggiornarsi, non sincronizzarsi o non rilevare i dispositivi finché non lo apri.".into(),
            restore: "Ripristino automatico del tipo di avvio dal backup.".into(),
            reversible: true,
            requires_admin: true,
            state: if self.is_admin { "applicable".into() } else { "unavailable".into() },
            state_reason: if self.is_admin { String::new() } else { "Serve avviare TARDIS PC come amministratore.".into() },
            evidence: vec![format!("Percorso: {}", s.path), format!("Stato: {}, avvio: {}", s.state, s.start_mode)],
            ..Default::default()
        }
    }

    fn scan_clean(&self, out: &mut ScanOutput) {
        for t in &self.clean_targets {
            let age = Self::clean_age(t);
            let r = cleaner::scan(&t.path, age, Duration::from_secs(6));
            let mut a = ActionInfo {
                id: "clean".into(),
                target: Some(t.id.into()),
                title: format!("Pulisci: {}", t.label),
                tier: t.tier.into(),
                category: "Pulizia".into(),
                problem: format!("{} contiene file vecchi che non servono più.", t.label),
                why: t.note.into(),
                changes: format!("Elimina i file più vecchi di {} ore in {}. Non segue collegamenti e non tocca cartelle personali.", age.as_secs() / 3600, t.path.display()),
                benefits: "Libera spazio su disco.".into(),
                risks: "I file eliminati non vanno nel Cestino e non si possono ripristinare. I file in uso vengono saltati.".into(),
                restore: "Non reversibile: i programmi ricreano da soli ciò che serve.".into(),
                reversible: false,
                requires_admin: t.needs_admin,
                estimated_bytes: Some(r.bytes),
                evidence: vec![format!("{} file, {}{}", r.files, human(r.bytes), if r.truncated { " (stima parziale)" } else { "" })],
                ..Default::default()
            };
            if t.needs_admin && !self.is_admin {
                a.state = "unavailable".into();
                a.state_reason = "Serve avviare TARDIS PC come amministratore.".into();
            } else if r.bytes == 0 {
                a.state = "already_applied".into();
                a.state_reason = "Niente da pulire.".into();
            } else {
                a.state = "applicable".into();
            }
            out.actions.push(a);
        }
    }

    fn clean_age(t: &CleanTarget) -> Duration {
        Duration::from_secs(if t.tier == "B" { 3600 } else { 86_400 })
    }

    fn scan_group(&self, out: &mut ScanOutput) {
        if !self.runner.available() {
            return;
        }
        let Ok(v) = self.runner.run_json(&scripts::ACT_GROUP, Some(&json!({ "mode": "read" })), T) else { return };
        let was = v["was_member"].as_bool().unwrap_or(false);
        if was || self.is_admin {
            return;
        }
        out.actions.push(ActionInfo {
            id: "perf_group".into(),
            title: "Consenti la misura degli FPS senza amministratore".into(),
            tier: "B".into(),
            category: "Giochi".into(),
            problem: "Per misurare gli FPS reali serve leggere gli eventi grafici di Windows, riservati agli amministratori.".into(),
            why: "Aggiungendo il tuo utente al gruppo «Performance Log Users» puoi misurare gli FPS senza avviare TARDIS PC come amministratore.".into(),
            changes: "Aggiunge l'utente corrente al gruppo locale «Performance Log Users». Richiede una volta i diritti di amministratore.".into(),
            benefits: "Abilita il registratore di sessioni di gioco con FPS reali.".into(),
            risks: "Quell'utente potrà leggere contatori e tracce di prestazioni del sistema. Non concede altri diritti.".into(),
            restore: "Ripristino automatico dal backup (rimozione dal gruppo). Serve di nuovo l'amministratore.".into(),
            reversible: true,
            requires_admin: true,
            requires_restart: true,
            state: "unavailable".into(),
            state_reason: "Serve avviare TARDIS PC come amministratore per questa modifica; poi riesegui l'accesso a Windows.".into(),
            ..Default::default()
        });
    }

    // ───────────────────────────── Applicazione ─────────────────────────────

    pub fn apply(&self, action_id: &str, target: Option<&str>, confirmed: bool) -> Result<ApplyOutcome> {
        if !confirmed {
            bail!("Serve la conferma esplicita dell'utente per applicare una modifica.");
        }
        if !self.runner.available() && action_id != "clean" {
            bail!("Questa modifica è disponibile solo su Windows.");
        }
        let res = match action_id {
            "gamedvr_off" | "gamemode_on" => self.apply_registry(action_id),
            "power_plan" => self.apply_power(target.ok_or_else(|| anyhow!("piano mancante"))?),
            "startup_disable" => self.apply_startup(target.ok_or_else(|| anyhow!("voce mancante"))?),
            "service_manual" => self.apply_service(target.ok_or_else(|| anyhow!("servizio mancante"))?),
            "clean" => self.apply_clean(target.ok_or_else(|| anyhow!("cartella mancante"))?),
            "perf_group" => self.apply_group(),
            other => bail!("Azione sconosciuta o non modificabile da TARDIS PC: {other}"),
        };
        match &res {
            Ok(o) => self.record(action_id, &o.title, "applicata", o.backup_id.as_deref(), &o.details.join("; ")),
            Err(e) => self.record(action_id, action_id, "fallita", None, &e.to_string()),
        }
        res
    }

    fn require_admin(&self, what: &str) -> Result<()> {
        if !self.is_admin {
            bail!("{what} richiede i diritti di amministratore: riavvia TARDIS PC come amministratore.");
        }
        Ok(())
    }

    /// Salva il backup, applica, verifica; se la verifica fallisce prova a ripristinare.
    fn guarded(&self, action_id: &str, title: &str, payload: Value, apply: impl FnOnce() -> Result<()>, verify: impl FnOnce() -> Result<()>, undo: impl FnOnce() -> Result<()>) -> Result<String> {
        let id = self.backups.create(&self.device_id, action_id, title, &payload)?;
        if let Err(e) = apply() {
            // L'applicazione può essere fallita a metà: riporta tutto com'era, poi elimina il backup inutile.
            let undo_res = undo();
            if undo_res.is_ok() {
                self.backups.discard(&id);
            }
            return Err(anyhow!("Modifica non riuscita: {e}{}", if undo_res.is_err() { format!(" (il ripristino automatico non è riuscito: usa il backup {id})") } else { String::new() }));
        }
        if let Err(e) = verify() {
            let undo_res = undo();
            return Err(anyhow!("La modifica non risulta applicata correttamente ({e}); {}", if undo_res.is_ok() { "stato precedente ripristinato.".to_string() } else { format!("il ripristino automatico non è riuscito: usa il backup {id}.") }));
        }
        Ok(id)
    }

    fn apply_registry(&self, action_id: &str) -> Result<ApplyOutcome> {
        let items = reg_items(action_id).ok_or_else(|| anyhow!("azione non valida"))?;
        let title = match action_id {
            "gamedvr_off" => "Registrazione in background di Game Bar disattivata",
            _ => "Modalità Gioco attivata",
        };
        let apply_items: Vec<Value> = items.iter().map(|i| json!({ "path": i.path, "name": i.name, "value": i.value })).collect();
        let before = self.runner.run_json(&scripts::ACT_REGISTRY, Some(&json!({ "mode": "read", "items": apply_items })), T)?;
        let prev = before["items"].clone();
        if !prev.is_array() {
            bail!("Impossibile leggere i valori attuali: nessuna modifica effettuata.");
        }
        let id = self.guarded(
            action_id,
            title,
            json!({ "kind": "registry", "items": prev }),
            || self.runner.run_json(&scripts::ACT_REGISTRY, Some(&json!({ "mode": "apply", "items": apply_items })), T).map(|_| ()),
            || {
                let now = self.runner.run_json(&scripts::ACT_REGISTRY, Some(&json!({ "mode": "read", "items": apply_items })), T)?;
                for (want, got) in items.iter().zip(now["items"].as_array().cloned().unwrap_or_default()) {
                    if got["value"].as_i64() != Some(want.value) {
                        bail!("{} vale {:?}", want.name, got["value"]);
                    }
                }
                Ok(())
            },
            || self.runner.run_json(&scripts::ACT_REGISTRY, Some(&json!({ "mode": "restore", "items": prev })), T).map(|_| ()),
        )?;
        Ok(ApplyOutcome {
            ok: true,
            action_id: action_id.into(),
            title: title.into(),
            message: "Modifica applicata e verificata. Puoi ripristinarla dalla sezione Backup.".into(),
            backup_id: Some(id),
            details: items.iter().map(|i| format!("{} = {}", i.name, i.value)).collect(),
            ..Default::default()
        })
    }

    fn apply_power(&self, guid: &str) -> Result<ApplyOutcome> {
        let guid = guid.to_lowercase();
        if !is_guid(&guid) {
            bail!("Identificatore del piano non valido.");
        }
        let known = self.known_plans.lock().map(|k| k.clone()).unwrap_or_default();
        if !known.contains(&guid) {
            bail!("Il piano non risulta tra quelli presenti: esegui di nuovo l'analisi.");
        }
        let before = self.runner.run_json(&scripts::ACT_POWER, Some(&json!({ "mode": "read", "guid": guid })), T)?;
        let prev = before["previous_guid"].as_str().unwrap_or("").to_lowercase();
        if !is_guid(&prev) {
            bail!("Non riesco a leggere il piano attuale: nessuna modifica effettuata.");
        }
        let title = "Piano di alimentazione cambiato";
        let id = self.guarded(
            "power_plan",
            title,
            json!({ "kind": "power", "previous_guid": prev }),
            || self.runner.run_json(&scripts::ACT_POWER, Some(&json!({ "mode": "apply", "guid": guid })), T).map(|_| ()),
            || {
                let now = self.runner.run_json(&scripts::ACT_POWER, Some(&json!({ "mode": "read", "guid": guid })), T)?;
                if now["previous_guid"].as_str().map(|s| s.to_lowercase()) != Some(guid.clone()) {
                    bail!("il piano attivo non è quello richiesto");
                }
                Ok(())
            },
            || self.runner.run_json(&scripts::ACT_POWER, Some(&json!({ "mode": "apply", "guid": prev })), T).map(|_| ()),
        )?;
        Ok(ApplyOutcome { ok: true, action_id: "power_plan".into(), title: title.into(), message: "Piano cambiato. Puoi tornare al precedente dalla sezione Backup.".into(), backup_id: Some(id), details: vec![format!("{prev} → {guid}")], ..Default::default() })
    }

    fn apply_startup(&self, target: &str) -> Result<ApplyOutcome> {
        let (loc, name) = target.split_once("::").ok_or_else(|| anyhow!("voce non valida"))?;
        let list = lists::list_startup(self.runner.as_ref())?;
        let e = list.iter().find(|e| e.id == loc && e.name == name).ok_or_else(|| anyhow!("La voce non esiste più: esegui di nuovo l'analisi."))?;
        if matches!(e.class.as_str(), "system" | "security" | "driver") {
            bail!("«{}» è un componente protetto: TARDIS PC non lo disattiva.", e.name);
        }
        if !startup_approved_ok(&e.approved_path) {
            bail!("Percorso di registro non riconosciuto: nessuna modifica effettuata.");
        }
        if e.requires_admin {
            self.require_admin("Disattivare una voce valida per tutti gli utenti")?;
        }
        let ap = e.approved_path.clone();
        let nm = e.name.clone();
        let before = self.runner.run_json(&scripts::ACT_STARTUP, Some(&json!({ "mode": "read", "approved_path": ap, "name": nm })), T)?;
        let prev = before["previous"].clone();
        let title = format!("Avvio automatico di «{nm}» disattivato");
        let id = self.guarded(
            "startup_disable",
            &title,
            json!({ "kind": "startup", "approved_path": ap, "name": nm, "previous": prev }),
            || self.runner.run_json(&scripts::ACT_STARTUP, Some(&json!({ "mode": "apply", "approved_path": ap, "name": nm, "enable": false })), T).map(|_| ()),
            || {
                let now = self.runner.run_json(&scripts::ACT_STARTUP, Some(&json!({ "mode": "read", "approved_path": ap, "name": nm })), T)?;
                let first = now["previous"].as_array().and_then(|a| a.first()).and_then(|v| v.as_i64()).unwrap_or(2);
                if first & 1 != 1 {
                    bail!("la voce risulta ancora attiva");
                }
                Ok(())
            },
            || self.runner.run_json(&scripts::ACT_STARTUP, Some(&json!({ "mode": "restore", "approved_path": ap, "name": nm, "previous": prev })), T).map(|_| ()),
        )?;
        Ok(ApplyOutcome { ok: true, action_id: "startup_disable".into(), title, message: "La voce è stata disattivata (non eliminata). Vale dal prossimo avvio di Windows.".into(), backup_id: Some(id), details: vec![e.command.clone()], ..Default::default() })
    }

    fn apply_service(&self, name: &str) -> Result<ApplyOutcome> {
        self.require_admin("Cambiare un servizio")?;
        let list = lists::list_services(self.runner.as_ref())?;
        let s = list.iter().find(|s| s.name == name).ok_or_else(|| anyhow!("Servizio non trovato: esegui di nuovo l'analisi."))?;
        if !s.candidate {
            bail!("Il servizio «{}» non rientra tra quelli modificabili da TARDIS PC.", s.display);
        }
        let before = self.runner.run_json(&scripts::ACT_SERVICE, Some(&json!({ "mode": "read", "name": name })), T)?;
        let pm = before["previous_mode"].as_str().unwrap_or("").to_string();
        let pd = before["previous_delayed"].as_bool().unwrap_or(false);
        if pm.is_empty() {
            bail!("Non riesco a leggere il tipo di avvio attuale: nessuna modifica effettuata.");
        }
        let title = format!("Servizio «{}» impostato su avvio manuale", s.display);
        let restore_mode = mode_to_sc(&pm, pd);
        let id = self.guarded(
            "service_manual",
            &title,
            json!({ "kind": "service", "name": name, "previous_mode": pm, "previous_delayed": pd }),
            || self.runner.run_json(&scripts::ACT_SERVICE, Some(&json!({ "mode": "apply", "name": name, "start_mode": "demand" })), T).map(|_| ()),
            || {
                let now = self.runner.run_json(&scripts::ACT_SERVICE, Some(&json!({ "mode": "read", "name": name })), T)?;
                if !now["previous_mode"].as_str().unwrap_or("").eq_ignore_ascii_case("manual") {
                    bail!("il servizio non risulta in avvio manuale");
                }
                Ok(())
            },
            || self.runner.run_json(&scripts::ACT_SERVICE, Some(&json!({ "mode": "apply", "name": name, "start_mode": restore_mode })), T).map(|_| ()),
        )?;
        Ok(ApplyOutcome { ok: true, action_id: "service_manual".into(), title, message: "Servizio impostato su manuale. Il servizio in esecuzione non è stato fermato.".into(), backup_id: Some(id), details: vec![format!("{pm} → Manual")], ..Default::default() })
    }

    fn apply_group(&self) -> Result<ApplyOutcome> {
        self.require_admin("Aggiungere l'utente a un gruppo")?;
        let before = self.runner.run_json(&scripts::ACT_GROUP, Some(&json!({ "mode": "read" })), T)?;
        let was = before["was_member"].as_bool().unwrap_or(false);
        let title = "Utente aggiunto al gruppo «Performance Log Users»";
        let id = self.guarded(
            "perf_group",
            title,
            json!({ "kind": "group", "was_member": was }),
            || self.runner.run_json(&scripts::ACT_GROUP, Some(&json!({ "mode": "add" })), T).map(|_| ()),
            || {
                let now = self.runner.run_json(&scripts::ACT_GROUP, Some(&json!({ "mode": "read" })), T)?;
                if !now["was_member"].as_bool().unwrap_or(false) {
                    bail!("l'utente non risulta nel gruppo");
                }
                Ok(())
            },
            || if was { Ok(()) } else { self.runner.run_json(&scripts::ACT_GROUP, Some(&json!({ "mode": "remove" })), T).map(|_| ()) },
        )?;
        Ok(ApplyOutcome { ok: true, action_id: "perf_group".into(), title: title.into(), message: "Fatto. Per rendere effettiva la modifica esci da Windows e rientra (o riavvia).".into(), backup_id: Some(id), requires_restart: true, ..Default::default() })
    }

    fn apply_clean(&self, target: &str) -> Result<ApplyOutcome> {
        let t = self.clean_targets.iter().find(|t| t.id == target).ok_or_else(|| anyhow!("Cartella di pulizia non riconosciuta."))?;
        if t.needs_admin {
            self.require_admin("Questa pulizia")?;
        }
        let r = cleaner::clean(&t.path, Self::clean_age(t), Duration::from_secs(120));
        let title = format!("Pulizia: {}", t.label);
        let mut details = vec![format!("{} file eliminati, {} saltati (in uso o protetti)", r.deleted_files, r.skipped_files)];
        if r.truncated {
            details.push("Pulizia interrotta per tempo massimo: puoi rilanciarla.".into());
        }
        details.extend(r.errors.iter().take(5).cloned());
        if r.deleted_files == 0 && !r.errors.is_empty() {
            bail!("Nessun file eliminato: {}", r.errors[0]);
        }
        Ok(ApplyOutcome { ok: true, action_id: "clean".into(), title, message: format!("Liberati {}.", human(r.freed_bytes)), freed_bytes: Some(r.freed_bytes), details, ..Default::default() })
    }

    // ───────────────────────────── Ripristino ─────────────────────────────

    pub fn restore(&self, backup_id: &str) -> Result<ApplyOutcome> {
        let b = self.backups.get(backup_id)?.ok_or_else(|| anyhow!("Backup non trovato."))?;
        if b.device_id != self.device_id {
            bail!("Il backup appartiene a un altro PC.");
        }
        if b.restored_ms.is_some() {
            bail!("Questo backup è già stato ripristinato.");
        }
        let p = &b.payload;
        match p["kind"].as_str().unwrap_or("") {
            "registry" => {
                self.runner.run_json(&scripts::ACT_REGISTRY, Some(&json!({ "mode": "restore", "items": p["items"] })), T)?;
            }
            "startup" => {
                let ap = p["approved_path"].as_str().unwrap_or("");
                if !startup_approved_ok(ap) {
                    bail!("Backup con percorso non riconosciuto.");
                }
                self.runner.run_json(&scripts::ACT_STARTUP, Some(&json!({ "mode": "restore", "approved_path": ap, "name": p["name"], "previous": p["previous"] })), T)?;
            }
            "service" => {
                self.require_admin("Ripristinare un servizio")?;
                let mode = mode_to_sc(p["previous_mode"].as_str().unwrap_or(""), p["previous_delayed"].as_bool().unwrap_or(false));
                self.runner.run_json(&scripts::ACT_SERVICE, Some(&json!({ "mode": "apply", "name": p["name"], "start_mode": mode })), T)?;
            }
            "power" => {
                let g = p["previous_guid"].as_str().unwrap_or("");
                if !is_guid(g) {
                    bail!("Backup non valido.");
                }
                self.runner.run_json(&scripts::ACT_POWER, Some(&json!({ "mode": "apply", "guid": g })), T)?;
            }
            "group" => {
                self.require_admin("Rimuovere l'utente da un gruppo")?;
                if !p["was_member"].as_bool().unwrap_or(false) {
                    self.runner.run_json(&scripts::ACT_GROUP, Some(&json!({ "mode": "remove" })), T)?;
                }
            }
            other => bail!("Tipo di backup non ripristinabile: {other}"),
        }
        self.backups.mark_restored(backup_id)?;
        self.record(&b.action_id, &b.title, "ripristinata", Some(backup_id), "");
        Ok(ApplyOutcome { ok: true, action_id: b.action_id, title: b.title, message: "Stato precedente ripristinato.".into(), backup_id: Some(backup_id.into()), ..Default::default() })
    }

    // ───────────────────────────── Processi ─────────────────────────────

    /// Chiude tutte le istanze di un programma. Rifiuta i processi protetti (Windows, sicurezza,
    /// driver, TARDIS PC stesso). I dati non salvati del programma andranno persi: l'interfaccia
    /// deve chiederlo all'utente prima di passare `confirmed = true`.
    pub fn close_process(&self, name: &str, confirmed: bool) -> Result<ClosedInfo> {
        if !confirmed {
            bail!("Serve la conferma esplicita dell'utente.");
        }
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let mut info = ClosedInfo { name: name.into(), ..Default::default() };
        let mut matched = false;
        for p in sys.processes().values() {
            let pname = p.name().to_string_lossy().to_string();
            if !pname.eq_ignore_ascii_case(name) {
                continue;
            }
            matched = true;
            let exe = p.exe().map(|e| e.to_string_lossy().to_string());
            let c = processes::classify(&pname, exe.as_deref());
            if !c.closable {
                bail!("«{pname}» è un componente protetto ({}): TARDIS PC non lo chiude.", c.label);
            }
            if p.kill() {
                info.closed += 1;
            } else {
                info.failed += 1;
            }
        }
        if !matched {
            bail!("Il programma «{name}» non è in esecuzione.");
        }
        self.record("close_process", &format!("Chiuso «{name}»"), if info.closed > 0 { "applicata" } else { "fallita" }, None, &format!("chiusi {}, non riusciti {}", info.closed, info.failed));
        Ok(info)
    }
}

fn opt(v: Option<u64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_else(|| "non impostato".into())
}

pub fn human(b: u64) -> String {
    let b = b as f64;
    if b >= 1_073_741_824.0 {
        format!("{:.1} GB", b / 1_073_741_824.0)
    } else if b >= 1_048_576.0 {
        format!("{:.0} MB", b / 1_048_576.0)
    } else if b >= 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{b:.0} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use crate::ps::Script;
    use std::collections::HashMap;

    #[derive(Default)]
    struct State {
        reg: HashMap<(String, String), i64>,
        startup: HashMap<String, Vec<i64>>,
        svc_mode: HashMap<String, (String, bool)>,
        power: String,
        group: bool,
        fail_apply: bool,
        calls: Vec<String>,
    }

    struct Fake(Mutex<State>);

    impl Runner for Fake {
        fn available(&self) -> bool {
            true
        }
        fn run_json(&self, s: &Script, params: Option<&Value>, _t: Duration) -> Result<Value> {
            let mut st = self.0.lock().unwrap();
            let p = params.cloned().unwrap_or(Value::Null);
            let mode = p["mode"].as_str().unwrap_or("").to_string();
            st.calls.push(format!("{}:{}", s.name, mode));
            if st.fail_apply && mode == "apply" && s.name != "act_power" {
                bail!("errore simulato");
            }
            match s.name {
                "act_registry" => {
                    let mut res = vec![];
                    for it in p["items"].as_array().cloned().unwrap_or_default() {
                        let key = (it["path"].as_str().unwrap().to_string(), it["name"].as_str().unwrap().to_string());
                        let cur = st.reg.get(&key).copied();
                        res.push(json!({ "path": key.0, "name": key.1, "existed": cur.is_some(), "value": cur }));
                        if mode == "apply" {
                            st.reg.insert(key, it["value"].as_i64().unwrap());
                        } else if mode == "restore" {
                            if it["existed"].as_bool().unwrap_or(false) {
                                st.reg.insert(key, it["value"].as_i64().unwrap());
                            } else {
                                st.reg.remove(&key);
                            }
                        }
                    }
                    Ok(json!({ "items": res }))
                }
                "startup" => Ok(json!({ "items": [
                    { "id": "hkcu_run", "name": "Discord", "command": "\"C:\\Users\\x\\AppData\\Local\\Discord\\Discord.exe\"", "exe": "C:\\Users\\x\\AppData\\Local\\Discord\\Discord.exe", "scope": "user", "location": "HKCU\\Run", "approved_path": "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run", "enabled": true, "exists": true, "kind": "registry" },
                    { "id": "hkcu_run", "name": "SecurityHealth", "command": "C:\\Windows\\System32\\SecurityHealthSystray.exe", "exe": "C:\\Windows\\System32\\SecurityHealthSystray.exe", "scope": "user", "location": "HKCU\\Run", "approved_path": "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run", "enabled": true, "exists": true, "kind": "registry" },
                    { "id": "hkcu_run", "name": "Malevola", "command": "C:\\x.exe", "exe": "C:\\x.exe", "scope": "user", "location": "HKCU\\Run", "approved_path": "HKLM:\\SYSTEM\\CurrentControlSet\\Services", "enabled": true, "exists": true, "kind": "registry" }
                ]})),
                "act_startup" => {
                    let name = p["name"].as_str().unwrap_or("").to_string();
                    let prev = st.startup.get(&name).cloned();
                    match mode.as_str() {
                        "apply" => {
                            st.startup.insert(name.clone(), if p["enable"].as_bool().unwrap_or(true) { vec![2, 0, 0] } else { vec![3, 0, 0] });
                        }
                        "restore" => match p["previous"].as_array() {
                            Some(a) => {
                                st.startup.insert(name.clone(), a.iter().map(|v| v.as_i64().unwrap()).collect());
                            }
                            None => {
                                st.startup.remove(&name);
                            }
                        },
                        _ => {}
                    }
                    Ok(json!({ "previous": prev, "name": name }))
                }
                "services" => Ok(json!({ "services": [
                    { "name": "EpicOnlineServices", "display": "Epic Online Services", "state": "Running", "start_mode": "Auto", "path": "C:\\Program Files (x86)\\Epic Games\\Launcher\\Portal\\Binaries\\EpicOnlineServices.exe", "delayed": false },
                    { "name": "Spooler", "display": "Spooler di stampa", "state": "Running", "start_mode": "Auto", "path": "C:\\Windows\\System32\\spoolsv.exe", "delayed": false }
                ]})),
                "act_service" => {
                    let name = p["name"].as_str().unwrap_or("").to_string();
                    let cur = st.svc_mode.get(&name).cloned().unwrap_or(("Auto".into(), false));
                    if mode == "apply" {
                        let m = p["start_mode"].as_str().unwrap();
                        let (label, delayed) = match m {
                            "demand" => ("Manual", false),
                            "delayed-auto" => ("Auto", true),
                            "disabled" => ("Disabled", false),
                            _ => ("Auto", false),
                        };
                        st.svc_mode.insert(name.clone(), (label.into(), delayed));
                    }
                    Ok(json!({ "previous_mode": cur.0, "previous_delayed": cur.1, "name": name }))
                }
                "act_power" => {
                    let prev = st.power.clone();
                    if mode == "apply" {
                        if st.fail_apply {
                            bail!("errore simulato");
                        }
                        st.power = p["guid"].as_str().unwrap().to_string();
                    }
                    Ok(json!({ "previous_guid": prev, "guid": p["guid"] }))
                }
                "act_group" => {
                    let was = st.group;
                    match mode.as_str() {
                        "add" => st.group = true,
                        "remove" => st.group = false,
                        _ => {}
                    }
                    Ok(json!({ "was_member": was }))
                }
                other => bail!("script non simulato: {other}"),
            }
        }
    }

    fn setup(admin: bool) -> (Optimizer, Arc<Fake>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Db::open_in_memory().unwrap());
        let log = Arc::new(OpLog::new(db.clone(), dir.path().join("log.txt")));
        let backups = Arc::new(BackupStore::new(db.clone(), dir.path().join("backup")));
        let fake = Arc::new(Fake(Mutex::new(State { power: POWER_SAVER.into(), ..Default::default() })));
        let o = Optimizer::new(fake.clone(), db, backups, log, "dev1".into(), admin).with_clean_targets(vec![]);
        (o, fake, dir)
    }

    fn inv() -> Inventory {
        let mut i = Inventory { is_windows: true, ..Default::default() };
        i.gaming = GamingSettings { dvr_enabled: Some(1), app_capture: Some(1), game_mode_auto: Some(0), ..Default::default() };
        i.power = PowerInfo { active_guid: POWER_SAVER.into(), active_name: "Risparmio energia".into(), plans: vec![PowerPlan { guid: POWER_SAVER.into(), name: "Risparmio energia".into() }, PowerPlan { guid: BALANCED.into(), name: "Bilanciato".into() }], has_battery: Some(false) };
        i
    }

    #[test]
    fn no_change_without_explicit_confirmation() {
        let (o, f, _d) = setup(true);
        assert!(o.apply("gamedvr_off", None, false).is_err());
        assert!(f.0.lock().unwrap().calls.is_empty(), "nessuno script deve partire senza conferma");
    }

    #[test]
    fn registry_change_saves_backup_before_applying_and_restores_exactly() {
        let (o, f, _d) = setup(true);
        {
            let mut st = f.0.lock().unwrap();
            st.reg.insert((r"HKCU:\System\GameConfigStore".into(), "GameDVR_Enabled".into()), 1);
            // AppCaptureEnabled non esiste: il ripristino deve rimuoverlo
        }
        let out = o.apply("gamedvr_off", None, true).unwrap();
        let backup_id = out.backup_id.clone().unwrap();
        {
            let st = f.0.lock().unwrap();
            assert_eq!(st.reg[&(r"HKCU:\System\GameConfigStore".to_string(), "GameDVR_Enabled".to_string())], 0);
            let calls = &st.calls;
            let first_apply = calls.iter().position(|c| c == "act_registry:apply").unwrap();
            let first_read = calls.iter().position(|c| c == "act_registry:read").unwrap();
            assert!(first_read < first_apply, "la lettura dello stato precedente viene prima della modifica");
        }
        assert!(o.backups.get(&backup_id).unwrap().is_some());
        o.restore(&backup_id).unwrap();
        let st = f.0.lock().unwrap();
        assert_eq!(st.reg[&(r"HKCU:\System\GameConfigStore".to_string(), "GameDVR_Enabled".to_string())], 1);
        assert!(!st.reg.contains_key(&(r"HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR".to_string(), "AppCaptureEnabled".to_string())), "un valore che non esisteva torna a non esistere");
        drop(st);
        assert!(o.restore(&backup_id).is_err(), "un backup si ripristina una sola volta");
        let hist = o.history(10).unwrap();
        assert_eq!(hist[0]["status"], "ripristinata");
    }

    #[test]
    fn failed_apply_rolls_back_and_leaves_no_orphan_backup() {
        let (o, f, _d) = setup(true);
        f.0.lock().unwrap().fail_apply = true;
        let err = o.apply("gamemode_on", None, true).unwrap_err().to_string();
        assert!(err.contains("non riuscita"));
        assert!(o.backups.list("dev1", 10).unwrap().is_empty());
        assert_eq!(o.history(10).unwrap()[0]["status"], "fallita");
    }

    #[test]
    fn startup_protected_and_foreign_registry_paths_are_refused() {
        let (o, f, _d) = setup(true);
        assert!(o.apply("startup_disable", Some("hkcu_run::SecurityHealth"), true).unwrap_err().to_string().contains("protetto"));
        assert!(o.apply("startup_disable", Some("hkcu_run::Malevola"), true).unwrap_err().to_string().contains("non riconosciuto"));
        assert!(o.apply("startup_disable", Some("hkcu_run::Inventata"), true).is_err());
        assert!(f.0.lock().unwrap().startup.is_empty(), "nessuna scrittura");
        let ok = o.apply("startup_disable", Some("hkcu_run::Discord"), true).unwrap();
        assert_eq!(f.0.lock().unwrap().startup["Discord"][0], 3);
        o.restore(&ok.backup_id.unwrap()).unwrap();
        assert!(!f.0.lock().unwrap().startup.contains_key("Discord"), "lo stato iniziale (assenza di valore) viene ripristinato");
    }

    #[test]
    fn services_need_admin_and_only_listed_candidates_can_change() {
        let (o, _f, _d) = setup(false);
        assert!(o.apply("service_manual", Some("EpicOnlineServices"), true).unwrap_err().to_string().contains("amministratore"));
        let (o, f, _d) = setup(true);
        if cfg!(windows) {
            return; // il percorso di Windows dipende da %SystemRoot% reale
        }
        assert!(o.apply("service_manual", Some("Spooler"), true).is_err(), "servizio di Windows: mai");
        assert!(o.apply("service_manual", Some("NonEsiste"), true).is_err());
        let ok = o.apply("service_manual", Some("EpicOnlineServices"), true).unwrap();
        assert_eq!(f.0.lock().unwrap().svc_mode["EpicOnlineServices"].0, "Manual");
        o.restore(&ok.backup_id.unwrap()).unwrap();
        assert_eq!(f.0.lock().unwrap().svc_mode["EpicOnlineServices"].0, "Auto");
    }

    #[test]
    fn power_plan_only_among_known_plans() {
        let (o, f, _d) = setup(true);
        assert!(o.apply("power_plan", Some(BALANCED), true).is_err(), "prima serve l'analisi");
        let s = o.scan(&inv());
        assert!(s.actions.iter().any(|a| a.id == "power_plan" && a.state == "applicable"));
        assert!(o.apply("power_plan", Some("00000000-0000-0000-0000-000000000000"), true).is_err());
        assert!(o.apply("power_plan", Some("'; calc"), true).is_err());
        let ok = o.apply("power_plan", Some(BALANCED), true).unwrap();
        assert_eq!(f.0.lock().unwrap().power, BALANCED);
        o.restore(&ok.backup_id.unwrap()).unwrap();
        assert_eq!(f.0.lock().unwrap().power, POWER_SAVER);
    }

    #[test]
    fn scan_reports_state_honestly() {
        let (o, _f, _d) = setup(false);
        let s = o.scan(&inv());
        let get = |id: &str| s.actions.iter().find(|a| a.id == id).unwrap();
        assert_eq!(get("gamedvr_off").state, "applicable");
        assert_eq!(get("gamemode_on").state, "applicable");
        assert_eq!(get("hags_info").state, "info");
        assert!(!get("hags_info").reversible);
        // dati assenti = informazione, mai «problema»
        let mut empty = inv();
        empty.gaming = GamingSettings::default();
        let s = o.scan(&empty);
        assert_eq!(s.actions.iter().find(|a| a.id == "gamedvr_off").unwrap().state, "info");
        // tutte le azioni hanno la spiegazione completa richiesta
        for a in &s.actions {
            assert!(!a.problem.is_empty() && !a.why.is_empty() && !a.changes.is_empty() && !a.risks.is_empty() && !a.restore.is_empty(), "{} incompleta", a.id);
        }
    }

    #[test]
    fn cleanup_reports_estimate_and_frees_space() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("a").join("b").join("Temp");
        std::fs::create_dir_all(&root).unwrap();
        let f = root.join("vecchio.tmp");
        std::fs::write(&f, vec![0u8; 4096]).unwrap();
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(5 * 86_400)).unwrap();
        let (o, _fk, _d) = setup(true);
        let o = o.with_clean_targets(vec![CleanTarget { id: "user_temp", label: "Temp di prova", path: root.clone(), needs_admin: false, tier: "A", note: "nota" }]);
        let s = o.scan(&Inventory::default());
        let a = s.actions.iter().find(|a| a.id == "clean").unwrap();
        assert_eq!(a.estimated_bytes, Some(4096));
        assert!(!a.reversible && a.risks.contains("non vanno nel Cestino"));
        assert!(o.apply("clean", Some("../etc"), true).is_err());
        let out = o.apply("clean", Some("user_temp"), true).unwrap();
        assert_eq!(out.freed_bytes, Some(4096));
        assert!(!f.exists());
    }

    #[test]
    fn closing_protected_process_is_refused_even_if_confirmed() {
        let (o, _f, _d) = setup(true);
        assert!(o.close_process("explorer.exe", false).is_err());
        // Non essendo in esecuzione su Linux la richiesta fallisce comunque senza uccidere nulla.
        assert!(o.close_process("explorer.exe", true).is_err());
        assert!(o.close_process("tardis-pc.exe", true).is_err());
    }
}
