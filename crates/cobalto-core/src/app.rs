//! Oggetto applicativo `Core`: possiede tutti i servizi e smista i comandi dell'interfaccia.
//! L'interfaccia (Tauri o il ponte di sviluppo) chiama solo `Core::dispatch(comando, argomenti)`.

use crate::backup::BackupStore;
use crate::db::{now_ms, Db};
use crate::devices::Devices;
use crate::diagnose::{self, BgProc, DiagInput};
use crate::drivers::{self, DriverScan, UpdateScan};
use crate::games::{self, Roots};
use crate::health::{self, HealthConfig, HealthInputs, HealthReport};
use crate::inventory;
use crate::lists;
use crate::lol::{self, LolReport};
use crate::model::{Device, Inventory};
use crate::monitor::Monitor;
use crate::optimizer::Optimizer;
use crate::oplog::OpLog;
use crate::paths::Paths;
use crate::processes;
use crate::ps::{self, scripts, Ps, Runner};
use crate::report::{self, ReportData};
use crate::sensors::SensorHub;
use crate::session::Recorder;
use crate::stability::StabilityReport;
use crate::storage;
use crate::thermal;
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
}

fn s<'a>(a: &'a Value, k: &str) -> Result<&'a str> {
    a[k].as_str().ok_or_else(|| anyhow!("Parametro mancante: {k}"))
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
    ["nvidia.com", "amd.com", "intel.com", "microsoft.com", "riotgames.com", "support-leagueoflegends.riotgames.com", "asus.com", "msi.com", "gigabyte.com", "asrock.com", "dell.com", "hp.com", "lenovo.com", "acer.com", "github.com"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
        && (!host.ends_with("github.com") || url.starts_with("https://github.com/GameTechDev/PresentMon") || url.starts_with("https://github.com/LibreHardwareMonitor/"))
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
        let core = Arc::new(Core { paths, db, log, ps, hub, monitor, devices, backups, optimizer, recorder, local, is_admin, sidecar: Mutex::new(sidecar), state: Mutex::new(State { inv: snap, ..Default::default() }) });
        Ok(core)
    }

    fn st(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Raccolta iniziale in background: inventario, poi eventi di stabilità e driver (sola lettura).
    pub fn spawn_initial_scan(self: &Arc<Self>) {
        let c = self.clone();
        std::thread::spawn(move || {
            let _ = c.refresh_inventory();
            if c.ps.available() {
                let _ = c.scan_stability(30);
                let _ = c.scan_drivers();
            }
        });
    }

    pub fn refresh_inventory(&self) -> Result<Inventory> {
        self.st().scan_state.insert("inventory".into(), "running".into());
        let inv = inventory::collect(&self.ps, self.is_admin);
        self.devices.save_snapshot(&self.local.id, &inv)?;
        self.monitor.set_hardware_hints(inv.gpus.clone(), inv.cpu.max_mhz);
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
                Ok(json!({ "inventory": st.inv, "collected_ms": st.inv.as_ref().map(|i| i.collected_ms), "remote": false, "scan_state": st.scan_state }))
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
            "health_history" => {
                let id = a["device_id"].as_str().unwrap_or(&self.local.id);
                Ok(serde_json::to_value(self.devices.analyses(id, a["limit"].as_u64().unwrap_or(60) as usize, false)?)?)
            }
            "health_config_get" => Ok(serde_json::to_value(self.health_cfg())?),
            "health_config_set" => {
                let cfg: HealthConfig = serde_json::from_value(a["config"].clone()).context("Configurazione non valida")?;
                let w = &cfg.weights;
                if [w.hardware, w.temperature, w.performance, w.storage, w.software, w.security].iter().any(|x| !x.is_finite() || *x < 0.0 || *x > 100.0) || cfg.penalty_warning < 0.0 || cfg.penalty_critical < cfg.penalty_warning || cfg.possible_factor < 0.0 || cfg.possible_factor > 1.0 {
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
                    "monitor_window" => matches!(v, "300" | "900" | "3600" | "0"),
                    "steam_requirements_optin" | "learn_hints" => matches!(v, "0" | "1"),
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
                Ok(serde_json::to_value(self.optimizer.apply(s(a, "action_id")?, a["target"].as_str(), flag(a, "confirmed"))?)?)
            }
            "optimizer_restore" => {
                self.require_local(a)?;
                Ok(serde_json::to_value(self.optimizer.restore(s(a, "backup_id")?)?)?)
            }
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
                let html = report::build_html(&ReportData { device: &device, generated_ms: now, tz_offset_min: tz, inventory: inv.as_ref(), health: health.as_ref(), stability: stab.as_ref(), drivers: drv.as_ref(), updates: upd.as_ref(), optimizations: &opt, app_version: APP_VERSION });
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
                scripts::INVENTORY, scripts::PROBE, scripts::STABILITY, scripts::DRIVERS, scripts::WINUPDATE, scripts::STARTUP, scripts::APPS, scripts::SERVICES,
                scripts::ACT_REGISTRY, scripts::ACT_STARTUP, scripts::ACT_SERVICE, scripts::ACT_POWER, scripts::ACT_GROUP, scripts::FILEVER, scripts::STEAMREQ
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_allow_list_blocks_lookalikes_and_non_https() {
        assert!(allowed_url("https://www.nvidia.com/Download/index.aspx"));
        assert!(allowed_url("https://support.microsoft.com/it-it"));
        assert!(allowed_url("https://github.com/GameTechDev/PresentMon/releases"));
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
        assert!(core.dispatch("health_config_set", &json!({ "config": { "penalty_warning": 50.0, "penalty_critical": 10.0 } })).is_err());
        // consenso di rete obbligatorio per i requisiti Steam
        assert!(core.dispatch("game_requirements", &json!({ "app_id": "1", "consent": true })).is_err());
        let log = core.dispatch("oplog_list", &json!({ "limit": 10 })).unwrap();
        assert!(!log.as_array().unwrap().is_empty());
        let sc = core.dispatch("scripts_list", &json!({})).unwrap();
        assert!(sc.as_array().unwrap().iter().any(|x| x["modifies_system"] == json!(true)));
    }
}
