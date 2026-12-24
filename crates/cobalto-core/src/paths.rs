//! Percorsi dell'applicazione.
//!
//! **Modalità ibrida (eseguibile portatile).** Cobalto non va installato: al primo avvio crea da solo, accanto
//! all'eseguibile, la cartella `Cobalto-dati` con tutto ciò che serve (archivio, backup, esportazioni, report,
//! componenti opzionali). Cancellando quella cartella e l'eseguibile non resta nulla.
//!
//! Si usa invece la cartella dati dell'utente (`%LOCALAPPDATA%\Cobalto`) quando l'eseguibile sta in una cartella
//! di sistema (es. Program Files, perché installato) oppure la cartella accanto a lui non è scrivibile
//! (chiavetta protetta, cartella di sola lettura).

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// Nome della cartella creata accanto all'eseguibile.
pub const DATA_FOLDER: &str = "Cobalto-dati";

#[derive(Clone, Debug)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub db_file: PathBuf,
    pub log_file: PathBuf,
    pub scripts_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub exports_dir: PathBuf,
    pub reports_dir: PathBuf,
    /// Componenti opzionali estratti dall'eseguibile (PresentMon, sensori).
    pub tools_dir: PathBuf,
    /// `true` se i dati stanno accanto all'eseguibile (o in una cartella scelta esplicitamente).
    pub portable: bool,
}

impl Paths {
    /// Con `override_dir` (prove, sviluppo) tutto sta in quella cartella; altrimenti si sceglie da soli (vedi modulo).
    pub fn resolve(override_dir: Option<PathBuf>) -> Result<Paths> {
        let (data_dir, portable) = match override_dir {
            Some(d) => (d, true),
            None => match std::env::current_exe().ok().and_then(|e| portable_data_dir(&e, &system_roots())) {
                Some(d) => (d, true),
                None => (default_data_dir(), false),
            },
        };
        let reports_dir = if portable { data_dir.join("report") } else { documents_dir().map(|d| d.join("Cobalto").join("Report")).unwrap_or_else(|| data_dir.join("report")) };
        let p = Paths {
            db_file: data_dir.join("cobalto.sqlite3"),
            log_file: data_dir.join("operazioni.log"),
            scripts_dir: data_dir.join("scripts"),
            backups_dir: data_dir.join("backup"),
            exports_dir: data_dir.join("esportazioni"),
            tools_dir: data_dir.join("tools"),
            reports_dir,
            data_dir,
            portable,
        };
        for d in [&p.data_dir, &p.scripts_dir, &p.backups_dir, &p.exports_dir, &p.reports_dir, &p.tools_dir] {
            std::fs::create_dir_all(d).with_context(|| format!("impossibile creare la cartella {}", d.display()))?;
        }
        write_readme(&p.data_dir);
        Ok(p)
    }
}

const README: &str = "Cobalto - cartella dei dati\r\n\r\n\
Questa cartella è stata creata da Cobalto al primo avvio. Contiene l'archivio locale (cobalto.sqlite3), i backup per il \
ripristino, le esportazioni, i report e i componenti opzionali (PresentMon, sensori). Nulla esce da questo computer.\r\n\r\n\
Per rimuovere tutto: chiudi Cobalto e cancella questa cartella e il file Cobalto.exe.\r\n\
Attenzione: le impostazioni di Windows modificate con «Ottimizzazione» restano come le hai lasciate. Se vuoi annullarle, \
fallo PRIMA di cancellare la cartella, da Ottimizzazione -> Cronologia -> Ripristina.\r\n";

fn write_readme(dir: &Path) {
    let f = dir.join("LEGGIMI.txt");
    if !f.exists() {
        let _ = std::fs::write(f, README);
    }
}

/// Cartella dati accanto all'eseguibile, se l'eseguibile non sta in una cartella di sistema e la cartella è scrivibile.
/// Non crea nulla se rinuncia (tranne la cartella di prova, se già creata e poi non scrivibile).
pub fn portable_data_dir(exe: &Path, system_roots: &[PathBuf]) -> Option<PathBuf> {
    let dir = exe.parent()?;
    let d = norm(dir);
    if system_roots.iter().any(|r| {
        let r = norm(r);
        !r.is_empty() && (d == r || d.starts_with(&format!("{r}\\")))
    }) {
        return None;
    }
    let data = dir.join(DATA_FOLDER);
    std::fs::create_dir_all(&data).ok()?;
    let probe = data.join(".prova-scrittura");
    std::fs::write(&probe, b"ok").ok()?;
    let _ = std::fs::remove_file(&probe);
    Some(data)
}

fn norm(p: &Path) -> String {
    p.to_string_lossy().to_lowercase().replace('/', "\\").trim_end_matches('\\').to_string()
}

fn system_roots() -> Vec<PathBuf> {
    let mut v = Vec::new();
    for k in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "SystemRoot"] {
        if let Some(p) = env_path(k) {
            v.push(p);
        }
    }
    if let Some(l) = env_path("LOCALAPPDATA") {
        v.push(l.join("Programs"));
    }
    v
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn default_data_dir() -> PathBuf {
    if cfg!(windows) {
        env_path("LOCALAPPDATA").unwrap_or_else(std::env::temp_dir).join("Cobalto")
    } else if let Some(x) = env_path("XDG_DATA_HOME") {
        x.join("cobalto")
    } else if let Some(h) = env_path("HOME") {
        h.join(".local").join("share").join("cobalto")
    } else {
        std::env::temp_dir().join("cobalto")
    }
}

pub fn documents_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        env_path("USERPROFILE").map(|p| p.join("Documents"))
    } else {
        env_path("HOME").map(|p| p.join("Documents"))
    }
}

/// `System32`, letta da Windows e non dalle variabili d'ambiente.
pub fn system32() -> PathBuf {
    crate::winsys::system32().unwrap_or_else(|| windir().join("System32"))
}

/// Percorso completo di un programma di Windows. Con il solo nome Windows cercherebbe prima nella cartella di Cobalto,
/// dove chiunque potrebbe aver messo un file con lo stesso nome.
pub fn system_exe(name: &str) -> PathBuf {
    let root = windir().join(name);
    if name.eq_ignore_ascii_case("explorer.exe") {
        root
    } else {
        system32().join(name)
    }
}

/// Cartella temporanea dell'utente (`%TEMP%`).
pub fn user_temp() -> PathBuf {
    std::env::temp_dir()
}

#[cfg(test)]
thread_local! {
    /// Solo nei test: sostituisce `%LOCALAPPDATA%` per il thread corrente, senza toccare l'ambiente condiviso.
    pub static TEST_LOCAL_APP_DATA: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

pub fn local_app_data() -> Option<PathBuf> {
    #[cfg(test)]
    {
        if let Some(p) = TEST_LOCAL_APP_DATA.with(|c| c.borrow().clone()) {
            return Some(p);
        }
    }
    env_path("LOCALAPPDATA")
}

/// `%APPDATA%` (Roaming).
pub fn roaming_app_data() -> Option<PathBuf> {
    env_path("APPDATA")
}

pub fn program_data() -> Option<PathBuf> {
    crate::winsys::program_data().or_else(|| env_path("PROGRAMDATA"))
}

pub fn windir() -> PathBuf {
    crate::winsys::windir().or_else(|| env_path("SystemRoot")).or_else(|| env_path("WINDIR")).unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_folder_is_created_next_to_the_executable() {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("Cobalto.exe");
        let data = portable_data_dir(&exe, &[]).unwrap();
        assert_eq!(data, d.path().join(DATA_FOLDER));
        assert!(data.is_dir());
        assert!(!data.join(".prova-scrittura").exists(), "il file di prova va rimosso");
    }

    #[test]
    fn installed_in_a_system_folder_is_not_portable_and_leaves_nothing_behind() {
        let d = tempfile::tempdir().unwrap();
        let pf = d.path().join("Program Files");
        let app = pf.join("Cobalto");
        std::fs::create_dir_all(&app).unwrap();
        assert!(portable_data_dir(&app.join("Cobalto.exe"), std::slice::from_ref(&pf)).is_none());
        assert!(!app.join(DATA_FOLDER).exists());
        // una cartella con nome simile NON è una cartella di sistema
        let other = d.path().join("Program Files Extra");
        std::fs::create_dir_all(&other).unwrap();
        assert!(portable_data_dir(&other.join("Cobalto.exe"), &[pf]).is_some());
    }

    #[test]
    fn unwritable_location_falls_back() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("un-file");
        std::fs::write(&file, b"x").unwrap();
        // la «cartella» dell'eseguibile è in realtà un file: non si può creare nulla lì dentro
        assert!(portable_data_dir(&file.join("Cobalto.exe"), &[]).is_none());
    }

    #[test]
    fn first_run_creates_every_folder_and_a_plain_readme() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("nuova").join("Cobalto-dati");
        let p = Paths::resolve(Some(root.clone())).unwrap();
        for dir in [&p.data_dir, &p.scripts_dir, &p.backups_dir, &p.exports_dir, &p.reports_dir, &p.tools_dir] {
            assert!(dir.is_dir(), "{} manca", dir.display());
            assert!(dir.starts_with(&root), "tutto deve stare nella cartella dati");
        }
        let readme = std::fs::read_to_string(root.join("LEGGIMI.txt")).unwrap();
        assert!(readme.contains("cancella questa cartella"));
        // una seconda apertura non rovina nulla e non riscrive il LEGGIMI dell'utente
        std::fs::write(root.join("LEGGIMI.txt"), "mio").unwrap();
        Paths::resolve(Some(root.clone())).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("LEGGIMI.txt")).unwrap(), "mio");
    }
}
