//! Archivio dei backup delle modifiche. Ogni modifica reversibile salva PRIMA lo stato
//! precedente qui (database + copia leggibile in `<dati>/backup/<id>.json`), solo dopo viene
//! applicata. Il ripristino legge da qui.

use crate::db::{now_ms, Db};
use anyhow::{anyhow, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BackupRecord {
    pub id: String,
    pub device_id: String,
    pub ts: i64,
    pub action_id: String,
    pub title: String,
    #[cfg_attr(test, ts(type = "unknown"))]
    pub payload: Value,
    pub restored_ms: Option<i64>,
}

pub struct BackupStore {
    db: Arc<Db>,
    dir: PathBuf,
}

impl BackupStore {
    pub fn new(db: Arc<Db>, dir: PathBuf) -> BackupStore {
        BackupStore { db, dir }
    }

    /// Salva e restituisce l'id. Fallisce (e quindi la modifica NON deve partire) se il
    /// database non riesce a registrare il backup.
    pub fn create(&self, device_id: &str, action_id: &str, title: &str, payload: &Value) -> Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let ts = now_ms();
        let text = serde_json::to_string(payload)?;
        self.db.with(|c| {
            c.execute("INSERT INTO backups(id,device_id,ts,action_id,title,payload) VALUES(?1,?2,?3,?4,?5,?6)", params![id, device_id, ts, action_id, title, text])?;
            Ok(())
        })?;
        // Copia leggibile: utile se il database venisse perso. Non è obbligatoria.
        if std::fs::create_dir_all(&self.dir).is_ok() {
            let doc = serde_json::json!({ "id": id, "device_id": device_id, "ts": ts, "action_id": action_id, "title": title, "payload": payload });
            let _ = std::fs::write(self.dir.join(format!("{id}.json")), serde_json::to_string_pretty(&doc).unwrap_or_default());
        }
        Ok(id)
    }

    pub fn get(&self, id: &str) -> Result<Option<BackupRecord>> {
        self.db.with(|c| {
            let r = c
                .query_row("SELECT id,device_id,ts,action_id,title,payload,restored_ms FROM backups WHERE id=?1", params![id], |r| {
                    let payload: String = r.get(5)?;
                    Ok(BackupRecord {
                        id: r.get(0)?,
                        device_id: r.get(1)?,
                        ts: r.get(2)?,
                        action_id: r.get(3)?,
                        title: r.get(4)?,
                        payload: serde_json::from_str(&payload).unwrap_or(Value::Null),
                        restored_ms: r.get(6)?,
                    })
                })
                .optional()?;
            Ok(r)
        })
    }

    pub fn list(&self, device_id: &str, limit: usize) -> Result<Vec<BackupRecord>> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT id,device_id,ts,action_id,title,payload,restored_ms FROM backups WHERE device_id=?1 ORDER BY ts DESC LIMIT ?2")?;
            let rows = st.query_map(params![device_id, limit.clamp(1, 500) as i64], |r| {
                let payload: String = r.get(5)?;
                Ok(BackupRecord {
                    id: r.get(0)?,
                    device_id: r.get(1)?,
                    ts: r.get(2)?,
                    action_id: r.get(3)?,
                    title: r.get(4)?,
                    payload: serde_json::from_str(&payload).unwrap_or(Value::Null),
                    restored_ms: r.get(6)?,
                })
            })?;
            Ok(rows.filter_map(|r| r.ok()).collect())
        })
    }

    pub fn mark_restored(&self, id: &str) -> Result<()> {
        let n = self.db.with(|c| Ok(c.execute("UPDATE backups SET restored_ms=?2 WHERE id=?1", params![id, now_ms()])?))?;
        if n == 0 {
            return Err(anyhow!("backup non trovato"));
        }
        Ok(())
    }

    /// Elimina un backup di una modifica che non è mai stata applicata.
    pub fn discard(&self, id: &str) {
        let _ = self.db.with(|c| Ok(c.execute("DELETE FROM backups WHERE id=?1", params![id])?));
        let _ = std::fs::remove_file(self.dir.join(format!("{id}.json")));
    }
}
