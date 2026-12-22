//! Oggetto applicativo `Core`: possiede tutti i servizi e smista i comandi dell'interfaccia.
//! L'interfaccia (Tauri o il ponte di sviluppo) chiama solo `Core::dispatch(comando, argomenti)`.

use crate::backup::BackupStore;
use crate::crashes::CrashReport;
mod gamecmds;
mod healthcmds;
mod tidycmds;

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
use crate::sensors::SensorHub;
use crate::session::Recorder;
use crate::stability::StabilityReport;
use crate::storage;
use crate::thermal;
use crate::tuning;
use crate::verdict;
use crate::{maintenance, updates_overview};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
    /// Controlli di integrità in corso: id → inizio (ms). Condiviso con il thread che li esegue.
    integrity_running: Arc<Mutex<BTreeMap<String, i64>>>,
}

fn s<'a>(a: &'a Value, k: &str) -> Result<&'a str> {
    a[k].as_str().ok_or_else(|| anyhow!("Parametro mancante: {k}"))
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

fn flag(a: &Value, k: &str) -> bool {
    a[k].as_bool().unwrap_or(false)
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
        let paths = Paths::resolve(None)?;
        let report = crate::components::extract(&paths.tools_dir, embedded);
        let core = Self::open_paths(paths)?;
        if !report.written.is_empty() {
            core.log.info("sistema", &format!("Componenti preparati nella cartella dati: {}.", report.written.join(", ")));
        }
        for f in &report.failed {
            core.log.info("sistema", &format!("Componente non preparato: {f}"));
        }
        Ok(core)
    }

    pub fn open_paths(paths: Paths) -> Result<Arc<Core>> {
        let db = Arc::new(Db::open(&paths.db_file)?);
        let log = Arc::new(OpLog::new(db.clone(), paths.log_file.clone()));
        let ps = Ps::new(paths.scripts_dir.clone(), log.clone());
        let hostname = sysinfo::System::host_name().unwrap_or_else(|| "Questo PC".into());
        let devices = Devices::new(db.clone());
        let local = devices.ensure_local(&hostname)?;
        let is_admin = ps::is_elevated();
        let hub = SensorHub::new();
        hub.start(ps.clone());
        let monitor = Monitor::new(hub.clone());
        monitor.start();
        {
            // Storico delle temperature: ogni dieci minuti il monitor ci dice se il PC era a riposo o sotto sforzo.
            let rec = history::ThermalRecorder::default();
            let dbc = db.clone();
            monitor.subscribe(move |sample| {
                let items = rec.feed(sample);
                if !items.is_empty() {
                    history::store_temps(&dbc, sample.ts_ms, &items);
                }
            });
        }
        let backups = Arc::new(BackupStore::new(db.clone(), paths.backups_dir.clone()));
        let runner: Arc<dyn Runner> = Arc::new(ps.clone());
        let optimizer = Optimizer::new(runner, db.clone(), backups.clone(), log.clone(), local.id.clone(), is_admin);
        let mut tool_dirs: Vec<PathBuf> = vec![paths.tools_dir.clone()];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(d) = exe.parent() {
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
            integrity_running: Arc::new(Mutex::new(BTreeMap::new())),
        });
        Ok(core)
    }

    fn st(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Raccolta iniziale in background: inventario, poi eventi di stabilità e driver (sola lettura).
    /// Chiusura ordinata (da chiamare all'uscita dell'app): ferma una registrazione in corso e i cicli di raccolta.
    /// Il programma dei sensori avanzati NON viene terminato a forza: si chiude da solo quando Cobalto esce e così
    /// ha il tempo di scaricare il proprio driver.
    pub fn shutdown(&self) {
        self.recorder.abort();
        self.hub.shutdown();
        self.monitor.shutdown();
    }

    pub fn spawn_initial_scan(self: &Arc<Self>) {
        let c = self.clone();
        std::thread::spawn(move || {
            let _ = c.refresh_inventory();
            if c.ps.available() {
                let _ = c.scan_stability(30);
                let _ = c.scan_drivers();
                c.collect_slow_history();
            }
        });
    }

    pub fn refresh_inventory(&self) -> Result<Inventory> {
        self.st().scan_state.insert("inventory".into(), "running".into());
        let inv = inventory::collect(&self.ps, self.is_admin);
        self.devices.save_snapshot(&self.local.id, &inv)?;
        self.monitor.set_hardware_hints(inv.gpus.clone(), inv.cpu.max_mhz);
        self.record_inventory_history(&inv);
        let mut st = self.st();
        st.inv = Some(inv.clone());
        st.scan_state.insert("inventory".into(), "done".into());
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
    fn restore_point_if(&self, a: &Value, reason: &str) -> Result<Option<restore::RestoreOutcome>> {
        if !flag(a, "restore_point") {
            return Ok(None);
        }
        let o = restore::create(&self.ps, self.is_admin, reason)?;
        self.log.info("azione", &format!("Punto di ripristino prima di «{reason}»: {}", o.message));
        Ok(Some(o))
    }

    fn clean_ids(a: &Value) -> Result<Vec<String>> {
        let mut ids: Vec<String> = a["ids"].as_array().map(|x| x.iter().filter_map(|i| i.as_str().map(String::from)).collect()).unwrap_or_default();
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

    pub fn dispatch(&self, cmd: &str, a: &Value) -> Result<Value> {
        let now = now_ms();
        match cmd {
            "app_info" => {
                let (pm_ok, pm_note) = self.recorder.presentmon_status();
                let scan = self.st().scan_state.clone();
                Ok(json!({
                    "version": APP_VERSION, "is_windows": cfg!(windows), "is_admin": self.is_admin, "powershell": self.ps.available(),
                    "data_dir": self.paths.data_dir, "local_device_id": self.local.id, "scan_state": scan,
                    "presentmon": { "available": pm_ok, "note": pm_note },
                    "theme": self.db.setting_get("theme")?.unwrap_or_else(|| "dark".into()),
                }))
            }
            // ───────── dispositivi ─────────
            "devices_list" => Ok(serde_json::to_value(self.devices.list()?)?),
            "device_rename" => {
                self.devices.rename(s(a, "id")?, s(a, "name")?)?;
                Ok(json!(true))
            }
            "device_set_psu" => {
                self.devices.set_psu(s(a, "id")?, a["model"].as_str().unwrap_or(""), a["watts"].as_u64().map(|w| w as u32))?;
                Ok(json!(true))
            }
            "device_set_notes" => {
                self.devices.set_notes(s(a, "id")?, a["notes"].as_str().unwrap_or(""))?;
                Ok(json!(true))
            }
            "device_delete" => {
                self.devices.delete(s(a, "id")?)?;
                self.log.info("sistema", "Dispositivo importato eliminato");
                Ok(json!(true))
            }
            "device_export" => {
                let id = s(a, "id")?;
                let opt = if id == self.local.id { self.optimizer.history(100)? } else { vec![] };
                let text = self.devices.export_bundle(id, opt)?;
                let name: String = self.devices.get(id)?.map(|d| d.name).unwrap_or_default().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
                std::fs::create_dir_all(&self.paths.exports_dir)?;
                let file = self.paths.exports_dir.join(format!("{}-{}.cobalto", if name.is_empty() { "PC".into() } else { name }, report::fmt_ts(now, 0).replace([' ', ':'], "-")));
                std::fs::write(&file, &text)?;
                self.log.info("sistema", &format!("Pacchetto esportato: {}", file.display()));
                Ok(json!({ "path": file, "bytes": text.len() }))
            }
            "device_import" => {
                let d = self.devices.import_bundle(s(a, "text")?)?;
                self.log.info("sistema", &format!("Pacchetto importato: {}", d.name));
                Ok(serde_json::to_value(d)?)
            }
            // ───────── inventario e salute ─────────
            "inventory_get" => {
                if self.is_remote(a) {
                    let id = s(a, "device_id")?;
                    return Ok(match self.devices.latest_snapshot(id)? {
                        Some((ts, inv)) => json!({ "inventory": inv, "collected_ms": ts, "remote": true }),
                        None => json!({ "inventory": null, "remote": true }),
                    });
                }
                let st = self.st();
                let verdicts = st.inv.as_ref().map(|i| crate::diskverdict::verdicts(&i.disks, &crate::health::Thresholds::default())).unwrap_or_default();
                Ok(json!({ "inventory": st.inv, "collected_ms": st.inv.as_ref().map(|i| i.collected_ms), "remote": false, "scan_state": st.scan_state, "disk_verdicts": verdicts }))
            }
            "inventory_refresh" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(self.refresh_inventory()?)?)
            }
            "health_get" => {
                if self.is_remote(a) {
                    let id = s(a, "device_id")?;
                    let rows = self.devices.analyses(id, 1, true)?;
                    return Ok(json!({ "report": rows.first().map(|r| r.report.clone()), "remote": true }));
                }
                let r = self.compute_health()?;
                if flag(a, "save") {
                    self.devices.save_analysis(&self.local.id, r.total, &serde_json::to_value(&r)?)?;
                }
                Ok(json!({ "report": r, "remote": false }))
            }
            "verdict_get" => {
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
            "updates_overview" => {
                self.require_local(a)?;
                let health = self.compute_health()?;
                let inv = self.inventory()?;
                let (drv, upd) = {
                    let st = self.st();
                    (st.drivers.clone(), st.updates.clone())
                };
                Ok(serde_json::to_value(updates_overview::build(&inv, drv.as_ref(), upd.as_ref(), &health, now_ms()))?)
            }
            "maintenance_get" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(maintenance::build(|k| self.db.setting_get(k).ok().flatten(), now_ms(), self.has_battery()))?)
            }
            "maintenance_mark" => {
                self.require_local(a)?;
                let id = s(a, "id")?;
                if !maintenance::is_known(id) {
                    bail!("Voce di manutenzione sconosciuta.");
                }
                let now = now_ms();
                let when = match a["date_ms"].as_i64() {
                    Some(d) => maintenance::check_date(d, now).map_err(|e| anyhow!(e))?,
                    None => now,
                };
                self.db.setting_set(&maintenance::key(id), &when.to_string())?;
                Ok(serde_json::to_value(maintenance::build(|k| self.db.setting_get(k).ok().flatten(), now, self.has_battery()))?)
            }
            "maintenance_clear" => {
                self.require_local(a)?;
                let id = s(a, "id")?;
                if !maintenance::is_known(id) {
                    bail!("Voce di manutenzione sconosciuta.");
                }
                self.db.setting_set(&maintenance::key(id), "")?;
                Ok(serde_json::to_value(maintenance::build(|k| self.db.setting_get(k).ok().flatten(), now_ms(), self.has_battery()))?)
            }
            "health_history" => {
                let id = a["device_id"].as_str().unwrap_or(&self.local.id);
                Ok(serde_json::to_value(self.devices.analyses(id, a["limit"].as_u64().unwrap_or(60) as usize, false)?)?)
            }
            "health_config_get" => Ok(serde_json::to_value(self.health_cfg())?),
            "health_config_set" => {
                let cfg: HealthConfig = serde_json::from_value(a["config"].clone()).context("Configurazione non valida")?;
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
            "health_config_reset" => {
                self.db.setting_set("health_config", &serde_json::to_string(&HealthConfig::default())?)?;
                Ok(serde_json::to_value(HealthConfig::default())?)
            }
            // ───────── monitoraggio ─────────
            "live_latest" => Ok(serde_json::to_value(self.monitor.latest())?),
            "live_history" => Ok(serde_json::to_value(self.monitor.history(a["window_secs"].as_u64().unwrap_or(300), a["max_points"].as_u64().unwrap_or(300) as usize))?),
            "live_extremes" => Ok(serde_json::to_value(crate::monitor::extremes_of(&self.monitor.history_range(a["window_secs"].as_u64().unwrap_or(300), a["since_ms"].as_i64())))?),
            "live_export_csv" => {
                self.require_local(a)?;
                let pts = self.monitor.history_range(a["window_secs"].as_u64().unwrap_or(300), a["since_ms"].as_i64());
                if pts.is_empty() {
                    bail!("Non ci sono ancora misure da salvare in questa finestra.");
                }
                let tz = a["tz_offset_min"].as_i64().unwrap_or(0);
                std::fs::create_dir_all(&self.paths.exports_dir)?;
                let filename = format!("Cobalto_misure_{}.csv", report::fmt_ts_secs(now_ms(), tz).replace([' ', ':'], "-"));
                let path = self.paths.exports_dir.join(&filename);
                std::fs::write(&path, crate::monitor::to_csv(&pts, tz))?;
                self.log.info("sistema", &format!("Misure del monitor salvate in CSV: {} ({} righe)", path.display(), pts.len()));
                Ok(json!({ "path": path, "filename": filename, "rows": pts.len() }))
            }
            "live_stats" => Ok(serde_json::to_value(self.monitor.stats(a["window_secs"].as_u64().unwrap_or(300)))?),
            "top_processes" => Ok(serde_json::to_value(self.monitor.top_processes())?),
            "sensors_status" => {
                let inv = self.st().inv.clone().unwrap_or_default();
                let slow = self.monitor.latest().and_then(|l| l.gpus.first().map(|g| (g.temp_slowdown_c, g.temp_max_operating_c))).unwrap_or((None, None));
                Ok(json!({ "status": self.hub.status(), "cpu_profile": thermal::cpu_profile(&inv.cpu.name), "gpu_profile": thermal::gpu_profile(slow.0, slow.1), "cpu_temp": self.hub.cpu_temp() }))
            }
            // ───────── impostazioni ─────────
            "settings_get" => {
                let mut m = serde_json::Map::new();
                for (k, v) in self.db.settings_all()? {
                    if k != "health_config" {
                        m.insert(k, json!(v));
                    }
                }
                Ok(Value::Object(m))
            }
            "settings_set" => {
                let (k, v) = (s(a, "key")?, s(a, "value")?);
                let ok = match k {
                    "theme" => matches!(v, "dark" | "light"),
                    "anim" => matches!(v, "vivid" | "calm"),
                    "monitor_window" => matches!(v, "300" | "900" | "3600" | "0"),
                    "steam_requirements_optin" | "learn_hints" | "tutorial_done" | "home_intro_dismissed" => matches!(v, "0" | "1"),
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
            // ───────── optimizer ─────────
            "optimizer_scan" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(self.optimizer.scan(&self.inventory()?))?)
            }
            "optimizer_apply" => {
                self.require_local(a)?;
                if !flag(a, "confirmed") {
                    bail!("Serve la conferma esplicita dell'utente per applicare una modifica.");
                }
                let rp = self.restore_point_if(a, "prima di una ottimizzazione")?;
                let mut out = self.optimizer.apply(s(a, "action_id")?, a["target"].as_str(), true)?;
                if let Some(r) = rp {
                    out.details.insert(0, format!("Punto di ripristino: {}", r.message));
                }
                Ok(serde_json::to_value(out)?)
            }
            "optimizer_restore" => {
                self.require_local(a)?;
                let id = s(a, "backup_id")?;
                if let Some(b) = self.backups.get(id)? {
                    if let Some(r) = self.restore_game_backup(&b)? {
                        return Ok(r);
                    }
                }
                Ok(serde_json::to_value(self.optimizer.restore(id)?)?)
            }
            "tidy_scan" => self.cmd_tidy_scan(a),
            "tidy_extras" => self.cmd_tidy_extras(a),
            "tidy_trash" => self.cmd_tidy_trash(a),
            "care_guides" => Ok(serde_json::to_value(crate::care::visible(self.has_battery()))?),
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
            "optimizer_history" => Ok(json!(self.optimizer.history(a["limit"].as_u64().unwrap_or(100) as usize)?)),
            "backups_list" => Ok(serde_json::to_value(self.backups.list(&self.local.id, 200)?)?),
            "close_process" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(self.optimizer.close_process(s(a, "name")?, flag(a, "confirmed"))?)?)
            }
            "startup_list" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(lists::list_startup(&self.ps)?)?)
            }
            "services_list" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(lists::list_services(&self.ps)?)?)
            }
            "apps_list" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(lists::list_apps(&self.ps)?)?)
            }
            "storage_analyze" => {
                self.require_local(a)?;
                let p = match a["path"].as_str() {
                    Some(p) if !p.is_empty() => PathBuf::from(p),
                    _ => PathBuf::from(std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default()),
                };
                Ok(serde_json::to_value(storage::analyze(&p, Duration::from_secs(25))?)?)
            }
            // ───────── driver e Windows ─────────
            "drivers_scan" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(self.scan_drivers()?)?)
            }
            "drivers_get" => Ok(serde_json::to_value(self.st().drivers.clone())?),
            "updates_check" => {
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
            "updates_get" => Ok(serde_json::to_value(self.st().updates.clone())?),
            "stability_scan" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(self.scan_stability(a["days"].as_u64().unwrap_or(30).clamp(1, 90) as u32)?)?)
            }
            "stability_get" => Ok(serde_json::to_value(self.st().stability.clone())?),
            // ───────── giochi ─────────
            "games_list" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(games::detect(&Roots::from_env(self.volume_roots())))?)
            }
            "game_requirements" => {
                if !flag(a, "consent") || self.db.setting_get("steam_requirements_optin")?.as_deref() != Some("1") {
                    bail!("Serve il consenso: la ricerca invia a Steam solo il numero dell'app. Attivalo nelle Impostazioni e conferma.");
                }
                let id = s(a, "app_id")?;
                let v = self.ps.run_json(&scripts::STEAMREQ, Some(&json!({ "app_id": id })), Duration::from_secs(30))?;
                Ok(serde_json::to_value(games::parse_steam_requirements(&v["raw"], id))?)
            }
            "session_start" => {
                self.require_local(a)?;
                Ok(json!({ "id": self.recorder.start(s(a, "game")?, s(a, "process")?, a["label"].as_str().unwrap_or(""))? }))
            }
            "session_status" => Ok(serde_json::to_value(self.recorder.status())?),
            "session_stop" => {
                let gpus = self.st().inv.as_ref().map(|i| i.gpus.clone()).unwrap_or_default();
                let sess = self.recorder.stop(&gpus)?;
                let d = self.build_diagnosis(&sess.summary, true)?;
                self.db.cache_set(&format!("diag:{}", sess.id), &serde_json::to_string(&d)?)?;
                Ok(json!({ "session": sess, "diagnosis": d }))
            }
            "session_list" => Ok(json!(self.recorder.list(a["limit"].as_u64().unwrap_or(50) as usize)?)),
            "session_get" => {
                let sess = self.recorder.get(s(a, "id")?)?.ok_or_else(|| anyhow!("Sessione non trovata."))?;
                let d = self.diagnose(&sess)?;
                Ok(json!({ "session": sess, "diagnosis": d }))
            }
            "session_delete" => {
                self.recorder.delete(s(a, "id")?)?;
                Ok(json!(true))
            }
            // ───────── League of Legends ─────────
            "lol_analyze" => {
                self.require_local(a)?;
                let r = self.analyze_lol();
                let procs = lol::check_processes(&self.running_counts());
                let plan = lol::repair_plan(&r, &procs, self.lol_running());
                Ok(json!({ "report": r, "processes": procs, "plan": plan, "running": self.lol_running() }))
            }
            "lol_clean_logs" => {
                self.require_local(a)?;
                if !flag(a, "confirmed") {
                    bail!("Serve la conferma esplicita.");
                }
                let dir = self.lol_install_dir();
                let r = lol::clean_old_logs(&dir, self.lol_running())?;
                self.log.info("azione", &format!("LoL: eliminati {} log vecchi ({} byte)", r.deleted_files, r.freed_bytes));
                Ok(json!({ "deleted_files": r.deleted_files, "freed_bytes": r.freed_bytes, "skipped": r.skipped_files }))
            }
            "lol_open_client" => {
                self.require_local(a)?;
                let pd = crate::paths::program_data().ok_or_else(|| anyhow!("Cartella dati di Windows non trovata."))?;
                lol::open_riot_client(&pd)?;
                self.log.info("azione", "Aperto il Riot Client");
                Ok(json!(true))
            }
            // ───────── pulizia profonda ─────────
            "clean_scan" => {
                self.require_local(a)?;
                if flag(a, "cached") {
                    if let Some((ts, e)) = &self.st().clean_cache {
                        if now - *ts < 300_000 {
                            return Ok(json!({ "entries": e, "is_admin": self.is_admin, "scanned_ms": ts, "from_cache": true }));
                        }
                    }
                }
                let env = self.clean_env();
                let entries = deepclean::scan(&env, &deepclean::catalog(&env), &self.ps);
                self.st().clean_cache = Some((now, entries.clone()));
                Ok(json!({ "entries": entries, "is_admin": self.is_admin, "scanned_ms": now, "from_cache": false }))
            }
            "clean_run" => {
                self.require_local(a)?;
                if !flag(a, "confirmed") {
                    bail!("Serve la conferma esplicita.");
                }
                let ids = Self::clean_ids(a)?;
                let env = self.clean_env();
                let items = deepclean::catalog(&env);
                let rp = self.restore_point_if(a, "prima di una pulizia profonda")?;
                let mut out = self.run_clean(&env, &items, &ids, "Pulizia profonda")?;
                out["restore"] = serde_json::to_value(rp)?;
                Ok(out)
            }
            "clean_games_list" => {
                self.require_local(a)?;
                let env = self.clean_env();
                let list: Vec<Value> = self
                    .game_profiles()
                    .iter()
                    .map(|g| json!({ "id": g.id, "name": g.name, "install_dir": g.install_dir, "launcher": g.launcher, "custom": g.custom, "usable": deepclean::is_safe_game_root(&g.install_dir, &env) && g.install_dir.is_dir(), "running": self.game_running(g).is_some(), "tuned": self.game_backups(&g.id).iter().any(|h| h["rescue"] != json!(true)) }))
                    .collect();
                Ok(json!(list))
            }
            "user_game_add" => {
                self.require_local(a)?;
                let name: String = s(a, "name")?.trim().chars().filter(|c| !c.is_control()).collect();
                if name.is_empty() || name.chars().count() > 60 {
                    bail!("Il nome del gioco deve avere da 1 a 60 caratteri.");
                }
                let folder = s(a, "folder")?.trim().trim_matches('"').to_string();
                let path = PathBuf::from(&folder);
                let env = self.clean_env();
                if !path.is_absolute() {
                    bail!("Indica il percorso completo della cartella del gioco (per esempio D:\\Giochi\\NomeGioco).");
                }
                if !deepclean::is_safe_game_root(&path, &env) {
                    bail!("Questa cartella non è accettabile: Cobalto non lavora su cartelle di Windows, di sistema o personali.");
                }
                match std::fs::symlink_metadata(&path) {
                    Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
                    _ => bail!("La cartella non esiste (o è un collegamento): controlla il percorso."),
                }
                let slug = deepclean::slug(&name);
                if slug.is_empty() {
                    bail!("Il nome deve contenere almeno una lettera o un numero.");
                }
                let id = format!("custom:{slug}");
                let mut list = self.user_games();
                if list.len() >= 50 {
                    bail!("Hai raggiunto il massimo di 50 giochi inseriti.");
                }
                if list.iter().any(|g| g.id == id) || self.game_profiles().iter().any(|g| g.install_dir == path) {
                    bail!("Questo gioco (o questa cartella) è già nell'elenco.");
                }
                list.push(UserGame { id: id.clone(), name, install_dir: folder });
                self.save_user_games(&list)?;
                self.log.info("sistema", &format!("Gioco aggiunto per la pulizia: {id}"));
                Ok(json!({ "id": id }))
            }
            "user_game_remove" => {
                self.require_local(a)?;
                let id = s(a, "id")?;
                let mut list = self.user_games();
                let before = list.len();
                list.retain(|g| g.id != id);
                if list.len() == before {
                    bail!("Gioco non trovato tra quelli inseriti da te.");
                }
                self.save_user_games(&list)?;
                Ok(json!(true))
            }
            "clean_game_scan" => {
                self.require_local(a)?;
                let id = s(a, "game_id")?;
                let g = self.game_profiles().into_iter().find(|g| g.id == id).ok_or_else(|| anyhow!("Gioco non trovato."))?;
                let env = self.clean_env();
                let items = deepclean::game_items(&env, &g);
                if items.is_empty() {
                    bail!("La cartella del gioco non esiste o non è accettabile per la pulizia.");
                }
                let entries = deepclean::scan(&env, &items, &self.ps);
                Ok(json!({ "game": { "id": g.id, "name": g.name, "install_dir": g.install_dir }, "entries": entries, "running": self.game_running(&g) }))
            }
            "clean_game_run" => {
                self.require_local(a)?;
                if !flag(a, "confirmed") {
                    bail!("Serve la conferma esplicita.");
                }
                let id = s(a, "game_id")?;
                let g = self.game_profiles().into_iter().find(|g| g.id == id).ok_or_else(|| anyhow!("Gioco non trovato."))?;
                if let Some(p) = self.game_running(&g) {
                    bail!("Chiudi il gioco ({p}) prima di pulire: i file in uso non si possono eliminare e i log servono ancora.");
                }
                let ids = Self::clean_ids(a)?;
                let env = self.clean_env();
                let items = deepclean::game_items(&env, &g);
                self.run_clean(&env, &items, &ids, &format!("Pulizia di {}", g.name))
            }
            // ───────── punto di ripristino, arresti anomali, controlli ─────────
            "restore_status" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(restore::status(&self.ps)?)?)
            }
            "restore_create" => {
                self.require_local(a)?;
                if !flag(a, "confirmed") {
                    bail!("Serve la conferma esplicita.");
                }
                let o = restore::create(&self.ps, self.is_admin, a["reason"].as_str().unwrap_or("manuale"))?;
                self.log.info("azione", &format!("Punto di ripristino: {}", o.message));
                Ok(serde_json::to_value(o)?)
            }
            "crashes_scan" => {
                self.require_local(a)?;
                if !self.ps.available() {
                    bail!("Il dettaglio degli arresti anomali è disponibile solo su Windows.");
                }
                let days = a["days"].as_u64().unwrap_or(90).clamp(1, 365);
                let v = self.ps.run_json(&scripts::CRASHES, Some(&json!({ "days": days })), Duration::from_secs(120))?;
                let mut r = CrashReport::from_json(&v, now);
                let high_perf_offered = self
                    .inventory()
                    .map(|inv| self.optimizer.scan(&inv).actions.iter().any(|x| x.id == "power_plan" && x.state == "applicable" && x.target.as_deref() == Some(crate::optimizer::HIGH_PERF)))
                    .unwrap_or(false);
                r.plan = Some(crate::crashes::fix_plan(&r, &crate::crashes::FixContext { is_admin: self.is_admin, high_perf_offered }));
                self.st().crashes = Some(r.clone());
                Ok(serde_json::to_value(r)?)
            }
            "crashes_get" => Ok(serde_json::to_value(self.st().crashes.clone())?),
            "tuning_scan" => {
                self.require_local(a)?;
                let inv = self.inventory()?;
                let disp = if self.ps.available() {
                    self.ps.run_json(&scripts::DISPLAYS, None, Duration::from_secs(60)).map(|v| tuning::parse_displays(&v)).map_err(|e| format!("{e:#}"))
                } else {
                    Ok(vec![])
                };
                Ok(json!([tuning::ram_item(&inv), tuning::display_item(&inv, disp)]))
            }
            "open_windows_setting" => {
                if !cfg!(windows) {
                    bail!("Disponibile solo su Windows.");
                }
                let mut c = match s(a, "id")? {
                    "display" => ms_settings("ms-settings:display"),
                    "display_advanced" => ms_settings("ms-settings:display-advanced"),
                    "storage" => ms_settings("ms-settings:storagesense"),
                    "windows_update" => ms_settings("ms-settings:windowsupdate"),
                    "system_protection" => std::process::Command::new("SystemPropertiesProtection.exe"),
                    "apps" => ms_settings("ms-settings:appsfeatures"),
                    "startup_apps" => ms_settings("ms-settings:startupapps"),
                    "memory_diagnostic" => std::process::Command::new("mdsched.exe"),
                    _ => bail!("Pagina delle impostazioni non consentita."),
                };
                c.spawn().map_err(|e| anyhow!("Impossibile aprire le impostazioni: {e}"))?;
                Ok(json!(true))
            }
            "diagnostic_report" => {
                let inv = self.st().inv.clone();
                let scan = self.st().scan_state.clone();
                let (pm_ok, pm_note) = self.recorder.presentmon_status();
                let sensors = self.hub.status();
                let log = self.log.list(200, None)?;
                let mut hide: Vec<String> = ["USERNAME", "USER", "COMPUTERNAME", "HOSTNAME"].iter().filter_map(|k| std::env::var(k).ok()).collect();
                hide.extend(sysinfo::System::host_name());
                hide.push(self.local.name.clone());
                let text = diagnostics::build(&diagnostics::ReportInput {
                    version: APP_VERSION,
                    is_windows: cfg!(windows),
                    is_admin: self.is_admin,
                    powershell: self.ps.available(),
                    portable: self.paths.portable,
                    os: inv.as_ref().map(|i| format!("{} {} (build {})", i.os.caption, i.os.version, i.os.build)).unwrap_or_default(),
                    cpu: inv.as_ref().map(|i| i.cpu.name.clone()).unwrap_or_default(),
                    gpus: inv.as_ref().map(|i| i.gpus.iter().map(|g| g.name.clone()).collect()).unwrap_or_default(),
                    ram_gb: inv.as_ref().filter(|i| i.memory.total_bytes > 0).map(|i| (i.memory.total_bytes as f64 / 1_073_741_824.0).round() as u64),
                    scan_state: &scan,
                    presentmon: format!("{} — {}", if pm_ok { "pronto" } else { "non disponibile" }, pm_note),
                    sensors: format!(
                        "sensori avanzati {}, nvidia-smi {}, LibreHardwareMonitor {}",
                        if sensors.sidecar_connected { "collegati" } else { "non collegati" },
                        if sensors.nvidia_smi { "ok" } else { "n.d." },
                        sensors.lhm_wmi.as_deref().unwrap_or("n.d.")
                    ),
                    log: &log,
                    hide,
                    now_ms: now,
                });
                if flag(a, "save") {
                    std::fs::create_dir_all(&self.paths.reports_dir)?;
                    let path = self.paths.reports_dir.join(format!("Cobalto_diagnostica_{}.txt", report::fmt_ts(now, 0).replace([' ', ':'], "-")));
                    std::fs::write(&path, &text)?;
                    self.log.info("sistema", &format!("Rapporto di diagnostica salvato: {}", path.display()));
                    return Ok(json!({ "text": text, "path": path }));
                }
                Ok(json!({ "text": text }))
            }
            // ───────── report ─────────
            "report_build" | "report_export" => {
                let tz = a["tz_offset_min"].as_i64().unwrap_or(0);
                let remote = self.is_remote(a);
                let dev_id = a["device_id"].as_str().unwrap_or(&self.local.id).to_string();
                let device = self.devices.get(&dev_id)?.ok_or_else(|| anyhow!("Dispositivo non trovato."))?;
                let (inv, health, stab, drv, upd) = if remote {
                    let rep: Option<HealthReport> = self.devices.analyses(&dev_id, 1, true)?.first().and_then(|r| serde_json::from_value(r.report.clone()).ok());
                    (self.devices.latest_snapshot(&dev_id)?.map(|x| x.1), rep, None, None, None)
                } else {
                    let h = self.compute_health().ok();
                    let st = self.st();
                    (st.inv.clone(), h, st.stability.clone(), st.drivers.clone(), st.updates.clone())
                };
                let opt = if remote { vec![] } else { self.optimizer.history(30)? };
                let html = report::build_html(&ReportData {
                    device: &device,
                    generated_ms: now,
                    tz_offset_min: tz,
                    inventory: inv.as_ref(),
                    health: health.as_ref(),
                    stability: stab.as_ref(),
                    drivers: drv.as_ref(),
                    updates: upd.as_ref(),
                    optimizations: &opt,
                    app_version: APP_VERSION,
                });
                let safe: String = device.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
                let filename = format!("Cobalto_{}_{}.html", safe, report::fmt_ts(now, tz).replace([' ', ':'], "-"));
                if cmd == "report_export" {
                    std::fs::create_dir_all(&self.paths.reports_dir)?;
                    let path = self.paths.reports_dir.join(&filename);
                    std::fs::write(&path, &html)?;
                    self.log.info("sistema", &format!("Rapporto salvato: {}", path.display()));
                    return Ok(json!({ "path": path, "filename": filename }));
                }
                Ok(json!({ "html": html, "filename": filename }))
            }
            // ───────── registro e trasparenza ─────────
            "oplog_list" => Ok(serde_json::to_value(self.log.list(a["limit"].as_u64().unwrap_or(300) as usize, a["kind"].as_str())?)?),
            "scripts_list" => Ok(json!([
                scripts::INVENTORY,
                scripts::PROBE,
                scripts::STABILITY,
                scripts::DRIVERS,
                scripts::WINUPDATE,
                scripts::STARTUP,
                scripts::APPS,
                scripts::SERVICES,
                scripts::ACT_REGISTRY,
                scripts::ACT_STARTUP,
                scripts::ACT_SERVICE,
                scripts::ACT_POWER,
                scripts::ACT_GROUP,
                scripts::FILEVER,
                scripts::STEAMREQ,
                scripts::ACT_CLEAN,
                scripts::ACT_RESTOREPOINT,
                scripts::CRASHES,
                scripts::DISPLAYS,
                scripts::ACT_NVIDIAAPP,
                scripts::ACT_GPUPREF,
                scripts::BATTERY,
                scripts::BOOT,
                scripts::INTEGRITY,
                scripts::ACT_INTEGRITY,
                scripts::ACT_TRASH,
                scripts::RELIABILITY,
                scripts::BOOTSLOW,
                scripts::STARTUP_SIG,
                scripts::ACT_WINUPDATE
            ]
            .iter()
            .map(|x| json!({ "name": x.name, "description": x.description, "body": x.body, "modifies_system": x.name.starts_with("act_") }))
            .collect::<Vec<_>>())),
            "open_url" => {
                let u = s(a, "url")?;
                if !allowed_url(u) {
                    bail!("Indirizzo non consentito: Cobalto apre solo siti ufficiali di produttori.");
                }
                open_in_browser(u)?;
                Ok(json!(true))
            }
            "restart_elevated" => {
                if !cfg!(windows) {
                    bail!("Disponibile solo su Windows.");
                }
                let exe = std::env::current_exe()?;
                let mut c = std::process::Command::new(ps::powershell_exe());
                c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", "Start-Process -FilePath $env:COBALTO_EXE -Verb RunAs"]).env("COBALTO_EXE", &exe);
                ps::hide_window(&mut c);
                c.spawn()?;
                self.log.info("sistema", "Richiesto il riavvio come amministratore (Windows mostrerà la richiesta di conferma)");
                Ok(json!({ "note": "Windows chiederà conferma. Quando la nuova finestra è aperta, chiudi questa." }))
            }
            other => bail!("Comando sconosciuto: {other}"),
        }
    }
}

fn open_in_browser(url: &str) -> Result<()> {
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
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
    let mut c = std::process::Command::new("explorer.exe");
    c.arg(uri);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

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
