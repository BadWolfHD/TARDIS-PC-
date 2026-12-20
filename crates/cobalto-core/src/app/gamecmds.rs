//! Comandi «Impostazioni per questo PC»: piano, applicazione sui file del gioco, profilo NVIDIA e preferenza della scheda
//! video di Windows. Ogni modifica passa da conferma esplicita, backup, scrittura verificata e voce nella cronologia.

use super::*;
use crate::backup::BackupRecord;
use crate::gametune::{self, AllowedRoots, Goal, Locations};
use crate::nvidia;
use crate::nvtech;
use crate::tuning::DisplayInfo;
use std::fs;
use std::path::Path;

struct TuneCtx {
    g: GameProfile,
    env: deepclean::Env,
    loc: Locations,
    pc: gametune::Pc,
    goal: Goal,
    displays: Vec<DisplayInfo>,
    display_error: Option<String>,
    targets: gametune::Targets,
    plan: gametune::GamePlan,
}

fn exe_names_of(g: &GameProfile) -> Vec<String> {
    let mut v = nvidia::likely_game_exes(g);
    if v.is_empty() {
        let probe = GameProfile { process_names: nvidia::find_game_exes(&g.install_dir).iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect(), ..g.clone() };
        v = nvidia::likely_game_exes(&probe);
        v.truncate(8);
    }
    v
}

impl Core {
    fn tune_ctx(&self, a: &Value) -> Result<TuneCtx> {
        self.require_local(a)?;
        let id = s(a, "game_id")?;
        let g = self.game_profiles().into_iter().find(|g| g.id == id).ok_or_else(|| anyhow!("Gioco non trovato."))?;
        let env = self.clean_env();
        let goal = Goal::parse(a["goal"].as_str().unwrap_or("balanced")).ok_or_else(|| anyhow!("Obiettivo non riconosciuto."))?;
        let inv = self.inventory()?;
        let (displays, display_error) = if self.ps.available() && !cfg!(test) {
            match self.ps.run_json(&scripts::DISPLAYS, None, Duration::from_secs(60)) {
                Ok(v) => (tuning::parse_displays(&v), None),
                Err(e) => (vec![], Some(format!("{e:#}"))),
            }
        } else {
            (vec![], None)
        };
        let loc = Locations { local_app_data: env.local.clone(), steam_roots: games::steam_libraries(&Roots::from_env(self.volume_roots())) };
        let pc = gametune::pc_from(&inv, &displays, a["display"].as_str());
        let targets = gametune::recommend(&pc, goal);
        let plan = gametune::plan(&g, &loc, &pc, &targets);
        Ok(TuneCtx { g, env, loc, pc, goal, displays, display_error, targets, plan })
    }

    /// Backup (non ancora ripristinati) di questo gioco, dal più recente.
    pub(super) fn game_backups(&self, game_id: &str) -> Vec<Value> {
        self.backups
            .list(&self.local.id, 200)
            .unwrap_or_default()
            .into_iter()
            .filter(|b| b.restored_ms.is_none() && matches!(b.payload["kind"].as_str(), Some("game_files" | "nvidia_profile" | "gpu_pref")) && b.payload["game_id"].as_str() == Some(game_id))
            .map(|b| json!({ "id": b.id, "ts": b.ts, "kind": b.payload["kind"], "title": b.title, "rescue": b.payload["rescue"].as_bool().unwrap_or(false) }))
            .collect()
    }

    pub(super) fn cmd_gametune_plan(&self, a: &Value) -> Result<Value> {
        let c = self.tune_ctx(a)?;
        let usable = deepclean::is_safe_game_root(&c.g.install_dir, &c.env) && c.g.install_dir.is_dir();
        let running = self.game_running(&c.g);
        let sets = nvidia::settings(&c.pc, c.goal);
        // NVIDIA
        let tool = nvidia::verify_tool(&self.paths.tools_dir, self.npi_sha.lock().unwrap_or_else(|e| e.into_inner()).as_deref());
        let nv_reason: Option<String> = if !cfg!(windows) {
            Some("Disponibile solo su Windows.".into())
        } else if !nvidia::is_nvidia(&c.pc) {
            Some("Non risulta una scheda video NVIDIA su questo PC.".into())
        } else if !usable {
            Some("La cartella del gioco non è accettabile per Cobalto.".into())
        } else {
            tool.as_ref().err().map(|e| e.to_string())
        };
        let exes = if usable { exe_names_of(&c.g) } else { vec![] };
        // Preferenza della scheda video di Windows (utile solo con più schede, per esempio portatili con due GPU).
        let gp_paths: Vec<PathBuf> = if usable {
            let names: Vec<String> = c.g.process_names.iter().map(|n| n.to_lowercase()).collect();
            let all = nvidia::find_game_exes(&c.g.install_dir);
            let mut sel: Vec<PathBuf> = all.iter().filter(|p| p.file_name().map(|n| names.contains(&n.to_string_lossy().to_lowercase())).unwrap_or(false)).cloned().collect();
            if sel.is_empty() {
                let wanted = exe_names_of(&c.g);
                sel = all.into_iter().filter(|p| p.file_name().map(|n| wanted.iter().any(|w| w.eq_ignore_ascii_case(&n.to_string_lossy()))).unwrap_or(false)).collect();
            }
            sel.truncate(12);
            sel
        } else {
            vec![]
        };
        let gp_reason: Option<String> = if !cfg!(windows) {
            Some("Disponibile solo su Windows.".into())
        } else if c.pc.gpu_count < 2 {
            Some("Con una sola scheda video questa impostazione non ha nulla da scegliere: la salto.".into())
        } else if gp_paths.is_empty() {
            Some("Non ho trovato l'eseguibile del gioco nella sua cartella.".into())
        } else {
            None
        };
        let gp_items: Vec<Value> = if gp_reason.is_none() {
            let cur = nvidia::gpu_pref_get(&self.ps, &gp_paths).unwrap_or_default();
            gp_paths
                .iter()
                .map(|p| {
                    let v = cur.iter().find(|(e, _)| e == &p.to_string_lossy()).and_then(|x| x.1.clone());
                    let rel = p.strip_prefix(&c.g.install_dir).map(|r| r.to_string_lossy().to_string()).unwrap_or_else(|_| p.to_string_lossy().to_string());
                    json!({ "path": p, "rel": rel, "current": v.as_deref().and_then(nvidia::gpu_pref_of), "raw": v })
                })
                .collect()
        } else {
            vec![]
        };
        let history = self.game_backups(&c.g.id);
        let can_restore_all = history.iter().any(|h| h["rescue"] != json!(true));
        let gpus: Vec<Value> = self.inventory().map(|i| i.gpus.iter().map(|g| json!({ "name": g.name, "integrated": g.is_integrated })).collect()).unwrap_or_default();
        Ok(json!({
            "game": { "id": c.g.id, "name": c.g.name, "install_dir": c.g.install_dir, "launcher": c.g.launcher, "usable": usable },
            "running": running, "goal": c.goal, "pc": c.pc, "gpus": gpus,
            "displays": c.displays, "display_error": c.display_error,
            "targets": c.targets, "plan": c.plan,
            "nvidia": { "eligible": nv_reason.is_none(), "reason": nv_reason, "profile": nvidia::profile_name(&c.g.name), "exes": exes, "settings": sets, "is_admin": self.is_admin, "blocked": self.db.setting_get(&format!("nvblocked:{}", c.g.id)).ok().flatten().as_deref() == Some("1") },
            "gpu_pref": { "eligible": gp_reason.is_none(), "reason": gp_reason, "items": gp_items },
            "history": history,
            "can_restore_all": can_restore_all,
            "nv_tech": self.nv_tech_value(&c.g, usable, &c.pc, c.goal),
        }))
    }

    /// Tecnologie NVIDIA del gioco: cosa supporta la scheda, cosa c'è davvero nei file del gioco, cosa dicono gli elenchi ufficiali.
    fn nv_tech_value(&self, g: &GameProfile, usable: bool, pc: &gametune::Pc, goal: Goal) -> Value {
        let caps = nvtech::gpu_caps(&pc.gpu_name, &pc.gpu_vendor);
        let scan = if usable && caps.is_nvidia { nvtech::scan_game(Path::new(&g.install_dir)) } else { nvtech::Scan::default() };
        let versions = nvtech::read_versions(&self.ps, &scan.found);
        let listed = nvtech::listed_techs(&g.name);
        let cards = nvtech::techs(&nvtech::TechInput { caps: &caps, has_game: true, scan: &scan, versions: &versions, listed: &listed, goal, width: pc.width, height: pc.height, hz: pc.hz });
        json!({
            "caps": caps, "cards": cards,
            "scan": { "done": usable && caps.is_nvidia, "truncated": scan.truncated, "visited": scan.visited },
            "sources": { "reflex_url": nvtech::REFLEX_LIST_URL, "reflex_date": nvtech::REFLEX_LIST_DATE, "dlss_url": nvtech::DLSS_URL },
        })
    }

    /// Pagina NVIDIA: scheda, driver e cosa può fare, senza guardare un gioco in particolare.
    pub(super) fn cmd_nvidia_overview(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let inv = self.inventory()?;
        let pc = gametune::pc_from(&inv, &[], None);
        let caps = nvtech::gpu_caps(&pc.gpu_name, &pc.gpu_vendor);
        let gpu = inv.gpus.iter().find(|g| g.name == pc.gpu_name);
        let driver = gpu.map(|g| g.driver_version.clone()).filter(|v| !v.is_empty());
        let cards = nvtech::techs(&nvtech::TechInput { caps: &caps, has_game: false, scan: &nvtech::Scan::default(), versions: &Default::default(), listed: &[], goal: Goal::Balanced, width: pc.width, height: pc.height, hz: pc.hz });
        Ok(json!({
            "gpu": { "name": pc.gpu_name, "vendor": pc.gpu_vendor, "vram_gb": pc.vram_gb, "driver_version": driver, "driver_public": driver.as_deref().and_then(nvtech::driver_public_version), "driver_date_ms": gpu.and_then(|g| g.driver_date_ms) },
            "caps": caps, "cards": cards,
            "sources": { "reflex_url": nvtech::REFLEX_LIST_URL, "reflex_date": nvtech::REFLEX_LIST_DATE, "dlss_url": nvtech::DLSS_URL },
        }))
    }

    /// Cerca le librerie NVIDIA in tutti i giochi trovati (sola lettura, può richiedere qualche secondo).
    pub(super) fn cmd_nvidia_games(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let inv = self.inventory()?;
        let pc = gametune::pc_from(&inv, &[], None);
        let caps = nvtech::gpu_caps(&pc.gpu_name, &pc.gpu_vendor);
        let env = self.clean_env();
        let mut games = vec![];
        for g in self.game_profiles() {
            let usable = deepclean::is_safe_game_root(&g.install_dir, &env) && Path::new(&g.install_dir).is_dir();
            let scan = if usable { nvtech::scan_game(Path::new(&g.install_dir)) } else { nvtech::Scan::default() };
            let mut techs: Vec<&str> = scan.found.iter().map(|f| f.tech).collect();
            techs.sort();
            techs.dedup();
            let listed: Vec<&str> = nvtech::listed_techs(&g.name).iter().map(|l| l.tech).collect();
            games.push(json!({ "id": g.id, "name": g.name, "launcher": g.launcher, "scanned": usable, "truncated": scan.truncated, "found": techs, "listed": listed }));
        }
        Ok(json!({ "games": games, "nvidia": caps.is_nvidia }))
    }

    fn ids_arg(a: &Value, key: &str, max: usize) -> Result<Vec<String>> {
        let mut v: Vec<String> = a[key].as_array().map(|x| x.iter().filter_map(|i| i.as_str().map(String::from)).collect()).unwrap_or_default();
        v.sort();
        v.dedup();
        if v.is_empty() || v.len() > max {
            bail!("Seleziona almeno una voce.");
        }
        Ok(v)
    }

    pub(super) fn cmd_gametune_apply(&self, a: &Value) -> Result<Value> {
        if !flag(a, "confirmed") {
            bail!("Serve la conferma esplicita.");
        }
        let c = self.tune_ctx(a)?;
        if let Some(p) = self.game_running(&c.g) {
            bail!("Chiudi il gioco ({p}) prima di cambiare le sue impostazioni: lo riscriverebbe all'uscita e le modifiche andrebbero perse.");
        }
        let ids = Self::ids_arg(a, "ids", 200)?;
        let known: Vec<&str> = c.plan.files.iter().flat_map(|f| f.changes.iter().map(|x| x.id.as_str())).collect();
        if let Some(bad) = ids.iter().find(|i| !known.contains(&i.as_str())) {
            bail!("Modifica non riconosciuta: {bad}. Riapri la scheda e riprova.");
        }
        let allowed = AllowedRoots::new(&c.loc, &c.g);
        let prepared = gametune::prepare(&c.plan.files, &ids, &allowed)?;
        if prepared.is_empty() {
            bail!("Nessun file da modificare.");
        }
        let title = format!("Impostazioni video di {}", c.g.name);
        let rp = self.restore_point_if(a, &format!("prima di cambiare le impostazioni di {}", c.g.name))?;
        let files_json: Vec<Value> = prepared.iter().map(|p| json!({ "path": p.path, "adapter": p.adapter, "enc": p.enc.as_str(), "original": p.original, "written": p.updated, "keys": p.keys })).collect();
        let payload = json!({ "kind": "game_files", "game_id": c.g.id, "game_name": c.g.name, "install_dir": c.g.install_dir, "goal": c.goal, "files": files_json });
        // Il backup viene salvato PRIMA: se non riesce, non si scrive nulla.
        let backup_id = self.backups.create(&self.local.id, "game_tune", &title, &payload)?;
        let mut done: Vec<&gametune::Prepared> = Vec::new();
        for p in &prepared {
            if let Err(e) = gametune::write_verified(p) {
                for d in done.iter().rev() {
                    let _ = gametune::restore_file(&d.path, d.enc, &d.original, &d.updated, &allowed);
                }
                self.backups.discard(&backup_id);
                self.optimizer.record_external("game_tune", &title, "fallita", &format!("{e:#}"));
                return Err(e);
            }
            done.push(p);
        }
        let details: Vec<String> = prepared.iter().map(|p| format!("{}: {}", p.path.display(), p.keys.join(", "))).collect();
        self.optimizer.record_with_backup("game_tune", &title, "applicata", Some(&backup_id), &details.join(" | "));
        let files: Vec<Value> = prepared.iter().map(|p| json!({ "path": p.path, "adapter": p.adapter, "changed": p.keys.len() })).collect();
        Ok(json!({ "backup_id": backup_id, "files": files, "restore": rp }))
    }

    pub(super) fn cmd_nvidia_apply(&self, a: &Value) -> Result<Value> {
        if !cfg!(windows) {
            bail!("Disponibile solo su Windows.");
        }
        if !flag(a, "confirmed") || !flag(a, "third_party_ack") {
            bail!("Serve la conferma esplicita, compresa la presa d'atto che si usa uno strumento di terze parti.");
        }
        let c = self.tune_ctx(a)?;
        if !nvidia::is_nvidia(&c.pc) {
            bail!("Non risulta una scheda video NVIDIA su questo PC.");
        }
        if !(deepclean::is_safe_game_root(&c.g.install_dir, &c.env) && c.g.install_dir.is_dir()) {
            bail!("La cartella del gioco non è accettabile per Cobalto.");
        }
        if let Some(p) = self.game_running(&c.g) {
            bail!("Chiudi il gioco ({p}) prima di cambiare il profilo del driver.");
        }
        let exe = nvidia::verify_tool(&self.paths.tools_dir, self.npi_sha.lock().unwrap_or_else(|e| e.into_inner()).as_deref())?;
        let candidates = exe_names_of(&c.g);
        let exes = Self::ids_arg(a, "exes", 12)?;
        if let Some(bad) = exes.iter().find(|e| !candidates.iter().any(|c| c.eq_ignore_ascii_case(e))) {
            bail!("Eseguibile non riconosciuto per questo gioco: {bad}.");
        }
        let all = nvidia::settings(&c.pc, c.goal);
        let keys = Self::ids_arg(a, "keys", 8)?;
        let chosen: Vec<&nvidia::NvSetting> = keys.iter().map(|k| all.iter().find(|x| x.key == k).ok_or_else(|| anyhow!("Impostazione non riconosciuta: {k}"))).collect::<Result<_>>()?;
        let st: Vec<(u32, &str, u32)> = chosen.iter().map(|x| (x.id, x.name, x.value)).collect();
        let profile = nvidia::profile_name(&c.g.name);
        let title = format!("Profilo NVIDIA per {}", c.g.name);
        let rp = self.restore_point_if(a, &format!("prima di creare il profilo NVIDIA per {}", c.g.name))?;
        let work = self.paths.backups_dir.join("nvidia");
        let stamp = now_ms();
        // 1) backup dei profili personalizzati attuali (il driver non viene modificato).
        let snap = nvidia::snapshot(&self.ps, &exe, &work, stamp, &profile)?;
        let payload = json!({ "kind": "nvidia_profile", "game_id": c.g.id, "game_name": c.g.name, "profile": profile, "previous": snap.previous, "backup_nip": snap.nip_path, "exes": exes, "keys": keys });
        let backup_id = self.backups.create(&self.local.id, "nvidia_profile", &title, &payload)?;
        // 2) applicazione e verifica.
        match nvidia::apply(&self.ps, &exe, &work, stamp, &profile, &exes, &st) {
            Ok(o) => {
                if !o.present {
                    self.backups.discard(&backup_id);
                }
                // Si ricorda l'esito (solo in locale) per avvisare la volta dopo e non far ripetere inutilmente le richieste di Windows.
                let _ = self.db.setting_set(&format!("nvblocked:{}", c.g.id), if !o.applied && !o.present { "1" } else { "0" });
                self.optimizer.record_with_backup("nvidia_profile", &title, if o.applied { "applicata" } else { "non applicata" }, if o.present { Some(backup_id.as_str()) } else { None }, &o.message);
                Ok(json!({ "applied": o.applied, "message": o.message, "profile": o.profile, "backup_id": if o.present { Some(backup_id) } else { None }, "backup_nip": snap.nip_path, "restore": rp }))
            }
            Err(e) => {
                let msg = format!("{e:#}");
                if msg.contains("annullato") {
                    self.backups.discard(&backup_id);
                } else {
                    self.optimizer.record_with_backup("nvidia_profile", &title, "fallita", Some(&backup_id), &msg);
                }
                Err(e)
            }
        }
    }

    pub(super) fn cmd_gpu_pref_apply(&self, a: &Value) -> Result<Value> {
        if !cfg!(windows) {
            bail!("Disponibile solo su Windows.");
        }
        if !flag(a, "confirmed") {
            bail!("Serve la conferma esplicita.");
        }
        let c = self.tune_ctx(a)?;
        if c.pc.gpu_count < 2 {
            bail!("Con una sola scheda video non c'è nulla da scegliere.");
        }
        if !(deepclean::is_safe_game_root(&c.g.install_dir, &c.env) && c.g.install_dir.is_dir()) {
            bail!("La cartella del gioco non è accettabile per Cobalto.");
        }
        let exes = Self::ids_arg(a, "exes", 12)?;
        let paths: Vec<PathBuf> = exes.iter().map(PathBuf::from).collect();
        for p in &paths {
            nvidia::validate_game_exe(p, &c.g.install_dir)?;
        }
        let before = nvidia::gpu_pref_get(&self.ps, &paths)?;
        let title = format!("Scheda video ad alte prestazioni per {}", c.g.name);
        let items: Vec<Value> = before.iter().map(|(e, v)| json!({ "exe": e, "previous": v })).collect();
        let backup_id = self.backups.create(&self.local.id, "gpu_pref", &title, &json!({ "kind": "gpu_pref", "game_id": c.g.id, "game_name": c.g.name, "items": items }))?;
        for (exe, prev) in &before {
            let data = nvidia::merge_gpu_pref(prev.as_deref(), 2);
            if let Err(e) = nvidia::gpu_pref_set(&self.ps, Path::new(exe), &data) {
                self.rollback_gpu_pref(&before);
                self.backups.discard(&backup_id);
                self.optimizer.record_external("gpu_pref", &title, "fallita", &format!("{e:#}"));
                return Err(e);
            }
        }
        let after = nvidia::gpu_pref_get(&self.ps, &paths)?;
        let ok = after.iter().all(|(_, v)| v.as_deref().and_then(nvidia::gpu_pref_of) == Some(2));
        if !ok {
            self.rollback_gpu_pref(&before);
            self.backups.discard(&backup_id);
            self.optimizer.record_external("gpu_pref", &title, "fallita", "Windows non conserva il valore scritto");
            bail!("Windows non conserva la preferenza scritta: ho rimesso i valori precedenti.");
        }
        self.optimizer.record_with_backup("gpu_pref", &title, "applicata", Some(&backup_id), &exes.join(", "));
        Ok(json!({ "backup_id": backup_id, "count": paths.len() }))
    }

    fn rollback_gpu_pref(&self, before: &[(String, Option<String>)]) {
        for (e, v) in before {
            let _ = match v {
                Some(d) => nvidia::gpu_pref_set(&self.ps, Path::new(e), d),
                None => nvidia::gpu_pref_remove(&self.ps, Path::new(e)),
            };
        }
    }

    /// Riporta il gioco **com'era prima di Cobalto**: annulla, dal più recente al più vecchio, tutte le modifiche ancora attive
    /// (file, preferenza della scheda video, profilo NVIDIA). Per i file scrive una sola volta il contenuto più vecchio salvato.
    /// Se un file è stato cambiato dopo Cobalto (dal gioco o da te), prima ne salva una copia di sicurezza ripristinabile.
    pub(super) fn cmd_gametune_restore_all(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        if !flag(a, "confirmed") {
            bail!("Serve la conferma esplicita.");
        }
        let game_id = s(a, "game_id")?;
        let g = self.game_profiles().into_iter().find(|g| g.id == game_id).ok_or_else(|| anyhow!("Gioco non trovato."))?;
        if let Some(p) = self.game_running(&g) {
            bail!("Chiudi il gioco ({p}) prima di ripristinarlo: lo riscriverebbe all'uscita.");
        }
        // Dal più recente al più vecchio; le copie di sicurezza non fanno parte del «com'era prima».
        let active: Vec<BackupRecord> = self
            .backups
            .list(&self.local.id, 500)?
            .into_iter()
            .filter(|b| b.restored_ms.is_none() && matches!(b.payload["kind"].as_str(), Some("game_files" | "nvidia_profile" | "gpu_pref")) && b.payload["game_id"].as_str() == Some(game_id) && b.payload["rescue"].as_bool() != Some(true))
            .collect();
        if active.is_empty() {
            bail!("Non ci sono modifiche di Cobalto da annullare per questo gioco.");
        }
        let mut steps: Vec<Value> = Vec::new();
        let mut restored = 0usize;
        let mut rescue_id: Option<String> = None;

        // ── File del gioco ──
        let file_backups: Vec<&BackupRecord> = active.iter().filter(|b| b.payload["kind"] == "game_files").collect();
        if !file_backups.is_empty() {
            let env = self.clean_env();
            let loc = Locations { local_app_data: env.local.clone(), steam_roots: games::steam_libraries(&Roots::from_env(self.volume_roots())) };
            let allowed = AllowedRoots::new(&loc, &g);
            let jobs = restore_jobs(&file_backups);
            let res: Result<()> = (|| {
                // 1) copia di sicurezza di ciò che è cambiato dopo Cobalto (prima di scrivere qualsiasi cosa).
                let mut rescue_files: Vec<Value> = Vec::new();
                for j in &jobs {
                    if let Some((cur, cur_enc)) = fs::read(&j.path).ok().and_then(|b| gametune::decode(&b).ok()) {
                        if cur != j.written && cur != j.original {
                            rescue_files.push(json!({ "path": j.path, "adapter": "rescue", "enc": cur_enc.as_str(), "original": cur, "written": j.original, "keys": [] }));
                        }
                    }
                }
                if !rescue_files.is_empty() {
                    let title = format!("Copia di sicurezza prima del ripristino di {}", g.name);
                    let payload = json!({ "kind": "game_files", "game_id": g.id, "game_name": g.name, "install_dir": g.install_dir, "rescue": true, "files": rescue_files });
                    let id = self.backups.create(&self.local.id, "game_tune_rescue", &title, &payload)?;
                    self.optimizer.record_with_backup("game_tune_rescue", &title, "applicata", Some(&id), "Versione dei file cambiata dopo Cobalto, salvata prima del ripristino.");
                    rescue_id = Some(id);
                }
                // 2) un solo ripristino per file, con il contenuto più vecchio salvato.
                for j in &jobs {
                    gametune::restore_file(&j.path, j.enc, &j.original, &j.written, &allowed)?;
                }
                Ok(())
            })();
            match res {
                Ok(()) => {
                    for b in &file_backups {
                        self.backups.mark_restored(&b.id)?;
                        self.optimizer.record_with_backup(&b.action_id, &b.title, "ripristinata", Some(&b.id), "Ripristino completo del gioco.");
                        restored += 1;
                    }
                    let msg = if rescue_id.is_some() { "File riportati com'erano prima di Cobalto. Le versioni che avevi dopo Cobalto sono salvate: puoi rimetterle da «Annulla le modifiche»." } else { "File riportati com'erano prima di Cobalto." };
                    steps.push(json!({ "what": "files", "ok": true, "message": msg }));
                }
                Err(e) => steps.push(json!({ "what": "files", "ok": false, "message": format!("{e:#}") })),
            }
        }

        // ── Preferenza della scheda video di Windows (dal più recente al più vecchio) ──
        let gp: Vec<&BackupRecord> = active.iter().filter(|b| b.payload["kind"] == "gpu_pref").collect();
        if !gp.is_empty() {
            let mut ok = true;
            let mut msg = String::from("Preferenza della scheda video riportata com'era.");
            for b in &gp {
                match self.restore_game_backup(b) {
                    Ok(_) => restored += 1,
                    Err(e) => {
                        ok = false;
                        msg = format!("{e:#}");
                        break;
                    }
                }
            }
            steps.push(json!({ "what": "gpu_pref", "ok": ok, "message": msg }));
        }

        // ── Profilo NVIDIA: basta il backup più vecchio di ogni profilo (contiene lo stato prima di Cobalto) ──
        let nv: Vec<&BackupRecord> = active.iter().filter(|b| b.payload["kind"] == "nvidia_profile").collect();
        if !nv.is_empty() {
            let mut ok = true;
            let mut msg = String::from("Profilo NVIDIA riportato com'era prima di Cobalto.");
            for idx in oldest_per_profile(&nv) {
                let name = nv[idx].payload["profile"].as_str().unwrap_or("").to_string();
                match self.restore_game_backup(nv[idx]) {
                    Ok(Some(v)) => {
                        restored += 1;
                        if let Some(m) = v["message"].as_str() {
                            msg = m.to_string();
                        }
                        // Gli altri backup dello stesso profilo sono superati dal ripristino del più vecchio.
                        for b in nv.iter().filter(|b| b.id != nv[idx].id && b.payload["profile"].as_str() == Some(name.as_str())) {
                            self.backups.mark_restored(&b.id)?;
                            self.optimizer.record_with_backup(&b.action_id, &b.title, "ripristinata", Some(&b.id), "Incluso nel ripristino completo del gioco.");
                            restored += 1;
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        ok = false;
                        msg = format!("{e:#}");
                    }
                }
            }
            steps.push(json!({ "what": "nvidia", "ok": ok, "message": msg }));
        }

        let all_ok = steps.iter().all(|x| x["ok"] == json!(true));
        Ok(json!({ "ok": all_ok, "steps": steps, "restored": restored, "rescue_backup_id": rescue_id }))
    }

    /// Ripristino dei backup di questa funzione. `None` se il backup non è di questo tipo (lo gestisce l'ottimizzatore).
    pub(super) fn restore_game_backup(&self, b: &BackupRecord) -> Result<Option<Value>> {
        let kind = b.payload["kind"].as_str().unwrap_or("");
        if !matches!(kind, "game_files" | "nvidia_profile" | "gpu_pref") {
            return Ok(None);
        }
        if b.device_id != self.local.id {
            bail!("Il backup appartiene a un altro PC.");
        }
        if b.restored_ms.is_some() {
            bail!("Questo backup è già stato ripristinato.");
        }
        let p = &b.payload;
        let game = self.game_profiles().into_iter().find(|g| Some(g.id.as_str()) == p["game_id"].as_str());
        let mut note = String::new();
        match kind {
            "game_files" => {
                if let Some(g) = &game {
                    if let Some(proc) = self.game_running(g) {
                        bail!("Chiudi il gioco ({proc}) prima di ripristinare i suoi file.");
                    }
                }
                let env = self.clean_env();
                let loc = Locations { local_app_data: env.local.clone(), steam_roots: games::steam_libraries(&Roots::from_env(self.volume_roots())) };
                let install = game.as_ref().map(|g| g.install_dir.clone()).unwrap_or_else(|| PathBuf::from(p["install_dir"].as_str().unwrap_or("")));
                let allowed = AllowedRoots { roots: { let mut r = vec![install]; r.extend(loc.local_app_data.clone()); r.extend(loc.steam_roots.iter().map(|x| x.join("userdata"))); r } };
                let mut modified = Vec::new();
                for f in p["files"].as_array().ok_or_else(|| anyhow!("Backup non valido."))? {
                    let enc = gametune::Enc::parse(f["enc"].as_str().unwrap_or("")).ok_or_else(|| anyhow!("Backup non valido."))?;
                    let path = PathBuf::from(f["path"].as_str().unwrap_or(""));
                    if gametune::restore_file(&path, enc, f["original"].as_str().unwrap_or(""), f["written"].as_str().unwrap_or(""), &allowed)? {
                        modified.push(path.to_string_lossy().to_string());
                    }
                }
                if !modified.is_empty() {
                    note = format!("Attenzione: dopo le modifiche di Cobalto questi file erano cambiati (di solito il gioco li riscrive): {}. Sono stati riportati comunque allo stato salvato.", modified.join(", "));
                }
            }
            "nvidia_profile" => {
                let exe = nvidia::verify_tool(&self.paths.tools_dir, self.npi_sha.lock().unwrap_or_else(|e| e.into_inner()).as_deref())?;
                let profile = p["profile"].as_str().unwrap_or("");
                let prev: Option<nvidia::NipProfile> = serde_json::from_value(p["previous"].clone()).ok().flatten();
                note = nvidia::restore(&self.ps, &exe, &self.paths.backups_dir.join("nvidia"), now_ms(), profile, prev.as_ref())?;
            }
            _ => {
                for i in p["items"].as_array().ok_or_else(|| anyhow!("Backup non valido."))? {
                    let exe = PathBuf::from(i["exe"].as_str().unwrap_or(""));
                    match i["previous"].as_str() {
                        Some(d) => nvidia::gpu_pref_set(&self.ps, &exe, d)?,
                        None => nvidia::gpu_pref_remove(&self.ps, &exe)?,
                    }
                }
            }
        }
        self.backups.mark_restored(&b.id)?;
        self.optimizer.record_with_backup(&b.action_id, &b.title, "ripristinata", Some(&b.id), &note);
        Ok(Some(json!({ "ok": true, "action_id": b.action_id, "title": b.title, "message": if note.is_empty() { "Stato precedente ripristinato.".to_string() } else { note }, "backup_id": b.id })))
    }
}

/// Un file da riportare indietro: contenuto più vecchio salvato (`original`) e ultimo contenuto scritto da Cobalto (`written`).
struct RestoreJob {
    path: PathBuf,
    enc: gametune::Enc,
    original: String,
    written: String,
}

/// Unisce i backup dei file (dal più recente al più vecchio): per ogni percorso vale il contenuto più vecchio, confrontato con l'ultimo scritto.
fn restore_jobs(backups_newest_first: &[&BackupRecord]) -> Vec<RestoreJob> {
    let mut jobs: Vec<RestoreJob> = Vec::new();
    for b in backups_newest_first {
        for f in b.payload["files"].as_array().into_iter().flatten() {
            let (Some(path), Some(enc), Some(orig), Some(written)) = (f["path"].as_str(), gametune::Enc::parse(f["enc"].as_str().unwrap_or("")), f["original"].as_str(), f["written"].as_str()) else { continue };
            let path = PathBuf::from(path);
            match jobs.iter_mut().find(|j| j.path == path) {
                Some(j) => {
                    j.enc = enc;
                    j.original = orig.to_string();
                }
                None => jobs.push(RestoreJob { path, enc, original: orig.to_string(), written: written.to_string() }),
            }
        }
    }
    jobs
}

/// Indici (nell'elenco dal più recente) del backup più vecchio di ciascun profilo NVIDIA.
fn oldest_per_profile(backups_newest_first: &[&BackupRecord]) -> Vec<usize> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for (i, b) in backups_newest_first.iter().enumerate() {
        let name = b.payload["profile"].as_str().unwrap_or("").to_string();
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(e) => e.1 = i,
            None => out.push((name, i)),
        }
    }
    out.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, payload: Value) -> BackupRecord {
        BackupRecord { id: id.into(), device_id: "d".into(), ts: 0, action_id: "a".into(), title: "t".into(), payload, restored_ms: None }
    }

    #[test]
    fn restore_jobs_keep_the_oldest_original_and_the_latest_written_per_file() {
        let newest = rec("n", json!({ "files": [{ "path": "/g/a.ini", "enc": "utf8", "original": "B", "written": "C" }, { "path": "/g/b.ini", "enc": "utf8", "original": "x1", "written": "x2" }] }));
        let oldest = rec("o", json!({ "files": [{ "path": "/g/a.ini", "enc": "utf16le", "original": "A", "written": "B" }] }));
        let jobs = restore_jobs(&[&newest, &oldest]);
        assert_eq!(jobs.len(), 2);
        let a = jobs.iter().find(|j| j.path == PathBuf::from("/g/a.ini")).unwrap();
        assert_eq!((a.original.as_str(), a.written.as_str(), a.enc.as_str()), ("A", "C", "utf16le"));
        let b = jobs.iter().find(|j| j.path == PathBuf::from("/g/b.ini")).unwrap();
        assert_eq!((b.original.as_str(), b.written.as_str()), ("x1", "x2"));
    }

    #[test]
    fn only_the_oldest_nvidia_backup_of_each_profile_is_replayed() {
        let b1 = rec("1", json!({ "profile": "Cobalto - A" }));
        let b2 = rec("2", json!({ "profile": "Cobalto - B" }));
        let b3 = rec("3", json!({ "profile": "Cobalto - A" }));
        assert_eq!(oldest_per_profile(&[&b1, &b2, &b3]), vec![2, 1]);
    }
}
