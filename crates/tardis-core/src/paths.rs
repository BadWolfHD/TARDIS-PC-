//! Percorsi dell'applicazione. Tutto vive nella cartella dati dell'utente: nessuna scrittura
//! in Program Files né in cartelle di sistema.

use anyhow::{Context, Result};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub db_file: PathBuf,
    pub log_file: PathBuf,
    pub scripts_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub exports_dir: PathBuf,
    pub reports_dir: PathBuf,
}

impl Paths {
    pub fn resolve(override_dir: Option<PathBuf>) -> Result<Paths> {
        let data_dir = match override_dir {
            Some(d) => d,
            None => default_data_dir(),
        };
        let p = Paths {
            db_file: data_dir.join("tardis.sqlite3"),
            log_file: data_dir.join("operazioni.log"),
            scripts_dir: data_dir.join("scripts"),
            backups_dir: data_dir.join("backup"),
            exports_dir: data_dir.join("esportazioni"),
            reports_dir: documents_dir().map(|d| d.join("TARDIS PC").join("Report")).unwrap_or_else(|| data_dir.join("report")),
            data_dir,
        };
        for d in [&p.data_dir, &p.scripts_dir, &p.backups_dir, &p.exports_dir, &p.reports_dir] {
            std::fs::create_dir_all(d).with_context(|| format!("impossibile creare la cartella {}", d.display()))?;
        }
        Ok(p)
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn default_data_dir() -> PathBuf {
    if cfg!(windows) {
        env_path("LOCALAPPDATA").unwrap_or_else(std::env::temp_dir).join("TardisPC")
    } else if let Some(x) = env_path("XDG_DATA_HOME") {
        x.join("tardis-pc")
    } else if let Some(h) = env_path("HOME") {
        h.join(".local").join("share").join("tardis-pc")
    } else {
        std::env::temp_dir().join("tardis-pc")
    }
}

pub fn documents_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        env_path("USERPROFILE").map(|p| p.join("Documents"))
    } else {
        env_path("HOME").map(|p| p.join("Documents"))
    }
}

/// Cartella temporanea dell'utente (`%TEMP%`).
pub fn user_temp() -> PathBuf {
    std::env::temp_dir()
}

pub fn local_app_data() -> Option<PathBuf> {
    env_path("LOCALAPPDATA")
}

pub fn program_data() -> Option<PathBuf> {
    env_path("PROGRAMDATA")
}

pub fn windir() -> PathBuf {
    env_path("SystemRoot").or_else(|| env_path("WINDIR")).unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}
