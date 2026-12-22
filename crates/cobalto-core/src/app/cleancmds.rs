//! Pulizia profonda e giochi inseriti dall'utente.

use super::*;

#[derive(Deserialize)]
struct CleanScanArgs {
    #[serde(default)]
    cached: bool,
}

#[derive(Deserialize)]
struct CleanRunArgs {
    #[serde(default)]
    confirmed: bool,
    #[serde(default)]
    restore_point: bool,
    #[serde(default)]
    ids: Vec<String>,
}

#[derive(Deserialize)]
struct UserGameAddArgs {
    name: String,
    folder: String,
}

#[derive(Deserialize)]
struct UserGameRemoveArgs {
    id: String,
}

#[derive(Deserialize)]
struct CleanGameScanArgs {
    game_id: String,
}

#[derive(Deserialize)]
struct CleanGameRunArgs {
    game_id: String,
    #[serde(default)]
    confirmed: bool,
    #[serde(default)]
    ids: Vec<String>,
}

impl Core {
    pub(super) fn cmd_clean_scan(&self, a: &Value) -> Result<Value> {
        let p: CleanScanArgs = args(a)?;
        let now = now_ms();
        self.require_local(a)?;
        if p.cached {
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

    pub(super) fn cmd_clean_run(&self, a: &Value) -> Result<Value> {
        let p: CleanRunArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("Serve la conferma esplicita.");
        }
        let ids = Self::clean_ids(p.ids)?;
        let env = self.clean_env();
        let items = deepclean::catalog(&env);
        let rp = self.restore_point_if(p.restore_point, "prima di una pulizia profonda")?;
        let mut out = self.run_clean(&env, &items, &ids, "Pulizia profonda")?;
        out["restore"] = serde_json::to_value(rp)?;
        Ok(out)
    }

    pub(super) fn cmd_clean_games_list(&self, a: &Value) -> Result<Value> {
        self.require_local(a)?;
        let env = self.clean_env();
        let list: Vec<Value> = self
            .game_profiles()
            .iter()
            .map(|g| json!({ "id": g.id, "name": g.name, "install_dir": g.install_dir, "launcher": g.launcher, "custom": g.custom, "usable": deepclean::is_safe_game_root(&g.install_dir, &env) && g.install_dir.is_dir(), "running": self.game_running(g).is_some(), "tuned": self.game_backups(&g.id).iter().any(|h| h["rescue"] != json!(true)) }))
            .collect();
        Ok(json!(list))
    }

    pub(super) fn cmd_user_game_add(&self, a: &Value) -> Result<Value> {
        let p: UserGameAddArgs = args(a)?;
        self.require_local(a)?;
        let name: String = p.name.as_str().trim().chars().filter(|c| !c.is_control()).collect();
        if name.is_empty() || name.chars().count() > 60 {
            bail!("Il nome del gioco deve avere da 1 a 60 caratteri.");
        }
        let folder = p.folder.as_str().trim().trim_matches('"').to_string();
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

    pub(super) fn cmd_user_game_remove(&self, a: &Value) -> Result<Value> {
        let p: UserGameRemoveArgs = args(a)?;
        self.require_local(a)?;
        let id = p.id.as_str();
        let mut list = self.user_games();
        let before = list.len();
        list.retain(|g| g.id != id);
        if list.len() == before {
            bail!("Gioco non trovato tra quelli inseriti da te.");
        }
        self.save_user_games(&list)?;
        Ok(json!(true))
    }

    pub(super) fn cmd_clean_game_scan(&self, a: &Value) -> Result<Value> {
        let p: CleanGameScanArgs = args(a)?;
        self.require_local(a)?;
        let id = p.game_id.as_str();
        let g = self.game_profiles().into_iter().find(|g| g.id == id).ok_or_else(|| anyhow!("Gioco non trovato."))?;
        let env = self.clean_env();
        let items = deepclean::game_items(&env, &g);
        if items.is_empty() {
            bail!("La cartella del gioco non esiste o non è accettabile per la pulizia.");
        }
        let entries = deepclean::scan(&env, &items, &self.ps);
        Ok(json!({ "game": { "id": g.id, "name": g.name, "install_dir": g.install_dir }, "entries": entries, "running": self.game_running(&g) }))
    }

    pub(super) fn cmd_clean_game_run(&self, a: &Value) -> Result<Value> {
        let p: CleanGameRunArgs = args(a)?;
        self.require_local(a)?;
        if !p.confirmed {
            bail!("Serve la conferma esplicita.");
        }
        let id = p.game_id.as_str();
        let g = self.game_profiles().into_iter().find(|g| g.id == id).ok_or_else(|| anyhow!("Gioco non trovato."))?;
        if let Some(p) = self.game_running(&g) {
            bail!("Chiudi il gioco ({p}) prima di pulire: i file in uso non si possono eliminare e i log servono ancora.");
        }
        let ids = Self::clean_ids(p.ids)?;
        let env = self.clean_env();
        let items = deepclean::game_items(&env, &g);
        self.run_clean(&env, &items, &ids, &format!("Pulizia di {}", g.name))
    }
}
