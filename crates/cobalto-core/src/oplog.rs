//! Registro delle operazioni: ogni azione che modifica il sistema e ogni comando di
//! sistema eseguito viene registrato (database + file di testo leggibile dall'utente).

use crate::db::{now_ms, Db};
use anyhow::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LogEntry {
    pub id: i64,
    pub ts: i64,
    pub level: String,
    pub kind: String,
    pub message: String,
    pub details: String,
}

pub struct OpLog {
    db: Arc<Db>,
    /// Il file leggibile dall'utente. Il lucchetto evita che due scritture si intreccino con la rotazione.
    file: Mutex<PathBuf>,
}

/// Oltre questa dimensione il file diventa `operazioni.vecchio.log` (uno solo, il precedente si perde) e se ne apre uno nuovo.
const MAX_FILE: u64 = 5 * 1024 * 1024;

impl OpLog {
    pub fn new(db: Arc<Db>, file: PathBuf) -> OpLog {
        OpLog { db, file: Mutex::new(file) }
    }

    pub fn record(&self, level: &str, kind: &str, message: &str, details: &str) {
        let ts = now_ms();
        let stored = self.db.with(|c| {
            c.execute("INSERT INTO op_log(ts,level,kind,message,details) VALUES(?1,?2,?3,?4,?5)", params![ts, level, kind, message, details])?;
            // Conserva al massimo ~20.000 righe.
            c.execute("DELETE FROM op_log WHERE id < (SELECT COALESCE(MAX(id),0) - 20000 FROM op_log)", [])?;
            Ok(())
        });
        let file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        rotate(&file, MAX_FILE);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&*file) {
            if let Err(e) = stored {
                let _ = writeln!(f, "{ts}\terror\tsistema\tRegistro non salvato nell'archivio\t{e:#}");
            }
            let _ = writeln!(f, "{ts}\t{level}\t{kind}\t{message}\t{}", details.replace('\n', " ⏎ "));
        }
    }

    /// Per i salvataggi accessori: un errore non ferma il lavoro in corso ma lascia una traccia nel registro.
    pub fn warn_if_err<T>(&self, what: &str, r: Result<T>) {
        if let Err(e) = r {
            self.record("warn", "sistema", what, &format!("{e:#}"));
        }
    }

    pub fn info(&self, kind: &str, message: &str) {
        self.record("info", kind, message, "");
    }
    pub fn warn(&self, kind: &str, message: &str) {
        self.record("warn", kind, message, "");
    }
    pub fn error(&self, kind: &str, message: &str, details: &str) {
        self.record("error", kind, message, details);
    }

    /// `kind`: "comando" | "azione" | "sistema" | ... (None = tutti).
    pub fn list(&self, limit: usize, kind: Option<&str>) -> Result<Vec<LogEntry>> {
        self.db.with(|c| {
            let map = |r: &rusqlite::Row| -> rusqlite::Result<LogEntry> { Ok(LogEntry { id: r.get(0)?, ts: r.get(1)?, level: r.get(2)?, kind: r.get(3)?, message: r.get(4)?, details: r.get(5)? }) };
            let lim = limit.clamp(1, 2000) as i64;
            let out: Vec<LogEntry> = match kind {
                Some(k) => {
                    let mut st = c.prepare("SELECT id,ts,level,kind,message,details FROM op_log WHERE kind=?1 ORDER BY id DESC LIMIT ?2")?;
                    let rows = st.query_map(params![k, lim], map)?;
                    rows.filter_map(|r| r.ok()).collect()
                }
                None => {
                    let mut st = c.prepare("SELECT id,ts,level,kind,message,details FROM op_log ORDER BY id DESC LIMIT ?1")?;
                    let rows = st.query_map(params![lim], map)?;
                    rows.filter_map(|r| r.ok()).collect()
                }
            };
            Ok(out)
        })
    }
}

fn rotate(file: &Path, max: u64) {
    if std::fs::metadata(file).map(|m| m.len() >= max).unwrap_or(false) {
        // Se non riesce (file aperto altrove) si continua a scrivere nello stesso file e si riprova la volta dopo.
        let _ = std::fs::rename(file, file.with_extension("vecchio.log"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_file_does_not_grow_forever() {
        let d = tempfile::tempdir().unwrap();
        let (f, old) = (d.path().join("operazioni.log"), d.path().join("operazioni.vecchio.log"));
        std::fs::write(&f, "piccolo").unwrap();
        rotate(&f, 100);
        assert!(f.exists() && !old.exists());
        for text in ["a", "b"] {
            std::fs::write(&f, text.repeat(100)).unwrap();
            rotate(&f, 100);
            assert!(!f.exists());
            assert_eq!(std::fs::read_to_string(&old).unwrap(), text.repeat(100));
        }
    }

    #[test]
    fn a_failed_save_leaves_a_trace() {
        let d = tempfile::tempdir().unwrap();
        let db = Arc::new(Db::open_in_memory().unwrap());
        let log = OpLog::new(db.clone(), d.path().join("op.log"));
        log.warn_if_err("Storico non salvato", Err::<(), _>(anyhow::anyhow!("disco pieno")));
        assert_eq!(log.list(1, None).unwrap()[0].details, "disco pieno");
        db.with(|c| Ok(c.execute("DROP TABLE op_log", [])?)).unwrap();
        log.info("azione", "x");
        assert!(std::fs::read_to_string(d.path().join("op.log")).unwrap().contains("Registro non salvato"));
    }

    #[test]
    fn records_and_lists_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let log = OpLog::new(Arc::new(Db::open_in_memory().unwrap()), dir.path().join("op.log"));
        log.info("azione", "uno");
        log.record("info", "comando", "due", "dettaglio");
        let all = log.list(10, None).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].message, "due");
        assert_eq!(log.list(10, Some("azione")).unwrap().len(), 1);
        assert!(std::fs::read_to_string(dir.path().join("op.log")).unwrap().contains("dettaglio"));
    }
}
