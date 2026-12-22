//! Oggetto applicativo `Core`: possiede tutti i servizi e smista i comandi dell'interfaccia.
//! L'interfaccia (Tauri o il ponte di sviluppo) chiama solo `Core::dispatch(comando, argomenti)`.

use crate::backup::BackupStore;
use crate::crashes::CrashReport;
mod args;
mod autocmds;
mod cleancmds;
mod devicecmds;
mod gamecmds;
mod gamemodecmds;
mod healthcmds;
mod jobs;
mod livecmds;
mod optcmds;
mod sessioncmds;
mod tidycmds;
mod wincmds;

use crate::db::{now_ms, Db};
use crate::deepclean::{self, GameProfile, UserGame};
use crate::devices::Devices;
use crate::diagnose::{self, BgProc, DiagInput};
use crate::diagnostics;
use crate::drivers::{self, DriverScan, UpdateScan};
use crate::games::{self, Roots};
use crate::health::{self, HealthConfig, HealthInputs, HealthReport};
use crate::history;
use crate::inventory;
use crate::lists;
use crate::lol::{self, LolReport};
use crate::model::{Device, Inventory};
use crate::monitor::Monitor;
use crate::oplog::OpLog;
use crate::optimizer::Optimizer;
use crate::paths::Paths;
use crate::processes;
use crate::ps::{self, scripts, Ps, Runner};
use crate::report::{self, ReportData};
use crate::restore;
use crate::secure::SecureDir;
use crate::sensors::SensorHub;
use crate::session::Recorder;
use crate::stability::StabilityReport;
use crate::storage;
use crate::thermal;
use crate::tuning;
use crate::verdict;
use crate::{maintenance, updates_overview};
use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use args::args;
use jobs::Jobs;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
struct State {
    inv: Option<Inventory>,
    stability: Option<StabilityReport>,
    drivers: Option<DriverScan>,
    updates: Option<UpdateScan>,
    lol: Option<LolReport>,
    crashes: Option<CrashReport>,
    clean_cache: Option<(i64, Vec<deepclean::Entry>)>,
    tidy: Option<crate::tidy::Registry>,
    scan_state: BTreeMap<String, String>,
}

pub struct Core {
    pub paths: Paths,
    pub db: Arc<Db>,
    pub log: Arc<OpLog>,
    pub ps: Ps,
    pub hub: Arc<SensorHub>,
    pub monitor: Arc<Monitor>,
    pub devices: Devices,
    pub backups: Arc<BackupStore>,
    pub optimizer: Optimizer,
    pub recorder: Recorder,
    pub local: Device,
    pub is_admin: bool,
    sidecar: Mutex<Option<std::process::Child>>,
    state: Mutex<State>,
    jobs: Jobs,
    /// Avvio e fine della modalità gioco: uno alla volta.
    gamemode_gate: Mutex<()>,
    /// Da amministratore: script e componenti da eseguire stanno qui (vedi `secure`). Ultimo campo: si cancella per ultimo.
    _secure: Option<SecureDir>,
}

/// «id:ms,id:ms»: i passi della guida agli arresti anomali segnati come fatti, con la data in millisecondi. Solo id noti, uno per passo.
fn crashfix_done_valid(v: &str) -> bool {
    if v.is_empty() {
        return true;
    }
    if v.len() > 300 {
        return false;
    }
    let mut seen = std::collections::HashSet::new();
    v.split(',').all(|it| match it.split_once(':') {
        Some((id, ms)) => crate::crashes::STEP_IDS.contains(&id) && seen.insert(id) && (10..=14).contains(&ms.len()) && ms.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    })
}

/// Domini ufficiali verso cui l'app può aprire il browser. Niente altro.
pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    if host.contains('@') || host.contains(':') || host.is_empty() {
        return false;
    }
    [
        "nvidia.com",
        "amd.com",
        "intel.com",
        "microsoft.com",
        "riotgames.com",
        "support-leagueoflegends.riotgames.com",
        "asus.com",
        "msi.com",
        "gigabyte.com",
        "asrock.com",
        "dell.com",
        "hp.com",
        "lenovo.com",
        "acer.com",
        "github.com",
    ]
    .iter()
    .any(|d| host == *d || host.ends_with(&format!(".{d}")))
        && (!host.ends_with("github.com")
            || url.starts_with("https://github.com/GameTechDev/PresentMon")
            || url.starts_with("https://github.com/LibreHardwareMonitor/")
            || url.starts_with("https://github.com/namazso/PawnIO.Setup"))
}

impl Drop for Core {
    fn drop(&mut self) {
        if let Ok(mut g) = self.sidecar.lock() {
            if let Some(c) = g.as_mut() {
                let _ = c.kill();
            }
        }
    }
}

impl Core {
    /// Apre il nucleo. Con `Some(cartella)` tutto sta lì (prove, sviluppo); con `None` si sceglie da soli
    /// (vedi `paths`).
    pub fn open(data_dir: Option<PathBuf>) -> Result<Arc<Core>> {
        Self::open_paths(Paths::resolve(data_dir)?)
    }

    /// Avvio dell'eseguibile ibrido: crea da solo cartelle e file necessari, estrae i componenti opzionali
    /// incorporati (PresentMon, sensori) e apre il nucleo. I problemi con i componenti non bloccano l'app:
    /// vengono registrati e l'interfaccia dichiara cosa manca.
    pub fn open_portable(embedded: &[crate::components::Embedded]) -> Result<Arc<Core>> {
        let (paths, secure, is_admin) = Self::prepare(Paths::resolve(None)?)?;
        let report = crate::components::extract(&paths.tools_dir, embedded);
        let core = Self::open_prepared(paths, secure, is_admin)?;
        if !report.written.is_empty() {
            core.log.info("sistema", &format!("Componenti preparati nella cartella dati: {}.", report.written.join(", ")));
        }
        for f in &report.failed {
            core.log.info("sistema", &format!("Componente non preparato: {f}"));
        }
        Ok(core)
    }

    pub fn open_paths(paths: Paths) -> Result<Arc<Core>> {
        let (paths, secure, is_admin) = Self::prepare(paths)?;
        Self::open_prepared(paths, secure, is_admin)
    }

    /// Da amministratore, su Windows, script e componenti passano nella cartella protetta. Se non si può creare l'app non
    /// si apre: eseguire con quei diritti file modificabili da chiunque sarebbe peggio.
    fn prepare(mut paths: Paths) -> Result<(Paths, Option<SecureDir>, bool)> {
        let is_admin = ps::is_elevated();
        if !(cfg!(windows) && is_admin) {
            return Ok((paths, None, is_admin));
        }
        let dir = SecureDir::create()?;
        paths.scripts_dir = dir.scripts_dir();
        paths.tools_dir = dir.tools_dir();
        Ok((paths, Some(dir), is_admin))
    }

    fn open_prepared(paths: Paths, secure: Option<SecureDir>, is_admin: bool) -> Result<Arc<Core>> {
        let db = Arc::new(Db::open(&paths.db_file)?);
        let log = Arc::new(OpLog::new(db.clone(), paths.log_file.clone()));
        let ps = if secure.is_some() { Ps::new_hardened(paths.scripts_dir.clone(), log.clone()) } else { Ps::new(paths.scripts_dir.clone(), log.clone()) };
        let hostname = sysinfo::System::host_name().unwrap_or_else(|| "Questo PC".into());
        let devices = Devices::new(db.clone());
        let local = devices.ensure_local(&hostname)?;
        let hub = SensorHub::new();
        hub.start(ps.clone());
        let monitor = Monitor::new(hub.clone());
        monitor.start();
        {
            // Storico delle temperature: ogni dieci minuti il monitor ci dice se il PC era a riposo o sotto sforzo.
            let rec = history::ThermalRecorder::default();
            let (dbc, logc) = (db.clone(), log.clone());
            monitor.subscribe(move |sample| {
                let items = rec.feed(sample);
                if !items.is_empty() {
                    logc.warn_if_err("Storico delle temperature non salvato", history::store_temps(&dbc, sample.ts_ms, &items));
                }
            });
        }
        let backups = Arc::new(BackupStore::new(db.clone(), paths.backups_dir.clone()));
        let runner: Arc<dyn Runner> = Arc::new(ps.clone());
        let optimizer = Optimizer::new(runner, db.clone(), backups.clone(), log.clone(), local.id.clone(), is_admin);
        let mut tool_dirs: Vec<PathBuf> = vec![paths.tools_dir.clone()];
        // Da amministratore si esegue solo ciò che sta nella cartella protetta.
        if secure.is_none() {
            if let Some(d) = std::env::current_exe().ok().as_deref().and_then(|e| e.parent()) {
                tool_dirs.push(d.to_path_buf());
                tool_dirs.push(d.join("resources"));
            }
        }
        // Sensori avanzati: solo se l'app è già amministratore (scelta esplicita dell'utente) e il componente è presente.
        let sidecar = if cfg!(windows) && is_admin {
            match crate::sensors::find_sidecar(&tool_dirs) {
                Some(exe) => match crate::sensors::launch_sidecar(&exe) {
                    Ok(child) => {
                        log.info("sistema", &format!("Sensori avanzati avviati: {}", exe.display()));
                        Some(child)
                    }
                    Err(e) => {
                        log.info("sistema", &format!("Sensori avanzati non avviati: {e}"));
                        None
                    }
                },
                None => {
                    log.info("sistema", "Componente dei sensori avanzati non incluso in questa installazione.");
                    None
                }
            }
        } else {
            None
        };
        let recorder = Recorder::new(monitor.clone(), db.clone(), log.clone(), local.id.clone(), tool_dirs);
        let snap = devices.latest_snapshot(&local.id)?.map(|x| x.1);
        if let Some(i) = &snap {
            monitor.set_hardware_hints(i.gpus.clone(), i.cpu.max_mhz);
        }
        log.info("sistema", &format!("Cobalto {APP_VERSION} avviato (amministratore: {})", if is_admin { "sì" } else { "no" }));
        let core = Arc::new(Core {
            paths,
            db,
            log,
            ps,
            hub,
            monitor,
            devices,
            backups,
            optimizer,
            recorder,
            local,
            is_admin,
            sidecar: Mutex::new(sidecar),
            state: Mutex::new(State { inv: snap, ..Default::default() }),
            jobs: Jobs::default(),
            gamemode_gate: Mutex::new(()),
            _secure: secure,
        });
        Ok(core)
    }

    fn st(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Chiusura ordinata (da chiamare all'uscita dell'app): ferma una registrazione in corso e i cicli di raccolta.
    /// Il programma dei sensori avanzati NON viene terminato a forza: si chiude da solo quando Cobalto esce e così
    /// ha il tempo di scaricare il proprio driver.
    pub fn shutdown(&self) {
        self.recorder.abort();
        self.hub.shutdown();
        self.monitor.shutdown();
    }

    /// Raccolta iniziale in background: inventario, poi eventi di stabilità e driver (sola lettura).
    pub fn spawn_initial_scan(self: &Arc<Self>) {
        let c = self.clone();
        std::thread::spawn(move || {
            c.gamemode_recover();
            c.log.warn_if_err("Raccolta iniziale: inventario", c.refresh_inventory());
            if c.ps.available() {
                c.log.warn_if_err("Raccolta iniziale: stabilità", c.scan_stability(30));
                c.log.warn_if_err("Raccolta iniziale: driver", c.scan_drivers());
                c.collect_slow_history();
            }
        });
    }

    pub fn refresh_inventory(&self) -> Result<Inventory> {
        self.st().scan_state.insert("inventory".into(), "running".into());
        let inv = inventory::collect(&self.ps, self.is_admin);
        self.monitor.set_hardware_hints(inv.gpus.clone(), inv.cpu.max_mhz);
        // I dati appena letti valgono anche se non si riescono a salvare: l'app li mostra e segnala l'errore.
        let saved = self.devices.save_snapshot(&self.local.id, &inv);
        self.record_inventory_history(&inv);
        let mut st = self.st();
        st.inv = Some(inv.clone());
        st.scan_state.insert(
            "inventory".into(),
            match &saved {
                Ok(()) => "done".into(),
                Err(e) => format!("errore: {e}"),
            },
        );
        drop(st);
        saved.context("I dati del PC sono stati letti ma non salvati")?;
        Ok(inv)
    }

    fn scan_stability(&self, days: u32) -> Result<StabilityReport> {
        self.st().scan_state.insert("stability".into(), "running".into());
        let r = self.ps.run_json(&scripts::STABILITY, Some(&json!({ "days": days })), Duration::from_secs(120));
        match r {
            Ok(v) => {
                let rep = StabilityReport::from_json(&v, now_ms());
                let mut st = self.st();
                st.stability = Some(rep.clone());
                st.scan_state.insert("stability".into(), "done".into());
                Ok(rep)
            }
            Err(e) => {
                self.st().scan_state.insert("stability".into(), format!("errore: {e}"));
                Err(e)
            }
        }
    }

    fn scan_drivers(&self) -> Result<DriverScan> {
        self.st().scan_state.insert("drivers".into(), "running".into());
        let (board, gpus) = {
            let st = self.st();
            let i = st.inv.clone().unwrap_or_default();
            (i.board.manufacturer.clone(), i.gpus.iter().map(|g| g.name.clone()).collect::<Vec<_>>())
        };
        match self.ps.run_json(&scripts::DRIVERS, None, Duration::from_secs(120)) {
            Ok(v) => {
                let scan = drivers::parse_driver_scan(&v, now_ms(), &board, &gpus);
                let mut st = self.st();
                st.drivers = Some(scan.clone());
                st.scan_state.insert("drivers".into(), "done".into());
                Ok(scan)
            }
            Err(e) => {
                self.st().scan_state.insert("drivers".into(), format!("errore: {e}"));
                Err(e)
            }
        }
    }

    fn require_local(&self, a: &Value) -> Result<()> {
        match a["device_id"].as_str() {
            Some(id) if id != self.local.id => bail!("Questa operazione è disponibile solo sul PC su cui gira Cobalto: gli altri dispositivi sono in sola lettura."),
            _ => Ok(()),
        }
    }

    fn is_remote(&self, a: &Value) -> bool {
        a["device_id"].as_str().map(|id| id != self.local.id).unwrap_or(false)
    }

    fn inventory(&self) -> Result<Inventory> {
        self.st().inv.clone().ok_or_else(|| anyhow!("L'inventario del PC non è ancora pronto: attendi qualche secondo o aggiornalo."))
    }

    fn health_cfg(&self) -> HealthConfig {
        self.db.setting_get("health_config").ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn compute_health(&self) -> Result<HealthReport> {
        let (inv, stab, drv, upd) = {
            let st = self.st();
            (st.inv.clone(), st.stability.clone(), st.drivers.clone(), st.updates.clone())
        };
        let inv = inv.ok_or_else(|| anyhow!("Inventario non ancora disponibile."))?;
        let stats = self.monitor.stats(300);
        let latest = self.monitor.latest();
        let disk_temps = self.hub.disk_temps();
        let inp = HealthInputs { inv: &inv, stats: &stats, latest: latest.as_ref(), stability: stab.as_ref(), drivers: drv.as_ref(), updates: upd.as_ref(), disk_temps: &disk_temps, now_ms: now_ms() };
        Ok(health::compute(&inp, &self.health_cfg()))
    }

    fn volume_roots(&self) -> Vec<PathBuf> {
        let st = self.st();
        st.inv.as_ref().map(|i| i.volumes.iter().filter(|v| !v.removable).map(|v| PathBuf::from(&v.mount)).collect()).unwrap_or_default()
    }

    fn lol_install_dir(&self) -> String {
        let roots = Roots::from_env(self.volume_roots());
        if let Some(g) = games::detect(&roots).into_iter().find(|g| g.launcher == "riot" && g.id.contains("league_of_legends")) {
            return g.install_dir;
        }
        let dflt = PathBuf::from(r"C:\Riot Games\League of Legends");
        if dflt.is_dir() {
            dflt.to_string_lossy().to_string()
        } else {
            String::new()
        }
    }

    fn lol_running(&self) -> bool {
        self.monitor.is_running("League of Legends.exe") || self.monitor.is_running("LeagueClient.exe")
    }

    fn analyze_lol(&self) -> LolReport {
        let r = lol::analyze(&self.lol_install_dir());
        self.st().lol = Some(r.clone());
        r
    }

    fn running_counts(&self) -> Vec<(String, u32)> {
        self.monitor.top_processes().into_iter().map(|p| (p.name, p.count)).collect()
    }

    fn diagnose(&self, sess: &crate::session::Value2) -> Result<Value> {
        if let Some((_, j)) = self.db.cache_get(&format!("diag:{}", sess.id))? {
            return Ok(serde_json::from_str(&j)?);
        }
        let d = self.build_diagnosis(&sess.summary, true)?;
        Ok(d)
    }

    fn build_diagnosis(&self, summary: &crate::session::SessionSummary, with_background: bool) -> Result<Value> {
        let inv = self.inventory().unwrap_or_default();
        let (stab, lol_r) = {
            let st = self.st();
            (st.stability.clone(), st.lol.clone())
        };
        let bg: Vec<BgProc> = if with_background {
            self.monitor
                .top_processes()
                .into_iter()
                .filter(|p| matches!(p.class.as_str(), "overlay" | "peripheral" | "sync" | "communication" | "launcher"))
                .map(|p| BgProc { label: processes::classify(&p.name, p.exe.as_deref()).label.to_string(), name: p.name, cpu_pct: p.cpu_pct, mem_mb: p.mem_mb })
                .collect()
        } else {
            vec![]
        };
        let hdd = lol_r.as_ref().filter(|l| l.found).and_then(|l| {
            let drive = l.install_dir.get(0..2)?.to_uppercase();
            let vol = inv.volumes.iter().find(|v| v.mount.to_uppercase().starts_with(&drive))?;
            let dn = vol.disk_number?;
            inv.disks.iter().find(|d| d.number == dn.to_string()).map(|d| d.media.eq_ignore_ascii_case("hdd"))
        });
        let saver = if inv.power.active_guid.is_empty() { None } else { Some(inv.power.active_guid.eq_ignore_ascii_case("a1841308-3541-4fab-bc81-f71556f20b4a")) };
        let d = diagnose::diagnose(&DiagInput { summary, inv: &inv, stability: stab.as_ref(), lol: lol_r.as_ref(), background: &bg, game_on_hdd: hdd, active_power_plan_is_saver: saver });
        Ok(serde_json::to_value(d)?)
    }

    fn clean_env(&self) -> deepclean::Env {
        deepclean::Env::from_system(self.is_admin, games::steam_libraries(&Roots::from_env(self.volume_roots())))
    }

    fn user_games(&self) -> Vec<UserGame> {
        self.db.setting_get("user_games").ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn save_user_games(&self, v: &[UserGame]) -> Result<()> {
        self.db.setting_set("user_games", &serde_json::to_string(v)?)
    }

    /// Giochi su cui si può lavorare: quelli rilevati dai launcher e quelli inseriti dall'utente.
    fn game_profiles(&self) -> Vec<GameProfile> {
        let mut v: Vec<GameProfile> = games::detect(&Roots::from_env(self.volume_roots())).iter().map(GameProfile::from_detected).collect();
        for u in self.user_games() {
            if !v.iter().any(|g| g.id == u.id) {
                v.push(GameProfile::from_user(&u));
            }
        }
        v
    }

    fn game_running(&self, g: &GameProfile) -> Option<String> {
        g.process_names.iter().find(|n| self.monitor.is_running(n)).cloned()
    }

    /// Crea un punto di ripristino di Windows prima di una modifica, se l'utente lo ha chiesto.
    /// Se non riesce, l'operazione NON parte (l'utente può ripetere senza la spunta).
    fn restore_point_if(&self, wanted: bool, reason: &str) -> Result<Option<restore::RestoreOutcome>> {
        if !wanted {
            return Ok(None);
        }
        let o = restore::create(&self.ps, self.is_admin, reason)?;
        self.log.info("azione", &format!("Punto di ripristino prima di «{reason}»: {}", o.message));
        Ok(Some(o))
    }

    fn clean_ids(mut ids: Vec<String>) -> Result<Vec<String>> {
        ids.sort();
        ids.dedup();
        if ids.is_empty() || ids.len() > 80 {
            bail!("Seleziona almeno una voce da pulire.");
        }
        Ok(ids)
    }

    /// Esegue le voci scelte (solo identificatori che il catalogo conosce) e registra tutto nella cronologia.
    fn run_clean(&self, env: &deepclean::Env, items: &[deepclean::Item], ids: &[String], title: &str) -> Result<Value> {
        let mut chosen: Vec<&deepclean::Item> = Vec::new();
        for id in ids {
            chosen.push(items.iter().find(|i| &i.id == id).ok_or_else(|| anyhow!("Voce di pulizia non riconosciuta: {id}"))?);
        }
        // I comandi lunghi (archivio componenti) vanno per ultimi.
        chosen.sort_by_key(|i| i.cmd.is_some());
        let results: Vec<deepclean::ItemResult> = chosen.iter().map(|i| deepclean::run_item(env, i, &self.ps)).collect();
        let freed: u64 = results.iter().map(|r| r.freed_bytes).sum();
        let failed = results.iter().filter(|r| !r.ok).count();
        let details: Vec<String> = results
            .iter()
            .map(|r| format!("{}: {}{}", r.label, if r.ok { "ok" } else { "non riuscita" }, if r.freed_bytes > 0 { format!(" ({} byte)", r.freed_bytes) } else { String::new() }))
            .collect();
        self.optimizer.record_external("clean_deep", title, if failed == results.len() { "fallita" } else { "applicata" }, &details.join("; "));
        self.st().clean_cache = None;
        Ok(json!({ "results": results, "freed_bytes": freed, "failed": failed }))
    }

    /// Smista un comando dell'interfaccia al metodo che lo esegue. Qui non c'è logica: ogni comando sta nel suo modulo.
    pub fn dispatch(&self, cmd: &str, a: &Value) -> Result<Value> {
        match cmd {
            "app_info" => self.cmd_app_info(),
            "devices_list" => self.cmd_devices_list(),
            "device_rename" => self.cmd_device_rename(a),
            "device_set_psu" => self.cmd_device_set_psu(a),
            "device_set_notes" => self.cmd_device_set_notes(a),
            "device_delete" => self.cmd_device_delete(a),
            "device_export" => self.cmd_device_export(a),
            "device_import" => self.cmd_device_import(a),
            "inventory_get" => self.cmd_inventory_get(a),
            "inventory_refresh" => self.cmd_inventory_refresh(a),
            "health_get" => self.cmd_health_get(a),
            "verdict_get" => self.cmd_verdict_get(a),
            "updates_overview" => self.cmd_updates_overview(a),
            "maintenance_get" => self.cmd_maintenance_get(a),
            "maintenance_mark" => self.cmd_maintenance_mark(a),
            "maintenance_clear" => self.cmd_maintenance_clear(a),
            "health_history" => self.cmd_health_history(a),
            "health_config_get" => self.cmd_health_config_get(),
            "health_config_set" => self.cmd_health_config_set(a),
            "health_config_reset" => self.cmd_health_config_reset(),
            "live_latest" => self.cmd_live_latest(),
            "live_history" => self.cmd_live_history(a),
            "live_extremes" => self.cmd_live_extremes(a),
            "live_export_csv" => self.cmd_live_export_csv(a),
            "live_stats" => self.cmd_live_stats(a),
            "top_processes" => self.cmd_top_processes(),
            "sensors_status" => self.cmd_sensors_status(),
            "settings_get" => self.cmd_settings_get(),
            "settings_set" => self.cmd_settings_set(a),
            "gamemode_preview" => self.cmd_gamemode_preview(a),
            "gamemode_start" => self.cmd_gamemode_start(a),
            "gamemode_stop" => self.cmd_gamemode_stop(a),
            "gamemode_status" => self.cmd_gamemode_status(a),
            "auto_check_get" => self.cmd_auto_check_get(),
            "auto_check_set" => self.cmd_auto_check_set(a),
            // Finestre e notifiche appartengono al guscio Tauri, che risponde prima di arrivare qui.
            "overlay_set" | "overlay_status" | "notify_test" => bail!("Disponibile solo nell'app Cobalto, non nel browser di sviluppo."),
            "optimizer_scan" => self.cmd_optimizer_scan(a),
            "optimizer_apply" => self.cmd_optimizer_apply(a),
            "optimizer_restore" => self.cmd_optimizer_restore(a),
            "tidy_scan" => self.cmd_tidy_scan(a),
            "tidy_extras" => self.cmd_tidy_extras(a),
            "tidy_trash" => self.cmd_tidy_trash(a),
            "care_guides" => self.cmd_care_guides(),
            "history_get" => self.cmd_history_get(a),
            "history_clear" => self.cmd_history_clear(a),
            "reliability_get" => self.cmd_reliability_get(a),
            "bootslow_get" => self.cmd_bootslow_get(a),
            "startup_signatures_get" => self.cmd_startup_sig_get(a),
            "startup_signatures_run" => self.cmd_startup_sig_run(a),
            "battery_get" => self.cmd_battery_get(a),
            "integrity_get" => self.cmd_integrity_get(a),
            "integrity_start" => self.cmd_integrity_start(a),
            "updates_install" => self.cmd_updates_install(a),
            "updates_install_get" => self.cmd_updates_install_get(a),
            "gametune_plan" => self.cmd_gametune_plan(a),
            "gametune_apply" => self.cmd_gametune_apply(a),
            "gametune_restore_all" => self.cmd_gametune_restore_all(a),
            "nvidia_overview" => self.cmd_nvidia_overview(a),
            "nvidia_games" => self.cmd_nvidia_games(a),
            "nvidia_app" => self.cmd_nvidia_app(a),
            "gpu_pref_apply" => self.cmd_gpu_pref_apply(a),
            "optimizer_history" => self.cmd_optimizer_history(a),
            "backups_list" => self.cmd_backups_list(),
            "close_process" => self.cmd_close_process(a),
            "startup_list" => self.cmd_startup_list(a),
            "services_list" => self.cmd_services_list(a),
            "apps_list" => self.cmd_apps_list(a),
            "storage_analyze" => self.cmd_storage_analyze(a),
            "drivers_scan" => self.cmd_drivers_scan(a),
            "drivers_get" => self.cmd_drivers_get(),
            "updates_check" => self.cmd_updates_check(a),
            "updates_get" => self.cmd_updates_get(),
            "stability_scan" => self.cmd_stability_scan(a),
            "stability_get" => self.cmd_stability_get(),
            "games_list" => self.cmd_games_list(a),
            "game_requirements" => self.cmd_game_requirements(a),
            "session_start" => self.cmd_session_start(a),
            "session_status" => self.cmd_session_status(),
            "session_stop" => self.cmd_session_stop(),
            "session_list" => self.cmd_session_list(a),
            "session_get" => self.cmd_session_get(a),
            "session_delete" => self.cmd_session_delete(a),
            "lol_analyze" => self.cmd_lol_analyze(a),
            "lol_clean_logs" => self.cmd_lol_clean_logs(a),
            "lol_open_client" => self.cmd_lol_open_client(a),
            "clean_scan" => self.cmd_clean_scan(a),
            "clean_run" => self.cmd_clean_run(a),
            "clean_games_list" => self.cmd_clean_games_list(a),
            "user_game_add" => self.cmd_user_game_add(a),
            "user_game_remove" => self.cmd_user_game_remove(a),
            "clean_game_scan" => self.cmd_clean_game_scan(a),
            "clean_game_run" => self.cmd_clean_game_run(a),
            "restore_status" => self.cmd_restore_status(a),
            "restore_create" => self.cmd_restore_create(a),
            "crashes_scan" => self.cmd_crashes_scan(a),
            "crashes_get" => self.cmd_crashes_get(),
            "tuning_scan" => self.cmd_tuning_scan(a),
            "open_windows_setting" => self.cmd_open_windows_setting(a),
            "diagnostic_report" => self.cmd_diagnostic_report(a),
            "report_build" => self.cmd_report(a, false),
            "report_export" => self.cmd_report(a, true),
            "oplog_list" => self.cmd_oplog_list(a),
            "scripts_list" => self.cmd_scripts_list(),
            "open_url" => self.cmd_open_url(a),
            "restart_elevated" => self.cmd_restart_elevated(),
            other => bail!("Comando sconosciuto: {other}"),
        }
    }
}

fn open_in_browser(url: &str) -> Result<()> {
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new(crate::paths::system_exe("rundll32.exe"));
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    ps::hide_window(&mut c);
    c.spawn().map_err(|e| anyhow!("Impossibile aprire il browser: {e}"))?;
    Ok(())
}

/// Apre una pagina delle Impostazioni di Windows (solo indirizzi `ms-settings:` scelti dal programma).
fn ms_settings(uri: &str) -> std::process::Command {
    let mut c = std::process::Command::new(crate::paths::system_exe("explorer.exe"));
    c.arg(uri);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_save_never_leaves_the_scan_running() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        core.db.with(|c| Ok(c.execute("DROP TABLE snapshots", [])?)).unwrap();
        // La lettura vera dell'inventario su Windows è lenta ma innocua (sola lettura).
        assert!(core.dispatch("inventory_refresh", &json!({})).is_err());
        let state = core.dispatch("app_info", &json!({})).unwrap()["scan_state"]["inventory"].as_str().unwrap().to_string();
        assert!(state.starts_with("errore"), "{state}");
        assert!(!core.dispatch("inventory_get", &json!({})).unwrap()["inventory"].is_null(), "i dati letti restano visibili");
    }

    #[test]
    fn url_allow_list_blocks_lookalikes_and_non_https() {
        assert!(allowed_url("https://www.nvidia.com/Download/index.aspx"));
        assert!(allowed_url("https://support.microsoft.com/it-it"));
        assert!(allowed_url("https://github.com/GameTechDev/PresentMon/releases"));
        assert!(allowed_url("https://github.com/namazso/PawnIO.Setup/releases"));
        assert!(!allowed_url("https://github.com/namazso/altro-repo"));
        assert!(!allowed_url("https://github.com/qualcun-altro/repo"));
        assert!(!allowed_url("http://www.nvidia.com"));
        assert!(!allowed_url("https://nvidia.com.evil.example/x"));
        assert!(!allowed_url("https://evilnvidia.com/x"));
        assert!(!allowed_url("https://user@nvidia.com/"));
        assert!(!allowed_url("https://nvidia.com:8080/"));
        assert!(!allowed_url("file:///C:/Windows/System32/cmd.exe"));
        assert!(!allowed_url("javascript:alert(1)"));
    }

    #[test]
    fn dashboard_sections_setting_accepts_only_known_sections() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let set = |v: &str| core.dispatch("settings_set", &json!({"key": "dashboard_sections", "value": v}));
        assert!(set("improve,disks").is_ok());
        assert!(set("none").is_ok());
        assert!(set("improve,<script>").is_err());
        assert!(set("improve,improve,improve,improve,improve,improve,improve,improve,improve,improve").is_err());
        let s = core.dispatch("settings_get", &json!({})).unwrap();
        assert_eq!(s["dashboard_sections"], json!("none"));
    }

    #[test]
    fn update_install_needs_confirmation_and_only_installs_what_the_search_showed() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let g1 = "0a1b2c3d-4e5f-6789-abcd-ef0123456789";
        let g2 = "11111111-2222-3333-4444-555555555555";
        // senza conferma non parte nulla
        assert!(core.dispatch("updates_install", &json!({"ids": [g1]})).unwrap_err().to_string().contains("conferma"));
        // identificatori non validi
        assert!(core.dispatch("updates_install", &json!({"ids": ["'; calc"], "confirmed": true})).unwrap_err().to_string().contains("non valido"));
        assert!(core.dispatch("updates_install", &json!({"ids": [], "confirmed": true})).is_err());
        let many: Vec<String> = (0..21).map(|i| format!("00000000-0000-0000-0000-{:012}", i)).collect();
        assert!(core.dispatch("updates_install", &json!({"ids": many, "confirmed": true})).is_err());
        // prima serve la ricerca
        assert!(core.dispatch("updates_install", &json!({"ids": [g1], "confirmed": true})).unwrap_err().to_string().contains("Prima cerca"));
        // un aggiornamento che la ricerca non ha mostrato è rifiutato
        let item = |id: &str| crate::drivers::UpdateItem { id: id.into(), title: "Aggiornamento di prova".into(), ..Default::default() };
        core.st().updates = Some(crate::drivers::UpdateScan { scanned_ms: 1, items: vec![item(g1)], error: None, verified_by: "Windows Update (Microsoft)".into() });
        assert!(core.dispatch("updates_install", &json!({"ids": [g2], "confirmed": true})).unwrap_err().to_string().contains("non risulta"));
        // firmware e BIOS non si installano mai, anche se la ricerca li ha mostrati
        let fw = "22222222-3333-4444-5555-666666666666";
        core.st().updates = Some(crate::drivers::UpdateScan {
            scanned_ms: 1,
            items: vec![item(g1), crate::drivers::UpdateItem { id: fw.into(), title: "System Firmware - 3.1".into(), kind: "driver".into(), ..Default::default() }],
            error: None,
            verified_by: "Windows Update (Microsoft)".into(),
        });
        assert!(core.dispatch("updates_install", &json!({"ids": [fw], "confirmed": true})).unwrap_err().to_string().contains("firmware o BIOS"));
        // un aggiornamento mostrato è accettato fino al controllo su Windows: qui (Linux) si ferma lì e dice perché.
        // Dove PowerShell c'è (Windows, anche in CI) il test NON avvia l'installazione vera: la prova arriva fin qui e basta.
        if !core.ps.available() {
            let e = core.dispatch("updates_install", &json!({"ids": [g1.to_uppercase()], "confirmed": true})).unwrap_err().to_string();
            assert!(e.contains("solo su Windows"), "{e}");
        }
        let g = core.dispatch("updates_install_get", &json!({})).unwrap();
        assert!(g["running_since_ms"].is_null() && g["last"].is_null());
    }

    #[test]
    fn crash_guide_progress_is_stored_locally_and_only_for_known_steps() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let set = |v: &str| core.dispatch("settings_set", &json!({"key": "crashfix_done", "value": v}));
        assert!(set("updates:1797800000000,memory:1797800100000").is_ok());
        assert!(set("").is_ok(), "si può azzerare");
        assert!(set("evil:1797800000000").is_err(), "id sconosciuto");
        assert!(set("updates:1797800000000,updates:1797800000001").is_err(), "un solo segno per passo");
        assert!(set("updates:abc").is_err());
        assert!(set("updates").is_err());
        assert!(set(&"updates:1797800000000,".repeat(40)).is_err());
    }

    #[test]
    fn stability_boot_and_signature_commands_are_honest_and_ask_before_any_network_lookup() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        // La firma può far contattare a Windows i server dei certificati: senza conferma non si parte, ovunque.
        let e = core.dispatch("startup_signatures_run", &json!({})).unwrap_err().to_string();
        assert!(e.contains("conferma esplicita"), "{e}");
        // Mai controllate: l'elenco è vuoto e lo dice (nessuna firma inventata).
        let g = core.dispatch("startup_signatures_get", &json!({})).unwrap();
        assert!(g["items"].as_array().unwrap().is_empty());
        assert!(g["checked_ms"].is_null());
        // Su un altro dispositivo non si esegue nulla.
        assert!(core.dispatch("startup_signatures_run", &json!({"confirmed": true, "device_id": "altro"})).is_err());
        assert!(core.dispatch("reliability_get", &json!({"device_id": "altro"})).is_err());
        // Senza Windows non esiste una cronologia: «non disponibile», mai un periodo tranquillo inventato.
        // (Su Windows, anche in CI, gli stessi comandi leggerebbero davvero il registro eventi del computer di prova.)
        if !core.ps.available() {
            let r = core.dispatch("reliability_get", &json!({})).unwrap();
            assert_eq!(r["available"], json!(false));
            assert!(r["days"].as_array().unwrap().is_empty());
            let b = core.dispatch("bootslow_get", &json!({})).unwrap();
            assert_eq!(b["available"], json!(false));
            assert!(b["culprits"].as_array().unwrap().is_empty());
            let e = core.dispatch("startup_signatures_run", &json!({"confirmed": true})).unwrap_err().to_string();
            assert!(e.contains("richiede Windows"), "{e}");
        }
    }

    #[test]
    fn history_and_integrity_commands_are_honest_without_windows() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        // Storico vuoto: nessuna misura inventata, e lo dice.
        let h = core.dispatch("history_get", &json!({})).unwrap();
        assert!(h["metrics"].as_array().unwrap().is_empty());
        assert!(!h["missing"].as_array().unwrap().is_empty());
        // Cancellare lo storico richiede conferma.
        core.db.setting_get("x").ok();
        history::add(&core.db, "temp.cpu.idle", now_ms() - 1000, 40.0).unwrap();
        assert!(core.dispatch("history_clear", &json!({})).is_err());
        assert_eq!(history::series(&core.db, "temp.cpu.idle", 0).unwrap().len(), 1);
        core.dispatch("history_clear", &json!({"confirmed": true})).unwrap();
        assert!(history::series(&core.db, "temp.cpu.idle", 0).unwrap().is_empty());
        // Elenco controlli: 6 voci, nessuna in corso.
        let g = core.dispatch("integrity_get", &json!({})).unwrap();
        assert_eq!(g["ops"].as_array().unwrap().len(), 6);
        assert!(g["ops"].as_array().unwrap().iter().all(|o| o["running_since_ms"].is_null()));
        // Una riparazione non parte: senza conferma, e senza un controllo che l'abbia proposta.
        assert!(core.dispatch("integrity_start", &json!({"op": "sfc_repair"})).is_err());
        let e = core.dispatch("integrity_start", &json!({"op": "sfc_repair", "confirmed": true})).unwrap_err().to_string();
        assert!(e.contains("Prima fai il controllo"), "{e}");
        assert!(core.dispatch("integrity_start", &json!({"op": "format_c", "confirmed": true})).is_err());
        // Il resto vale solo dove PowerShell non c'è: su Windows (come in CI, dove si è amministratori) questi comandi
        // lancerebbero davvero DISM, SFC o chkdsk sul computer che esegue i test, e un test non deve farlo.
        if !core.ps.available() {
            // Un controllo in sola lettura, senza Windows, dice perché non parte.
            let e = core.dispatch("integrity_start", &json!({"op": "sfc"})).unwrap_err().to_string();
            assert!(e.contains("solo su Windows"), "{e}");
            // Dopo un controllo che ha proposto la riparazione, la riparazione diventa possibile (ma serve ancora Windows).
            core.db.cache_set("integrity:sfc", &json!({"op":"sfc","state":"unknown","repair":"sfc_repair"}).to_string()).unwrap();
            let e = core.dispatch("integrity_start", &json!({"op": "sfc_repair", "confirmed": true})).unwrap_err().to_string();
            assert!(e.contains("solo su Windows"), "{e}");
            // La batteria: senza Windows non si inventa nulla.
            let b = core.dispatch("battery_get", &json!({})).unwrap();
            assert_eq!(b["available"], json!(false));
        }
    }

    #[test]
    fn tidy_trash_needs_confirmation_a_search_and_valid_ids() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        assert!(core.dispatch("tidy_trash", &json!({"ids": ["f1"]})).is_err(), "senza conferma");
        let e = core.dispatch("tidy_trash", &json!({"ids": ["f1"], "confirmed": true})).unwrap_err().to_string();
        assert!(e.contains("Prima fai la ricerca"), "{e}");
        core.st().tidy = Some(crate::tidy::Registry::default());
        let e = core.dispatch("tidy_trash", &json!({"ids": ["f1"], "confirmed": true})).unwrap_err().to_string();
        assert!(e.contains("non presente"), "{e}");
        assert!(core.dispatch("tidy_trash", &json!({"ids": [], "confirmed": true})).is_err());
        // Senza Windows i programmi pesanti non si inventano (su Windows la risposta dipende dal PC e non si controlla qui).
        if !core.ps.available() {
            let x = core.dispatch("tidy_extras", &json!({})).unwrap();
            assert_eq!(x["apps_available"], json!(false));
            assert!(x["hidden"].as_array().unwrap().is_empty());
        }
        // Le guide di cura sono dati veri e il desktop non vede quella della batteria.
        let g = core.dispatch("care_guides", &json!({})).unwrap();
        assert!(g.as_array().unwrap().len() >= 7);
    }

    #[test]
    fn maintenance_log_is_local_validated_and_reversible() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let state = |v: &Value, id: &str| v.as_array().unwrap().iter().find(|i| i["id"] == id).unwrap().clone();
        let v = core.dispatch("maintenance_get", &json!({})).unwrap();
        assert_eq!(state(&v, "dust")["state"], json!("never"));
        // oggi
        let v = core.dispatch("maintenance_mark", &json!({"id": "dust"})).unwrap();
        assert_eq!(state(&v, "dust")["state"], json!("ok"));
        // una data lontana nel passato fa scadere il promemoria
        let old = now_ms() - 400 * 86_400_000;
        let v = core.dispatch("maintenance_mark", &json!({"id": "backup", "date_ms": old})).unwrap();
        assert_eq!(state(&v, "backup")["state"], json!("due"));
        // voci o date non valide vengono rifiutate e non cambiano nulla
        assert!(core.dispatch("maintenance_mark", &json!({"id": "../x"})).is_err());
        assert!(core.dispatch("maintenance_mark", &json!({"id": "dust", "date_ms": now_ms() + 10 * 86_400_000})).is_err());
        assert!(core.dispatch("maintenance_mark", &json!({"id": "dust", "date_ms": 5})).is_err());
        let v = core.dispatch("maintenance_get", &json!({})).unwrap();
        assert_eq!(state(&v, "dust")["state"], json!("ok"));
        // si può togliere
        let v = core.dispatch("maintenance_clear", &json!({"id": "dust"})).unwrap();
        assert_eq!(state(&v, "dust")["state"], json!("never"));
        assert!(core.dispatch("maintenance_clear", &json!({"id": "nope"})).is_err());
    }

    #[test]
    fn deep_clean_commands_validate_before_touching_anything() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        // senza conferma esplicita non parte nulla
        assert!(core.dispatch("clean_run", &json!({"ids": ["win_user_temp"]})).is_err());
        assert!(core.dispatch("clean_game_run", &json!({"game_id": "x", "ids": ["a"]})).is_err());
        // identificatori che il catalogo non conosce (anche percorsi) vengono rifiutati
        let e = core.dispatch("clean_run", &json!({"ids": ["C:\\Windows"], "confirmed": true})).unwrap_err();
        assert!(format!("{e:#}").contains("non riconosciuta"), "{e:#}");
        assert!(core.dispatch("clean_run", &json!({"ids": [], "confirmed": true})).is_err());
        // un solo comando di sistema non lancia nulla fuori da Windows
        assert!(core.dispatch("open_windows_setting", &json!({"id": "display"})).is_err() || cfg!(windows));
        assert!(core.dispatch("open_windows_setting", &json!({"id": "cmd.exe"})).is_err());
    }

    #[test]
    fn user_games_are_validated_stored_and_removable() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let game = d.path().join("Giochi").join("MioGioco");
        std::fs::create_dir_all(&game).unwrap();
        let add = |n: &str, f: &str| core.dispatch("user_game_add", &json!({"name": n, "folder": f}));
        assert!(add("", game.to_str().unwrap()).is_err(), "nome vuoto");
        assert!(add("Gioco", "Giochi/MioGioco").is_err(), "percorso relativo");
        assert!(add("Gioco", d.path().join("non-esiste").to_str().unwrap()).is_err(), "cartella inesistente");
        assert!(add("Gioco", if cfg!(windows) { "C:\\Windows" } else { "/" }).is_err(), "radice o cartella di sistema");
        let r = add("Mio Gioco", game.to_str().unwrap()).unwrap();
        assert_eq!(r["id"], json!("custom:mio-gioco"));
        assert!(add("Mio Gioco", game.to_str().unwrap()).is_err(), "duplicato");
        let list = core.dispatch("clean_games_list", &json!({})).unwrap();
        assert!(list.as_array().unwrap().iter().any(|g| g["id"] == json!("custom:mio-gioco") && g["custom"] == json!(true)));
        assert!(core.dispatch("user_game_remove", &json!({"id": "custom:mio-gioco"})).is_ok());
        assert!(core.dispatch("user_game_remove", &json!({"id": "custom:mio-gioco"})).is_err());
    }

    #[test]
    fn game_settings_flow_plan_apply_history_and_restore_through_the_commands() {
        use crate::model::{GpuInfo, Inventory};
        let d = tempfile::tempdir().unwrap();
        let local = d.path().join("Local");
        crate::paths::TEST_LOCAL_APP_DATA.with(|c| *c.borrow_mut() = Some(local.clone()));
        let cfgdir = local.join("ExampleGame").join("Saved").join("Config").join("WindowsClient");
        std::fs::create_dir_all(&cfgdir).unwrap();
        let ini = cfgdir.join("GameUserSettings.ini");
        let original = "[/Script/Engine.GameUserSettings]\r\nbUseVSync=True\r\nResolutionSizeX=1280\r\nResolutionSizeY=720\r\nFrameRateLimit=60.000000\r\n\r\n[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\nsg.TextureQuality=3\r\n";
        std::fs::write(&ini, original).unwrap();
        let game = d.path().join("Giochi").join("Example");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("ExampleGame-Win64-Shipping.exe"), b"x").unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let mut inv = Inventory::default();
        inv.gpus = vec![GpuInfo {
            name: "Scheda".into(),
            vendor: "NVIDIA".into(),
            is_integrated: Some(false),
            vram_bytes: Some(8 << 30),
            h_res: Some(2560),
            v_res: Some(1440),
            refresh_hz: Some(144),
            ..Default::default()
        }];
        inv.cpu.threads = Some(12);
        core.st().inv = Some(inv);
        let add = core.dispatch("user_game_add", &json!({"name": "Example Game", "folder": game.to_str().unwrap()})).unwrap();
        let gid = add["id"].as_str().unwrap().to_string();

        let plan = core.dispatch("gametune_plan", &json!({"game_id": gid, "goal": "balanced"})).unwrap();
        let files = plan["plan"]["files"].as_array().unwrap();
        assert_eq!(files.len(), 1, "{plan}");
        let changes = files[0]["changes"].as_array().unwrap();
        assert!(changes.iter().any(|c| c["key"] == "ResolutionSizeX" && c["recommended"] == "2560" && c["current"] == "1280"));
        let ids: Vec<String> = changes.iter().map(|c| c["id"].as_str().unwrap().to_string()).collect();
        assert_eq!(plan["gpu_pref"]["eligible"], json!(false));
        // NVIDIA: nessuna scrittura nel driver; solo le due voci da cambiare a mano nell'app NVIDIA
        assert_eq!(plan["nvidia"]["is_nvidia"], json!(true));
        let nvs: Vec<&str> = plan["nvidia"]["settings"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap()).collect();
        assert_eq!(nvs, vec!["power_mode", "low_latency"]);
        assert!(plan["nvidia"].get("eligible").is_none() && core.dispatch("nvidia_apply", &json!({"game_id": gid, "confirmed": true})).is_err(), "il comando di scrittura non esiste più");
        if !cfg!(windows) {
            assert!(core.dispatch("nvidia_app", &json!({"op": "find"})).is_err());
        }
        // Un vecchio backup del profilo creato con lo strumento di terze parti non si ripristina e non viene segnato come ripristinato.
        let old =
            core.backups.create(&core.local.id, "nvidia_profile", "Profilo NVIDIA per Example Game", &json!({"kind": "nvidia_profile", "game_id": gid, "profile": "Cobalto - Example Game"})).unwrap();
        let e = core.dispatch("optimizer_restore", &json!({"backup_id": old, "confirmed": true})).unwrap_err().to_string();
        assert!(e.contains("non usa più") && e.contains("non ho cambiato nulla"), "{e}");
        assert!(core.backups.list(&core.local.id, 50).unwrap().iter().find(|b| b.id == old).unwrap().restored_ms.is_none());
        core.backups.discard(&old);
        assert!(plan["plan"]["manual"].as_array().unwrap().len() >= 5);
        assert!(plan["history"].as_array().unwrap().is_empty());
        assert!(core.dispatch("gametune_plan", &json!({"game_id": gid, "goal": "turbo"})).is_err());

        // Prima della conferma e con identificatori inventati non cambia nulla.
        assert!(core.dispatch("gametune_apply", &json!({"game_id": gid, "goal": "balanced", "ids": ids})).is_err());
        assert!(core.dispatch("gametune_apply", &json!({"game_id": gid, "goal": "balanced", "ids": ["zzzz:ResolutionSizeX"], "confirmed": true})).is_err());
        assert!(core.dispatch("gametune_apply", &json!({"game_id": gid, "goal": "balanced", "ids": [], "confirmed": true})).is_err());
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), original);

        let r = core.dispatch("gametune_apply", &json!({"game_id": gid, "goal": "balanced", "ids": ids, "confirmed": true})).unwrap();
        let backup_id = r["backup_id"].as_str().unwrap().to_string();
        let now = std::fs::read_to_string(&ini).unwrap();
        assert!(now.contains("ResolutionSizeX=2560") && now.contains("FrameRateLimit=144.000000") && now.contains("bUseVSync=False"));
        assert!(now.contains("\r\n[ScalabilityGroups]\r\n"), "struttura e terminatori di riga intatti");

        let hist = core.dispatch("optimizer_history", &json!({})).unwrap();
        assert!(hist.as_array().unwrap().iter().any(|h| h["action_id"] == "game_tune" && h["status"] == "applicata" && h["backup_id"] == json!(backup_id)));
        let plan2 = core.dispatch("gametune_plan", &json!({"game_id": gid, "goal": "balanced"})).unwrap();
        assert_eq!(plan2["history"].as_array().unwrap().len(), 1);
        assert!(plan2["plan"]["files"][0]["changes"].as_array().unwrap().is_empty(), "ora è tutto già al valore consigliato");

        // Ripristino dallo stesso pulsante della cronologia.
        let rr = core.dispatch("optimizer_restore", &json!({"backup_id": backup_id})).unwrap();
        assert_eq!(rr["ok"], json!(true));
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), original);
        assert!(core.dispatch("optimizer_restore", &json!({"backup_id": backup_id})).is_err(), "un backup si ripristina una sola volta");
        assert!(core.dispatch("gametune_plan", &json!({"game_id": gid})).unwrap()["history"].as_array().unwrap().is_empty());
        crate::paths::TEST_LOCAL_APP_DATA.with(|c| *c.borrow_mut() = None);
    }

    #[test]
    fn restore_all_brings_the_game_back_to_before_cobalto_and_keeps_a_rescue_copy_of_later_edits() {
        use crate::model::{GpuInfo, Inventory};
        let d = tempfile::tempdir().unwrap();
        let local = d.path().join("Local");
        crate::paths::TEST_LOCAL_APP_DATA.with(|c| *c.borrow_mut() = Some(local.clone()));
        let cfgdir = local.join("ExampleGame").join("Saved").join("Config").join("WindowsClient");
        std::fs::create_dir_all(&cfgdir).unwrap();
        let ini = cfgdir.join("GameUserSettings.ini");
        let original = "[/Script/Engine.GameUserSettings]\r\nbUseVSync=True\r\nResolutionSizeX=1280\r\nResolutionSizeY=720\r\nFrameRateLimit=60.000000\r\n\r\n[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\nsg.TextureQuality=3\r\n";
        std::fs::write(&ini, original).unwrap();
        let game = d.path().join("Giochi").join("Example");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("ExampleGame-Win64-Shipping.exe"), b"x").unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let mut inv = Inventory::default();
        inv.gpus = vec![GpuInfo {
            name: "Scheda".into(),
            vendor: "NVIDIA".into(),
            is_integrated: Some(false),
            vram_bytes: Some(8 << 30),
            h_res: Some(2560),
            v_res: Some(1440),
            refresh_hz: Some(144),
            ..Default::default()
        }];
        inv.cpu.threads = Some(12);
        core.st().inv = Some(inv);
        let gid = core.dispatch("user_game_add", &json!({"name": "Example Game", "folder": game.to_str().unwrap()})).unwrap()["id"].as_str().unwrap().to_string();

        // Niente da ripristinare e niente senza conferma.
        assert!(core.dispatch("gametune_restore_all", &json!({"game_id": gid, "confirmed": true})).is_err());
        assert_eq!(core.dispatch("gametune_plan", &json!({"game_id": gid})).unwrap()["can_restore_all"], json!(false));

        // Due applicazioni con obiettivi diversi = due backup.
        let apply = |goal: &str| {
            let plan = core.dispatch("gametune_plan", &json!({"game_id": gid, "goal": goal})).unwrap();
            let ids: Vec<String> = plan["plan"]["files"][0]["changes"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect();
            core.dispatch("gametune_apply", &json!({"game_id": gid, "goal": goal, "ids": ids, "confirmed": true})).unwrap();
        };
        apply("balanced");
        apply("quality");
        let plan = core.dispatch("gametune_plan", &json!({"game_id": gid})).unwrap();
        assert_eq!(plan["history"].as_array().unwrap().len(), 2);
        assert_eq!(plan["can_restore_all"], json!(true));
        // Dopo Cobalto il gioco (o l'utente) cambia una voce.
        let before_game = std::fs::read_to_string(&ini).unwrap();
        let after_game = format!("{before_game}; preset personale dell'utente\r\nsg.EffectsQuality=0\r\n");
        std::fs::write(&ini, &after_game).unwrap();

        assert!(core.dispatch("gametune_restore_all", &json!({"game_id": gid})).is_err(), "serve la conferma");
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), after_game);
        let r = core.dispatch("gametune_restore_all", &json!({"game_id": gid, "confirmed": true})).unwrap();
        assert_eq!(r["ok"], json!(true), "{r}");
        assert_eq!(r["restored"], json!(2));
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), original, "il file è tornato byte per byte com'era prima di Cobalto");
        let rescue = r["rescue_backup_id"].as_str().expect("la versione cambiata dopo Cobalto va salvata").to_string();

        // Resta solo la copia di sicurezza: non è «com'era prima», quindi il tasto non c'è più, ma si può rimettere a mano.
        let plan = core.dispatch("gametune_plan", &json!({"game_id": gid})).unwrap();
        assert_eq!(plan["history"].as_array().unwrap().len(), 1);
        assert_eq!(plan["history"][0]["rescue"], json!(true));
        assert_eq!(plan["can_restore_all"], json!(false));
        assert!(core.dispatch("gametune_restore_all", &json!({"game_id": gid, "confirmed": true})).is_err());
        core.dispatch("optimizer_restore", &json!({"backup_id": rescue})).unwrap();
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), after_game, "le modifiche fatte dopo Cobalto si possono rimettere");
        crate::paths::TEST_LOCAL_APP_DATA.with(|c| *c.borrow_mut() = None);
    }

    #[test]
    fn diagnostic_report_contains_no_user_or_machine_name() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let r = core.dispatch("diagnostic_report", &json!({})).unwrap();
        let t = r["text"].as_str().unwrap();
        assert!(t.starts_with("Cobalto "));
        for k in ["USER", "USERNAME", "HOSTNAME", "COMPUTERNAME"] {
            if let Ok(v) = std::env::var(k) {
                if v.chars().count() >= 3 {
                    assert!(!t.to_lowercase().contains(&v.to_lowercase()), "{k} non va nel rapporto");
                }
            }
        }
    }

    #[test]
    fn core_opens_in_a_temp_dir_and_answers_basic_commands_honestly() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let info = core.dispatch("app_info", &json!({})).unwrap();
        assert_eq!(info["is_windows"], json!(cfg!(windows)));
        let devs = core.dispatch("devices_list", &json!({})).unwrap();
        assert_eq!(devs.as_array().unwrap().len(), 1);
        assert!(core.dispatch("inexistent", &json!({})).is_err());
        // una modifica senza conferma è rifiutata anche a livello di comando
        assert!(core.dispatch("optimizer_apply", &json!({ "action_id": "gamedvr_off" })).is_err());
        // su Linux le funzioni Windows dichiarano di non essere disponibili invece di inventare dati
        if !cfg!(windows) {
            assert!(core.dispatch("updates_check", &json!({})).is_err());
            assert!(core.dispatch("startup_list", &json!({})).is_err());
        }
        // un dispositivo diverso dal locale non può eseguire azioni
        assert!(core.dispatch("optimizer_scan", &json!({ "device_id": "altro" })).is_err());
        // impostazioni: solo chiavi note
        assert!(core.dispatch("settings_set", &json!({ "key": "theme", "value": "light" })).is_ok());
        assert!(core.dispatch("settings_set", &json!({ "key": "evil", "value": "1" })).is_err());
        // Intensità delle animazioni: solo i due valori previsti.
        assert!(core.dispatch("settings_set", &json!({ "key": "anim", "value": "calm" })).is_ok());
        assert!(core.dispatch("settings_set", &json!({ "key": "anim", "value": "turbo" })).is_err());
        assert_eq!(core.dispatch("settings_get", &json!({})).unwrap()["anim"], "calm");
        // Il tutorial iniziale si segna come visto con "1"; qualunque altro valore è rifiutato.
        assert!(core.dispatch("settings_set", &json!({ "key": "tutorial_done", "value": "1" })).is_ok());
        assert!(core.dispatch("settings_set", &json!({ "key": "tutorial_done", "value": "si" })).is_err());
        assert_eq!(core.dispatch("settings_get", &json!({})).unwrap()["tutorial_done"], "1");
        assert!(core.dispatch("health_config_set", &json!({ "config": { "penalty_warning": 50.0, "penalty_critical": 10.0 } })).is_err());
        // consenso di rete obbligatorio per i requisiti Steam
        assert!(core.dispatch("game_requirements", &json!({ "app_id": "1", "consent": true })).is_err());
        let log = core.dispatch("oplog_list", &json!({ "limit": 10 })).unwrap();
        assert!(!log.as_array().unwrap().is_empty());
        let sc = core.dispatch("scripts_list", &json!({})).unwrap();
        assert!(sc.as_array().unwrap().iter().any(|x| x["modifies_system"] == json!(true)));
    }

    #[test]
    fn nvidia_technologies_are_read_from_the_card_the_game_files_and_the_official_list() {
        use crate::model::{GpuInfo, Inventory};
        let d = tempfile::tempdir().unwrap();
        let game = d.path().join("Giochi").join("Valorant");
        let bin = game.join("Engine").join("Binaries").join("Win64");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("VALORANT-Win64-Shipping.exe"), b"x").unwrap();
        std::fs::write(bin.join("nvngx_dlss.dll"), b"x").unwrap();
        let other = d.path().join("Giochi").join("Altro");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("Altro.exe"), b"x").unwrap();
        let core = Core::open(Some(d.path().to_path_buf())).unwrap();
        let mut inv = Inventory::default();
        inv.gpus = vec![GpuInfo {
            name: "NVIDIA GeForce RTX 4070".into(),
            vendor: "NVIDIA".into(),
            driver_version: "32.0.15.6094".into(),
            is_integrated: Some(false),
            vram_bytes: Some(12 << 30),
            h_res: Some(2560),
            v_res: Some(1440),
            refresh_hz: Some(165),
            ..Default::default()
        }];
        core.st().inv = Some(inv);
        let gid = core.dispatch("user_game_add", &json!({"name": "Valorant", "folder": game.to_str().unwrap()})).unwrap()["id"].as_str().unwrap().to_string();
        core.dispatch("user_game_add", &json!({"name": "Altro Gioco", "folder": other.to_str().unwrap()})).unwrap();

        let plan = core.dispatch("gametune_plan", &json!({"game_id": gid, "goal": "fluidity"})).unwrap();
        let nv = &plan["nv_tech"];
        assert_eq!(nv["caps"]["generation"], json!("Ada Lovelace"));
        assert_eq!(nv["scan"]["done"], json!(true));
        let card = |id: &str| nv["cards"].as_array().unwrap().iter().find(|c| c["id"] == json!(id)).unwrap().clone();
        assert_eq!(card("dlss_sr")["status"], json!("present"), "{nv}");
        assert_eq!(card("dlss_sr")["advice"]["value"], json!("Balanced"), "1440p con obiettivo fluidità");
        assert_eq!(card("reflex")["status"], json!("listed"));
        assert_eq!(card("frame_generation")["status"], json!("not_found"));
        assert_eq!(card("multi_frame_generation")["status"], json!("gpu_no"));
        assert!(card("frame_generation")["advice"].is_null());

        let ov = core.dispatch("nvidia_overview", &json!({})).unwrap();
        assert_eq!(ov["gpu"]["driver_public"], json!("560.94"));
        assert_eq!(ov["caps"]["frame_generation"], json!("yes"));
        assert!(ov["cards"].as_array().unwrap().iter().all(|c| c["status"] != json!("present") && c["advice"].is_null()), "senza un gioco solo informazioni");

        let g = core.dispatch("nvidia_games", &json!({})).unwrap();
        let games = g["games"].as_array().unwrap();
        let val = games.iter().find(|x| x["id"] == json!(gid)).unwrap();
        assert_eq!(val["found"], json!(["dlss_sr"]));
        assert_eq!(val["listed"], json!(["reflex"]));
        let alt = games.iter().find(|x| x["name"] == json!("Altro Gioco")).unwrap();
        assert_eq!(alt["found"], json!([]));
        assert_eq!(alt["scanned"], json!(true));
        assert!(core.dispatch("nvidia_overview", &json!({"device_id": "altro"})).is_err(), "solo sul PC locale");
    }
}
