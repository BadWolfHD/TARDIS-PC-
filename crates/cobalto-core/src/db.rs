//! Persistenza locale (SQLite). Un'unica connessione protetta da mutex: i volumi di dati
//! sono piccoli e le scritture rare, quindi la semplicità vince sulla concorrenza.

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;

pub struct Db {
    conn: Mutex<Connection>,
}

/// Struttura di partenza (versione 1). Non va più cambiata: ogni modifica successiva è una nuova voce di `MIGRATIONS`.
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS devices (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, hostname TEXT NOT NULL DEFAULT '',
  is_local INTEGER NOT NULL DEFAULT 0, created_ms INTEGER NOT NULL,
  last_check_ms INTEGER, last_health INTEGER, imported_ms INTEGER,
  psu_model TEXT NOT NULL DEFAULT '', psu_watts INTEGER, notes TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS snapshots (
  id INTEGER PRIMARY KEY AUTOINCREMENT, device_id TEXT NOT NULL, ts INTEGER NOT NULL, json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_snapshots_dev ON snapshots(device_id, ts);
CREATE TABLE IF NOT EXISTS analyses (
  id INTEGER PRIMARY KEY AUTOINCREMENT, device_id TEXT NOT NULL, ts INTEGER NOT NULL,
  health_total INTEGER, report_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_analyses_dev ON analyses(device_id, ts);
CREATE TABLE IF NOT EXISTS optimizations (
  id INTEGER PRIMARY KEY AUTOINCREMENT, device_id TEXT NOT NULL, ts INTEGER NOT NULL,
  action_id TEXT NOT NULL, title TEXT NOT NULL, status TEXT NOT NULL, backup_id TEXT, details TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_opt_dev ON optimizations(device_id, ts);
CREATE TABLE IF NOT EXISTS backups (
  id TEXT PRIMARY KEY, device_id TEXT NOT NULL, ts INTEGER NOT NULL, action_id TEXT NOT NULL,
  title TEXT NOT NULL, payload TEXT NOT NULL, restored_ms INTEGER
);
CREATE TABLE IF NOT EXISTS sessions (
  id TEXT PRIMARY KEY, device_id TEXT NOT NULL, game TEXT NOT NULL, process TEXT NOT NULL,
  label TEXT NOT NULL DEFAULT '', started_ms INTEGER NOT NULL, ended_ms INTEGER,
  fps_available INTEGER NOT NULL DEFAULT 0, summary TEXT NOT NULL DEFAULT '{}', series TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX IF NOT EXISTS idx_sessions_dev ON sessions(device_id, started_ms);
CREATE TABLE IF NOT EXISTS op_log (
  id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, level TEXT NOT NULL, kind TEXT NOT NULL,
  message TEXT NOT NULL, details TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_oplog_ts ON op_log(ts);
CREATE TABLE IF NOT EXISTS cache (key TEXT PRIMARY KEY, ts INTEGER NOT NULL, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS history (key TEXT NOT NULL, ts INTEGER NOT NULL, value REAL NOT NULL, PRIMARY KEY (key, ts));
"#;

/// Una voce per ogni versione dopo la 1, in ordine: la prima porta alla 2, la seconda alla 3, e così via. Una voce già
/// distribuita non si modifica e non si toglie; si aggiunge in fondo.
const MIGRATIONS: &[&str] = &[];

/// Porta l'archivio all'ultima versione. Ogni passo è una transazione: o riesce tutto, o l'archivio resta com'era.
fn migrate(conn: &mut Connection, steps: &[&str]) -> Result<()> {
    let latest = steps.len() as i64 + 1;
    let text: String = conn.query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get(0))?;
    let current: i64 = text.parse().with_context(|| format!("versione dell'archivio non valida: «{text}»"))?;
    if current > latest {
        bail!("Questo archivio è stato creato da una versione più recente di Cobalto (formato {current}, qui si arriva al {latest}). Usa la versione più recente.");
    }
    for v in current.max(1)..latest {
        let tx = conn.transaction()?;
        tx.execute_batch(steps[(v - 1) as usize]).with_context(|| format!("aggiornamento dell'archivio al formato {}", v + 1))?;
        tx.execute("UPDATE meta SET value=?1 WHERE key='schema_version'", [(v + 1).to_string()])?;
        tx.commit()?;
    }
    Ok(())
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        let conn = Connection::open(path).with_context(|| format!("apertura database {}", path.display()))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Db> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Db> {
        conn.pragma_update(None, "journal_mode", "WAL").ok();
        conn.pragma_update(None, "foreign_keys", "ON").ok();
        conn.busy_timeout(std::time::Duration::from_secs(5)).ok();
        conn.execute_batch(SCHEMA).context("creazione schema")?;
        conn.execute("INSERT OR IGNORE INTO meta(key,value) VALUES('schema_version','1')", [])?;
        migrate(&mut conn, MIGRATIONS)?;
        Ok(Db { conn: Mutex::new(conn) })
    }

    /// Esegue una chiusura con la connessione. Se un thread è andato in panic tenendo il
    /// lock, il database resta comunque utilizzabile.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let guard = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        f(&guard)
    }

    // ── chiave/valore ──
    pub fn meta_get(&self, key: &str) -> Result<Option<String>> {
        self.with(|c| Ok(c.query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0)).optional()?))
    }
    pub fn meta_set(&self, key: &str, value: &str) -> Result<()> {
        self.with(|c| {
            c.execute("INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value])?;
            Ok(())
        })
    }
    pub fn setting_get(&self, key: &str) -> Result<Option<String>> {
        self.with(|c| Ok(c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional()?))
    }
    pub fn setting_set(&self, key: &str, value: &str) -> Result<()> {
        self.with(|c| {
            c.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value])?;
            Ok(())
        })
    }
    pub fn settings_all(&self) -> Result<Vec<(String, String)>> {
        self.with(|c| {
            let mut st = c.prepare("SELECT key,value FROM settings ORDER BY key")?;
            let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            Ok(rows.filter_map(|r| r.ok()).collect())
        })
    }

    // ── cache JSON (scansioni lente: driver, aggiornamenti) ──
    pub fn cache_get(&self, key: &str) -> Result<Option<(i64, String)>> {
        self.with(|c| Ok(c.query_row("SELECT ts,json FROM cache WHERE key=?1", [key], |r| Ok((r.get(0)?, r.get(1)?))).optional()?))
    }
    pub fn cache_set(&self, key: &str, json: &str) -> Result<()> {
        self.with(|c| {
            c.execute("INSERT INTO cache(key,ts,json) VALUES(?1,?2,?3) ON CONFLICT(key) DO UPDATE SET ts=excluded.ts, json=excluded.json", params![key, now_ms(), json])?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_run_once_in_order_and_never_halfway() {
        let version = |c: &Connection| c.query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get::<_, String>(0)).unwrap();
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch(SCHEMA).unwrap();
        c.execute("INSERT INTO meta VALUES('schema_version','1')", []).unwrap();
        c.execute("INSERT INTO settings VALUES('theme','light')", []).unwrap();
        let two = "ALTER TABLE settings ADD COLUMN a TEXT;";
        migrate(&mut c, &[two]).unwrap();
        migrate(&mut c, &[two]).unwrap();
        assert_eq!(version(&c), "2");
        // il secondo comando è sbagliato: neanche il primo deve restare
        assert!(migrate(&mut c, &[two, "ALTER TABLE settings ADD COLUMN b TEXT; ALTER TABLE manca ADD COLUMN x;"]).is_err());
        assert_eq!(version(&c), "2");
        assert!(c.prepare("SELECT b FROM settings").is_err());
        assert_eq!(c.query_row("SELECT value FROM settings", [], |r| r.get::<_, String>(0)).unwrap(), "light");
        // un archivio più nuovo del programma non si tocca
        assert!(migrate(&mut c, &[]).unwrap_err().to_string().contains("più recente"));
    }

    #[test]
    fn schema_and_kv_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.meta_get("schema_version").unwrap().as_deref(), Some("1"));
        db.setting_set("tema", "scuro").unwrap();
        db.setting_set("tema", "chiaro").unwrap();
        assert_eq!(db.setting_get("tema").unwrap().as_deref(), Some("chiaro"));
        assert!(db.setting_get("manca").unwrap().is_none());
        db.cache_set("k", "{}").unwrap();
        assert_eq!(db.cache_get("k").unwrap().unwrap().1, "{}");
    }
}
