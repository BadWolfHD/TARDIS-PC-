//! Registro delle operazioni: ogni azione che modifica il sistema e ogni comando di
//! sistema eseguito viene registrato (database + file di testo leggibile dall'utente).

use crate::db::{now_ms, Db};
use anyhow::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Serialize, Deserialize, Clone, Debug)]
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
    file: PathBuf,
}

impl OpLog {
    pub fn new(db: Arc<Db>, file: PathBuf) -> OpLog {
        OpLog { db, file }
    }

    pub fn record(&self, level: &str, kind: &str, message: &str, details: &str) {
        let ts = now_ms();
        let _ = self.db.with(|c| {
            c.execute(
                "INSERT INTO op_log(ts,level,kind,message,details) VALUES(?1,?2,?3,?4,?5)",
                params![ts, level, kind, message, details],
            )?;
            // Conserva al massimo ~20.000 righe.
            c.execute("DELETE FROM op_log WHERE id < (SELECT COALESCE(MAX(id),0) - 20000 FROM op_log)", [])?;
            Ok(())
        });
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.file) {
            let _ = writeln!(f, "{ts}\t{level}\t{kind}\t{message}\t{}", details.replace('\n', " ⏎ "));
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
            let map = |r: &rusqlite::Row| -> rusqlite::Result<LogEntry> {
                Ok(LogEntry { id: r.get(0)?, ts: r.get(1)?, level: r.get(2)?, kind: r.get(3)?, message: r.get(4)?, details: r.get(5)? })
            };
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

#[cfg(test)]
mod tests {
    use super::*;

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
