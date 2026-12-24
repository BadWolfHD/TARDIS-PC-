//! Comandi «Fai spazio»: ricerca di download grandi e file doppi, programmi pesanti, pesi nascosti e spostamento nel Cestino.

use super::*;
use crate::tidy;

#[derive(Deserialize)]
struct TidyTrashArgs {
    #[serde(default)]
    confirmed: bool,
    #[serde(default)]
    ids: Vec<String>,
}

impl Core {
    pub(super) fn cmd_tidy_scan(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let roots = tidy::Roots::from_env();
        if roots.big.is_empty() && roots.dup.is_empty() {
            bail!("Non trovo le cartelle personali (Download, Documenti, Scrivania…) da controllare.");
        }
        self.log.info("sistema", "Ricerca di file grandi e doppioni nelle cartelle personali (sola lettura)");
        let (scan, reg) = tidy::scan(&roots, Duration::from_secs(75));
        self.st().tidy = Some(reg);
        Ok(serde_json::to_value(scan)?)
    }

    /// Programmi pesanti e pesi nascosti: richiedono Windows (registro e file di sistema).
    pub(super) fn cmd_tidy_extras(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let apps = if self.ps.available() {
            match lists::list_apps(&self.ps) {
                Ok(v) => Some(tidy::heavy_apps(&v, 300.0, 15)),
                Err(e) => {
                    self.log.info("sistema", &format!("Elenco programmi non letto: {e:#}"));
                    None
                }
            }
        } else {
            None
        };
        let drive = std::env::var_os("SystemDrive").filter(|v| !v.is_empty()).map(|d| PathBuf::from(format!("{}\\", d.to_string_lossy().trim_end_matches('\\')))).filter(|_| cfg!(windows));
        let laptop = self.st().inv.as_ref().and_then(|i| i.power.has_battery);
        let hidden = drive.map(|d| tidy::hidden_weights(&d, laptop, Duration::from_secs(20))).unwrap_or_default();
        Ok(json!({ "apps": apps, "apps_available": apps.is_some(), "hidden": hidden }))
    }

    pub(super) fn cmd_tidy_trash(&self, a: &Value) -> Result<Value> {
        let p: TidyTrashArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("Serve la conferma esplicita.");
        }
        let ids = Self::ids_arg(&p.ids, 300)?;
        let plan = {
            let st = self.st();
            let reg = st.tidy.as_ref().ok_or_else(|| anyhow!("Prima fai la ricerca."))?;
            tidy::plan_trash(reg, &ids).map_err(|e| anyhow!(e))?
        };
        if !self.ps.available() {
            bail!("Lo spostamento nel Cestino è disponibile solo su Windows.");
        }
        let paths: Vec<String> = plan.iter().map(|p| p.path.to_string_lossy().to_string()).collect();
        let v = self.ps.run_json(&scripts::ACT_TRASH, Some(&json!({ "paths": paths })), Duration::from_secs(600))?;
        let results = v["results"].as_array().cloned().unwrap_or_default();
        let (mut moved, mut bytes, mut failed) = (0usize, 0u64, Vec::new());
        let mut done_ids = Vec::new();
        for p in &plan {
            let path = p.path.to_string_lossy();
            let r = results.iter().find(|r| r["path"].as_str() == Some(path.as_ref()));
            let name = p.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if r.map(|r| r["ok"] == json!(true)).unwrap_or(false) {
                moved += 1;
                bytes += p.size;
                done_ids.push(p.id.clone());
            } else {
                let why = r.and_then(|r| r["error"].as_str()).unwrap_or("Windows non ha risposto per questo file.").to_string();
                failed.push(json!({ "name": name, "error": why }));
            }
        }
        {
            let mut st = self.st();
            if let Some(reg) = st.tidy.as_mut() {
                for id in &done_ids {
                    reg.items.remove(id);
                }
            }
        }
        // Nel registro restano solo numero e peso, non i percorsi.
        self.log.info("azione", &format!("«Fai spazio»: {moved} file spostati nel Cestino ({} byte), {} non spostati", bytes, failed.len()));
        Ok(json!({
            "moved": moved, "moved_bytes": bytes, "failed": failed,
            "note": "I file sono nel Cestino: lo spazio si libera davvero quando lo svuoti. Se ti sei sbagliato, li ripristini da lì.",
        }))
    }
}
