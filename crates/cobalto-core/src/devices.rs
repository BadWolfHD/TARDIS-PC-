//! Più PC: registro dei dispositivi, istantanee dell'inventario, cronologia analisi e
//! esportazione/importazione di pacchetti `.cobalto` in sola lettura (con controllo SHA-256).
//! Nessun dato lascia il PC se non lo porti tu (file/USB); non esiste alcun server.

use crate::db::{now_ms, Db};
use crate::model::{Device, Inventory};
use anyhow::{anyhow, bail, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;

pub struct Devices {
    db: Arc<Db>,
}

#[derive(Serialize, Deserialize)]
struct Payload {
    device: Device,
    snapshot_ts: Option<i64>,
    snapshot: Option<Inventory>,
    analyses: Vec<AnalysisRow>,
    optimizations: Vec<Value>,
    exported_ms: i64,
    app_version: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AnalysisRow {
    pub ts: i64,
    pub health_total: Option<u32>,
    #[cfg_attr(test, ts(type = "unknown"))]
    pub report: Value,
}

#[derive(Serialize, Deserialize)]
struct Bundle {
    format: String,
    version: u32,
    sha256: String,
    payload_json: String,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Devices {
    pub fn new(db: Arc<Db>) -> Devices {
        Devices { db }
    }

    fn map(r: &rusqlite::Row) -> rusqlite::Result<Device> {
        Ok(Device {
            id: r.get(0)?,
            name: r.get(1)?,
            hostname: r.get(2)?,
            is_local: r.get::<_, i64>(3)? != 0,
            created_ms: r.get(4)?,
            last_check_ms: r.get(5)?,
            last_health: r.get::<_, Option<i64>>(6)?.map(|v| v as u32),
            imported_ms: r.get(7)?,
            psu_model: r.get(8)?,
            psu_watts: r.get::<_, Option<i64>>(9)?.map(|v| v as u32),
            notes: r.get(10)?,
        })
    }
    const COLS: &'static str = "id,name,hostname,is_local,created_ms,last_check_ms,last_health,imported_ms,psu_model,psu_watts,notes";

    /// Registra il PC corrente al primo avvio; ai successivi restituisce quello esistente.
    pub fn ensure_local(&self, hostname: &str) -> Result<Device> {
        if let Some(id) = self.db.meta_get("local_device_id")? {
            if let Some(d) = self.get(&id)? {
                return Ok(d);
            }
        }
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        self.db.with(|c| {
            c.execute("INSERT INTO devices(id,name,hostname,is_local,created_ms) VALUES(?1,?2,?3,1,?4)", params![id, hostname, hostname, now])?;
            Ok(())
        })?;
        self.db.meta_set("local_device_id", &id)?;
        self.get(&id)?.ok_or_else(|| anyhow!("dispositivo non creato"))
    }

    pub fn local_id(&self) -> Result<Option<String>> {
        self.db.meta_get("local_device_id")
    }

    pub fn get(&self, id: &str) -> Result<Option<Device>> {
        self.db.with(|c| Ok(c.query_row(&format!("SELECT {} FROM devices WHERE id=?1", Self::COLS), params![id], Self::map).optional()?))
    }

    pub fn list(&self) -> Result<Vec<Device>> {
        self.db.with(|c| {
            let mut st = c.prepare(&format!("SELECT {} FROM devices ORDER BY is_local DESC, name COLLATE NOCASE", Self::COLS))?;
            let rows = st.query_map([], Self::map)?;
            Ok(rows.filter_map(|r| r.ok()).collect())
        })
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        let n = name.trim();
        if n.is_empty() || n.chars().count() > 60 {
            bail!("Il nome deve avere da 1 a 60 caratteri.");
        }
        self.db.with(|c| Ok(c.execute("UPDATE devices SET name=?2 WHERE id=?1", params![id, n]).map(|_| ())?))
    }

    /// Inserimento manuale dell'alimentatore, non rilevabile via software.
    pub fn set_psu(&self, id: &str, model: &str, watts: Option<u32>) -> Result<()> {
        if watts.map(|w| w == 0 || w > 3000).unwrap_or(false) {
            bail!("Potenza non plausibile.");
        }
        self.db.with(|c| Ok(c.execute("UPDATE devices SET psu_model=?2, psu_watts=?3 WHERE id=?1", params![id, model.trim(), watts.map(|w| w as i64)]).map(|_| ())?))
    }

    pub fn set_notes(&self, id: &str, notes: &str) -> Result<()> {
        self.db.with(|c| Ok(c.execute("UPDATE devices SET notes=?2 WHERE id=?1", params![id, notes]).map(|_| ())?))
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        if self.local_id()?.as_deref() == Some(id) {
            bail!("Il PC su cui gira Cobalto non si può eliminare.");
        }
        self.db.with(|c| {
            for t in ["snapshots", "analyses", "optimizations", "backups", "sessions"] {
                c.execute(&format!("DELETE FROM {t} WHERE device_id=?1"), params![id])?;
            }
            c.execute("DELETE FROM devices WHERE id=?1", params![id])?;
            Ok(())
        })
    }

    pub fn save_snapshot(&self, id: &str, inv: &Inventory) -> Result<()> {
        let json = serde_json::to_string(inv)?;
        let ts = now_ms();
        self.db.with(|c| {
            c.execute("INSERT INTO snapshots(device_id,ts,json) VALUES(?1,?2,?3)", params![id, ts, json])?;
            // Tiene le ultime 20 istantanee.
            c.execute("DELETE FROM snapshots WHERE device_id=?1 AND id NOT IN (SELECT id FROM snapshots WHERE device_id=?1 ORDER BY ts DESC LIMIT 20)", params![id])?;
            Ok(())
        })
    }

    pub fn latest_snapshot(&self, id: &str) -> Result<Option<(i64, Inventory)>> {
        self.db.with(|c| {
            let r: Option<(i64, String)> = c.query_row("SELECT ts,json FROM snapshots WHERE device_id=?1 ORDER BY ts DESC LIMIT 1", params![id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            Ok(r.and_then(|(ts, j)| serde_json::from_str(&j).ok().map(|i| (ts, i))))
        })
    }

    pub fn save_analysis(&self, id: &str, total: Option<u32>, report: &Value) -> Result<()> {
        let ts = now_ms();
        let json = serde_json::to_string(report)?;
        self.db.with(|c| {
            c.execute("INSERT INTO analyses(device_id,ts,health_total,report_json) VALUES(?1,?2,?3,?4)", params![id, ts, total.map(|t| t as i64), json])?;
            c.execute("UPDATE devices SET last_check_ms=?2, last_health=?3 WHERE id=?1", params![id, ts, total.map(|t| t as i64)])?;
            c.execute("DELETE FROM analyses WHERE device_id=?1 AND id NOT IN (SELECT id FROM analyses WHERE device_id=?1 ORDER BY ts DESC LIMIT 200)", params![id])?;
            Ok(())
        })
    }

    pub fn analyses(&self, id: &str, limit: usize, with_report: bool) -> Result<Vec<AnalysisRow>> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT ts,health_total,report_json FROM analyses WHERE device_id=?1 ORDER BY ts DESC LIMIT ?2")?;
            let rows = st.query_map(params![id, limit.clamp(1, 500) as i64], |r| {
                let j: String = r.get(2)?;
                Ok(AnalysisRow {
                    ts: r.get(0)?,
                    health_total: r.get::<_, Option<i64>>(1)?.map(|v| v as u32),
                    report: if with_report { serde_json::from_str(&j).unwrap_or(Value::Null) } else { Value::Null },
                })
            })?;
            Ok(rows.filter_map(|r| r.ok()).collect())
        })
    }

    // ───────────── Esportazione / importazione ─────────────

    pub fn export_bundle(&self, id: &str, optimizations: Vec<Value>) -> Result<String> {
        let device = self.get(id)?.ok_or_else(|| anyhow!("Dispositivo non trovato."))?;
        let snap = self.latest_snapshot(id)?;
        let payload = Payload {
            device,
            snapshot_ts: snap.as_ref().map(|s| s.0),
            snapshot: snap.map(|s| s.1),
            analyses: self.analyses(id, 30, true)?,
            optimizations,
            exported_ms: now_ms(),
            app_version: env!("CARGO_PKG_VERSION").into(),
        };
        let payload_json = serde_json::to_string(&payload)?;
        let sha = hex(&Sha256::digest(payload_json.as_bytes()));
        Ok(serde_json::to_string_pretty(&Bundle { format: "cobalto-bundle".into(), version: 1, sha256: sha, payload_json })?)
    }

    /// Importa un pacchetto come dispositivo in sola lettura. Rifiuta pacchetti alterati,
    /// di formato sconosciuto o che riguardano il PC locale.
    pub fn import_bundle(&self, text: &str) -> Result<Device> {
        let b: Bundle = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| anyhow!("Il file non è un pacchetto Cobalto valido."))?;
        if b.format != "cobalto-bundle" || b.version != 1 {
            bail!("Formato o versione del pacchetto non supportati.");
        }
        if hex(&Sha256::digest(b.payload_json.as_bytes())) != b.sha256 {
            bail!("Il pacchetto è stato modificato o è danneggiato (controllo SHA-256 fallito): non importato.");
        }
        let p: Payload = serde_json::from_str(&b.payload_json).map_err(|e| anyhow!("Contenuto del pacchetto non leggibile: {e}"))?;
        if self.local_id()?.as_deref() == Some(p.device.id.as_str()) {
            bail!("Il pacchetto riguarda questo stesso PC.");
        }
        let d = &p.device;
        let now = now_ms();
        self.db.with(|c| {
            c.execute(
                "INSERT INTO devices(id,name,hostname,is_local,created_ms,last_check_ms,last_health,imported_ms,psu_model,psu_watts,notes) VALUES(?1,?2,?3,0,?4,?5,?6,?7,?8,?9,?10)
                 ON CONFLICT(id) DO UPDATE SET name=?2,hostname=?3,last_check_ms=?5,last_health=?6,imported_ms=?7,psu_model=?8,psu_watts=?9,notes=?10",
                params![d.id, d.name, d.hostname, d.created_ms, d.last_check_ms, d.last_health.map(|v| v as i64), now, d.psu_model, d.psu_watts.map(|v| v as i64), d.notes],
            )?;
            c.execute("DELETE FROM snapshots WHERE device_id=?1", params![d.id])?;
            c.execute("DELETE FROM analyses WHERE device_id=?1", params![d.id])?;
            Ok(())
        })?;
        if let (Some(inv), Some(ts)) = (&p.snapshot, p.snapshot_ts) {
            let j = serde_json::to_string(inv)?;
            self.db.with(|c| Ok(c.execute("INSERT INTO snapshots(device_id,ts,json) VALUES(?1,?2,?3)", params![d.id, ts, j]).map(|_| ())?))?;
        }
        for a in &p.analyses {
            let j = serde_json::to_string(&a.report)?;
            self.db
                .with(|c| Ok(c.execute("INSERT INTO analyses(device_id,ts,health_total,report_json) VALUES(?1,?2,?3,?4)", params![d.id, a.ts, a.health_total.map(|v| v as i64), j]).map(|_| ())?))?;
        }
        self.get(&d.id)?.ok_or_else(|| anyhow!("importazione non riuscita"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev() -> Devices {
        Devices::new(Arc::new(Db::open_in_memory().unwrap()))
    }

    #[test]
    fn local_device_is_created_once_and_cannot_be_deleted() {
        let d = dev();
        let a = d.ensure_local("PC-SALA").unwrap();
        let b = d.ensure_local("ALTRO-NOME").unwrap();
        assert_eq!(a.id, b.id);
        assert!(a.is_local && a.name == "PC-SALA");
        assert!(d.delete(&a.id).is_err());
        d.rename(&a.id, "PC di Marco").unwrap();
        assert_eq!(d.get(&a.id).unwrap().unwrap().name, "PC di Marco");
        assert!(d.rename(&a.id, "   ").is_err());
        d.set_psu(&a.id, "Corsair RM750x", Some(750)).unwrap();
        assert_eq!(d.get(&a.id).unwrap().unwrap().psu_watts, Some(750));
        assert!(d.set_psu(&a.id, "x", Some(99999)).is_err());
    }

    #[test]
    fn bundle_roundtrip_between_two_installations_keeps_data_read_only() {
        let src = dev();
        let me = src.ensure_local("PC-A").unwrap();
        let mut inv = Inventory { is_windows: true, ..Default::default() };
        inv.cpu.name = "Ryzen 7 5800X".into();
        src.save_snapshot(&me.id, &inv).unwrap();
        src.save_analysis(&me.id, Some(88), &serde_json::json!({ "total": 88 })).unwrap();
        let text = src.export_bundle(&me.id, vec![]).unwrap();

        let dst = dev();
        let mine = dst.ensure_local("PC-B").unwrap();
        let imported = dst.import_bundle(&text).unwrap();
        assert!(!imported.is_local);
        assert_eq!(imported.name, "PC-A");
        assert_eq!(imported.last_health, Some(88));
        assert_eq!(dst.latest_snapshot(&imported.id).unwrap().unwrap().1.cpu.name, "Ryzen 7 5800X");
        assert_eq!(dst.analyses(&imported.id, 10, true).unwrap().len(), 1);
        assert_eq!(dst.list().unwrap().len(), 2);
        assert_eq!(dst.list().unwrap()[0].id, mine.id, "il PC locale è sempre il primo");
        // reimportare aggiorna senza duplicare
        dst.import_bundle(&text).unwrap();
        assert_eq!(dst.list().unwrap().len(), 2);
        assert_eq!(dst.analyses(&imported.id, 10, false).unwrap().len(), 1);
        // importare un pacchetto del PC locale non è permesso
        assert!(src.import_bundle(&text).is_err());
    }

    #[test]
    fn tampered_or_foreign_files_are_rejected() {
        let src = dev();
        let me = src.ensure_local("PC-A").unwrap();
        let text = src.export_bundle(&me.id, vec![]).unwrap();
        let dst = dev();
        dst.ensure_local("PC-B").unwrap();
        let tampered = text.replace("PC-A", "PC-X");
        assert!(dst.import_bundle(&tampered).unwrap_err().to_string().contains("SHA-256"));
        assert!(dst.import_bundle("{\"a\":1}").is_err());
        assert!(dst.import_bundle("non json").is_err());
        assert_eq!(dst.list().unwrap().len(), 1, "nulla è stato importato");
    }

    #[test]
    fn deleting_an_imported_device_removes_its_data() {
        let src = dev();
        let me = src.ensure_local("PC-A").unwrap();
        src.save_analysis(&me.id, Some(70), &serde_json::json!({})).unwrap();
        let text = src.export_bundle(&me.id, vec![]).unwrap();
        let dst = dev();
        dst.ensure_local("PC-B").unwrap();
        let imp = dst.import_bundle(&text).unwrap();
        dst.delete(&imp.id).unwrap();
        assert!(dst.get(&imp.id).unwrap().is_none());
        assert!(dst.analyses(&imp.id, 10, false).unwrap().is_empty());
    }
}
