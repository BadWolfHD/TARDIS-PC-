//! Punto di ripristino, arresti anomali, finestre di Windows, rapporti e trasparenza.

use super::*;

#[derive(Deserialize)]
struct RestoreCreateArgs {
    #[serde(default)]
    confirmed: bool,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct CrashesScanArgs {
    days: Option<u64>,
}

#[derive(Deserialize)]
struct OpenWindowsSettingArgs {
    id: String,
}

#[derive(Deserialize)]
struct DiagnosticReportArgs {
    #[serde(default)]
    save: bool,
}

#[derive(Deserialize)]
struct ReportArgs {
    tz_offset_min: Option<i64>,
    device_id: Option<String>,
}

#[derive(Deserialize)]
struct OplogListArgs {
    limit: Option<u64>,
    kind: Option<String>,
}

#[derive(Deserialize)]
struct OpenUrlArgs {
    url: String,
}

impl Core {
    pub(super) fn cmd_restore_status(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        Ok(serde_json::to_value(restore::status(&self.ps)?)?)
    }

    pub(super) fn cmd_restore_create(&self, a: &Value) -> Result<Value> {
        let p: RestoreCreateArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("Serve la conferma esplicita.");
        }
        let o = restore::create(&self.ps, self.is_admin, p.reason.as_deref().unwrap_or("manuale"))?;
        self.log.info("azione", &format!("Punto di ripristino: {}", o.message));
        Ok(serde_json::to_value(o)?)
    }

    pub(super) fn cmd_crashes_scan(&self, a: &Value) -> Result<Value> {
        let p: CrashesScanArgs = args(a)?;
        let now = now_ms();
        self.require_local(a)?;
        if !self.ps.available() {
            bail!("Il dettaglio degli arresti anomali è disponibile solo su Windows.");
        }
        let days = p.days.unwrap_or(90).clamp(1, 365);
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

    pub(super) fn cmd_crashes_get(&self) -> Result<Value> {
        Ok(serde_json::to_value(self.st().crashes.clone())?)
    }

    pub(super) fn cmd_tuning_scan(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let inv = self.inventory()?;
        let disp = if self.ps.available() { self.ps.run_json(&scripts::DISPLAYS, None, Duration::from_secs(60)).map(|v| tuning::parse_displays(&v)).map_err(|e| format!("{e:#}")) } else { Ok(vec![]) };
        Ok(json!([tuning::ram_item(&inv), tuning::display_item(&inv, disp)]))
    }

    pub(super) fn cmd_open_windows_setting(&self, a: &Value) -> Result<Value> {
        let p: OpenWindowsSettingArgs = args(a)?;
        if !cfg!(windows) {
            bail!("Disponibile solo su Windows.");
        }
        let mut c = match p.id.as_str() {
            "display" => ms_settings("ms-settings:display"),
            "display_advanced" => ms_settings("ms-settings:display-advanced"),
            "storage" => ms_settings("ms-settings:storagesense"),
            "windows_update" => ms_settings("ms-settings:windowsupdate"),
            "system_protection" => std::process::Command::new(crate::paths::system_exe("SystemPropertiesProtection.exe")),
            "apps" => ms_settings("ms-settings:appsfeatures"),
            "startup_apps" => ms_settings("ms-settings:startupapps"),
            "memory_diagnostic" => std::process::Command::new(crate::paths::system_exe("mdsched.exe")),
            _ => bail!("Pagina delle impostazioni non consentita."),
        };
        c.spawn().map_err(|e| anyhow!("Impossibile aprire le impostazioni: {e}"))?;
        Ok(json!(true))
    }

    pub(super) fn cmd_diagnostic_report(&self, a: &Value) -> Result<Value> {
        let p: DiagnosticReportArgs = args(a)?;
        let now = now_ms();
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
        if p.save {
            std::fs::create_dir_all(&self.paths.reports_dir)?;
            let path = self.paths.reports_dir.join(format!("Cobalto_diagnostica_{}.txt", report::fmt_ts(now, 0).replace([' ', ':'], "-")));
            std::fs::write(&path, &text)?;
            self.log.info("sistema", &format!("Rapporto di diagnostica salvato: {}", path.display()));
            return Ok(json!({ "text": text, "path": path }));
        }
        Ok(json!({ "text": text }))
    }

    pub(super) fn cmd_report(&self, a: &Value, export: bool) -> Result<Value> {
        let p: ReportArgs = args(a)?;
        let now = now_ms();
        let tz = p.tz_offset_min.unwrap_or(0);
        let remote = self.is_remote(a);
        let dev_id = p.device_id.as_deref().unwrap_or(&self.local.id).to_string();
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
        if export {
            std::fs::create_dir_all(&self.paths.reports_dir)?;
            let path = self.paths.reports_dir.join(&filename);
            std::fs::write(&path, &html)?;
            self.log.info("sistema", &format!("Rapporto salvato: {}", path.display()));
            return Ok(json!({ "path": path, "filename": filename }));
        }
        Ok(json!({ "html": html, "filename": filename }))
    }

    pub(super) fn cmd_oplog_list(&self, a: &Value) -> Result<Value> {
        let p: OplogListArgs = args(a)?;
        Ok(serde_json::to_value(self.log.list(p.limit.unwrap_or(300) as usize, p.kind.as_deref())?)?)
    }

    pub(super) fn cmd_scripts_list(&self) -> Result<Value> {
        Ok(json!([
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
        .collect::<Vec<_>>()))
    }

    pub(super) fn cmd_open_url(&self, a: &Value) -> Result<Value> {
        let p: OpenUrlArgs = args(a)?;
        let u = p.url.as_str();
        if !allowed_url(u) {
            bail!("Indirizzo non consentito: Cobalto apre solo siti ufficiali di produttori.");
        }
        open_in_browser(u)?;
        Ok(json!(true))
    }

    pub(super) fn cmd_restart_elevated(&self) -> Result<Value> {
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
}
