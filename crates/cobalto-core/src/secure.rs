//! Cartella protetta per ciò che Cobalto esegue quando è amministratore.
//!
//! `Cobalto-dati` sta accanto all'eseguibile e di solito la può modificare qualunque programma dell'utente. Se da lì
//! partissero script e componenti con i diritti di amministratore, un programma malevolo potrebbe sostituirli un istante
//! prima dell'esecuzione e ottenere quei diritti. Da amministratore si usa quindi una cartella nuova a ogni avvio dentro
//! `ProgramData`, creata con permessi che escludono gli utenti normali.

use anyhow::{Context, Result};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PREFIX: &str = "Cobalto-protetto-";
const LOCK: &str = "in-uso.lock";
/// Una cartella senza segno d'uso si considera abbandonata solo dopo un po': un'altra copia potrebbe averla appena creata.
const GRACE: Duration = Duration::from_secs(120);

pub struct SecureDir {
    path: PathBuf,
    /// Tenuto aperto in esclusiva: finché c'è, le altre copie di Cobalto sanno che la cartella è in uso.
    lock: Option<File>,
}

impl SecureDir {
    /// Crea la cartella (solo su Windows e da amministratore) e toglie quelle lasciate dagli avvii precedenti.
    pub fn create() -> Result<SecureDir> {
        let base = crate::winsys::program_data().context("cartella ProgramData non trovata")?;
        remove_stale(&base, GRACE);
        let path = base.join(format!("{PREFIX}{}", uuid::Uuid::new_v4()));
        crate::winsys::create_admin_only_dir(&path).with_context(|| format!("impossibile creare la cartella protetta {}", path.display()))?;
        let lock = open_lock(&path.join(LOCK)).context("impossibile riservare la cartella protetta")?;
        for d in ["scripts", "tools"] {
            std::fs::create_dir(path.join(d))?;
        }
        Ok(SecureDir { path, lock: Some(lock) })
    }

    pub fn scripts_dir(&self) -> PathBuf {
        self.path.join("scripts")
    }

    pub fn tools_dir(&self) -> PathBuf {
        self.path.join("tools")
    }
}

impl Drop for SecureDir {
    fn drop(&mut self) {
        self.lock = None;
        // Se il componente dei sensori è ancora in chiusura qualcosa può restare: lo toglie il prossimo avvio.
        std::fs::remove_dir_all(&self.path).ok();
    }
}

fn open_lock(path: &Path) -> std::io::Result<File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(0);
    }
    o.open(path)
}

fn remove_stale(base: &Path, grace: Duration) {
    let Ok(rd) = std::fs::read_dir(base) else { return };
    for e in rd.flatten() {
        if !e.file_name().to_string_lossy().starts_with(PREFIX) || !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let dir = e.path();
        match std::fs::remove_file(dir.join(LOCK)) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|a| a >= grace).unwrap_or(false);
                if !old {
                    continue;
                }
            }
            Err(_) => continue, // in uso da un'altra copia di Cobalto
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_folders_are_removed_and_everything_else_is_kept() {
        let d = tempfile::tempdir().unwrap();
        let mk = |n: &str, lock: bool| {
            let p = d.path().join(n);
            std::fs::create_dir_all(p.join("tools")).unwrap();
            if lock {
                std::fs::write(p.join(LOCK), b"").unwrap();
            }
            p
        };
        let abandoned = mk("Cobalto-protetto-a", true);
        let just_created = mk("Cobalto-protetto-b", false);
        let other = mk("Altro", true);
        remove_stale(d.path(), Duration::from_secs(3600));
        assert!(!abandoned.exists());
        assert!(just_created.exists(), "potrebbe essere di una copia che si sta avviando");
        assert!(other.exists(), "non è di Cobalto");
        remove_stale(d.path(), Duration::ZERO);
        assert!(!just_created.exists());
    }

    /// In CI su Windows si è amministratori: la cartella si crea davvero e nei permessi ci sono solo SYSTEM e Administrators.
    #[cfg(windows)]
    #[test]
    fn admin_folder_excludes_normal_users() {
        if !crate::ps::is_elevated() {
            return;
        }
        let s = SecureDir::create().unwrap();
        let path = s.path.clone();
        assert!(crate::winsys::create_admin_only_dir(&path).is_err(), "una cartella già esistente va rifiutata");
        for p in [path.clone(), s.tools_dir()] {
            let out = std::process::Command::new(crate::paths::system_exe("icacls.exe")).arg(&p).arg("/save").arg(path.join("acl.txt")).output().unwrap();
            assert!(out.status.success(), "{out:?}");
            let raw = std::fs::read(path.join("acl.txt")).unwrap();
            let text = String::from_utf16_lossy(&raw.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>());
            let aces: Vec<&str> = text.split('(').skip(1).filter_map(|a| a.split(')').next()).collect();
            assert!(!aces.is_empty(), "{text}");
            assert!(aces.iter().all(|a| a.ends_with(";SY") || a.ends_with(";BA")), "{text}");
        }
        remove_stale(path.parent().unwrap(), Duration::ZERO);
        assert!(path.exists(), "una cartella in uso non si tocca");
        drop(s);
        assert!(!path.exists());
    }
}
