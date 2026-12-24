//! Storico nel tempo: come cambiano temperature, usura dei dischi, batteria, tempo di avvio e spazio libero.
//!
//! Regole (coperte da test):
//! * si registrano solo misure vere, lette dal PC; se un sensore manca non si scrive nulla;
//! * il confronto dice «cambiato» solo con abbastanza misure in due periodi diversi: prima di allora dichiara
//!   che sta ancora raccogliendo dati e non tira conclusioni;
//! * la temperatura a riposo dipende anche dalla stanza: Cobalto non la misura e lo dichiara sempre;
//! * i dati restano nel database locale e vengono tagliati dopo `KEEP_DAYS` giorni.

use crate::db::Db;
use crate::model::{Inventory, LiveSample};
use anyhow::Result;
use rusqlite::params;
use serde::Serialize;
use std::sync::Mutex;

pub const DAY_MS: i64 = 86_400_000;
pub const KEEP_DAYS: i64 = 400;
/// Finestra su cui si calcola una misura di temperatura (a 1 campione al secondo).
const WINDOW_MS: i64 = 10 * 60_000;
/// Al massimo una misura di temperatura all'ora per ogni chiave.
const TEMP_GAP_MS: i64 = 50 * 60_000;
/// Per i valori che cambiano piano (usura, batteria, spazio) basta una misura al giorno.
const SLOW_GAP_MS: i64 = 20 * 3_600_000;

pub const CPU_IDLE: &str = "temp.cpu.idle";
pub const CPU_LOAD: &str = "temp.cpu.load";
pub const GPU_IDLE: &str = "temp.gpu.idle";
pub const GPU_LOAD: &str = "temp.gpu.load";
pub const BAT_HEALTH: &str = "bat.health";
pub const BAT_CYCLES: &str = "bat.cycles";
pub const BOOT_SECS: &str = "boot.s";
pub const DISK_WEAR: &str = "disk.wear:";
pub const VOL_FREE: &str = "vol.free:";

// ───────────────────────────── archivio ─────────────────────────────

pub fn add(db: &Db, key: &str, ts: i64, value: f64) -> Result<()> {
    if !value.is_finite() {
        return Ok(());
    }
    db.with(|c| {
        c.execute("INSERT OR REPLACE INTO history(key,ts,value) VALUES(?1,?2,?3)", params![key, ts, value])?;
        Ok(())
    })
}

/// Scrive solo se l'ultima misura di quella chiave è più vecchia di `gap_ms`. Restituisce se ha scritto.
pub fn add_spaced(db: &Db, key: &str, ts: i64, value: f64, gap_ms: i64) -> Result<bool> {
    if !value.is_finite() {
        return Ok(false);
    }
    let last: Option<i64> = db.with(|c| Ok(c.query_row("SELECT MAX(ts) FROM history WHERE key=?1", [key], |r| r.get::<_, Option<i64>>(0))?))?;
    if let Some(l) = last {
        if (ts - l).abs() < gap_ms {
            return Ok(false);
        }
    }
    add(db, key, ts, value)?;
    Ok(true)
}

pub fn series(db: &Db, key: &str, since_ms: i64) -> Result<Vec<(i64, f64)>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT ts,value FROM history WHERE key=?1 AND ts>=?2 ORDER BY ts")?;
        let rows = st.query_map(params![key, since_ms], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    })
}

pub fn keys_with_prefix(db: &Db, prefix: &str) -> Result<Vec<String>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT DISTINCT key FROM history WHERE substr(key,1,?1)=?2 ORDER BY key")?;
        let rows = st.query_map(params![prefix.chars().count() as i64, prefix], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    })
}

pub fn prune(db: &Db, now_ms: i64) -> Result<usize> {
    db.with(|c| Ok(c.execute("DELETE FROM history WHERE ts<?1", [now_ms - KEEP_DAYS * DAY_MS])?))
}

pub fn clear(db: &Db) -> Result<()> {
    db.with(|c| {
        c.execute("DELETE FROM history", [])?;
        Ok(())
    })
}

// ───────────────────────────── temperature a riposo e sotto sforzo ─────────────────────────────

#[derive(Default)]
struct Acc {
    start_ms: i64,
    n: u32,
    cpu_sum: f64,
    cpu_max: f64,
    gpu_sum: f64,
    gpu_n: u32,
    cpu_t: Vec<f64>,
    gpu_t: Vec<f64>,
}

/// Riceve i campioni dal monitor e, ogni dieci minuti, decide se la finestra era «a riposo» o «sotto sforzo» e con che temperatura.
pub struct ThermalRecorder {
    acc: Mutex<Acc>,
}

impl Default for ThermalRecorder {
    fn default() -> Self {
        ThermalRecorder { acc: Mutex::new(Acc::default()) }
    }
}

pub fn median(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let m = v.len() / 2;
    Some(if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 })
}

impl ThermalRecorder {
    /// Restituisce le misure (chiave, valore) maturate alla fine di una finestra.
    pub fn feed(&self, s: &LiveSample) -> Vec<(&'static str, f64)> {
        let mut a = self.acc.lock().unwrap_or_else(|e| e.into_inner());
        if a.n == 0 {
            a.start_ms = s.ts_ms;
        }
        a.n += 1;
        a.cpu_sum += s.cpu_pct;
        a.cpu_max = a.cpu_max.max(s.cpu_pct);
        if let Some(t) = s.cpu_temp_c.value.filter(|t| (1.0..=125.0).contains(t)) {
            a.cpu_t.push(t);
        }
        // La scheda video più impegnata che ha una temperatura.
        let g = s.gpus.iter().filter(|g| g.temp_c.is_some()).max_by(|x, y| x.util_pct.unwrap_or(0.0).partial_cmp(&y.util_pct.unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
        if let Some(g) = g {
            if let (Some(t), Some(u)) = (g.temp_c.filter(|t| (1.0..=125.0).contains(t)), g.util_pct) {
                a.gpu_t.push(t);
                a.gpu_sum += u;
                a.gpu_n += 1;
            }
        }
        if s.ts_ms - a.start_ms < WINDOW_MS {
            return vec![];
        }
        let out = Self::close(&mut a);
        *a = Acc::default();
        out
    }

    fn close(a: &mut Acc) -> Vec<(&'static str, f64)> {
        let mut out = Vec::new();
        // Servono quasi tutti i campioni della finestra, altrimenti il sensore è stato assente per troppo.
        let enough = |n: usize| n >= (WINDOW_MS / 1000 * 8 / 10) as usize;
        if a.n > 0 && enough(a.cpu_t.len()) {
            let avg = a.cpu_sum / a.n as f64;
            if let Some(t) = median(&mut a.cpu_t) {
                if avg <= 12.0 && a.cpu_max <= 45.0 {
                    out.push((CPU_IDLE, t));
                } else if avg >= 70.0 {
                    out.push((CPU_LOAD, t));
                }
            }
        }
        if a.gpu_n > 0 && enough(a.gpu_t.len()) {
            let avg = a.gpu_sum / a.gpu_n as f64;
            if let Some(t) = median(&mut a.gpu_t) {
                if avg <= 8.0 {
                    out.push((GPU_IDLE, t));
                } else if avg >= 80.0 {
                    out.push((GPU_LOAD, t));
                }
            }
        }
        out
    }
}

/// Scrive le misure di temperatura (al massimo una all'ora per chiave).
pub fn store_temps(db: &Db, ts: i64, items: &[(&'static str, f64)]) -> Result<()> {
    for (k, v) in items {
        add_spaced(db, k, ts, *v, TEMP_GAP_MS)?;
    }
    Ok(())
}

// ───────────────────────────── misure lente (a ogni controllo) ─────────────────────────────

/// Usura dei dischi e spazio libero dei volumi fissi.
pub fn record_inventory(db: &Db, inv: &Inventory, ts: i64) -> Result<()> {
    for d in &inv.disks {
        if let Some(w) = d.wear.filter(|w| (0.0..=100.0).contains(w)) {
            add_spaced(db, &format!("{DISK_WEAR}{}:{}", d.number, d.name), ts, w, SLOW_GAP_MS)?;
        }
    }
    for v in inv.volumes.iter().filter(|v| !v.removable && v.total_bytes > 0) {
        let pct = v.free_bytes as f64 * 100.0 / v.total_bytes as f64;
        add_spaced(db, &format!("{VOL_FREE}{}", v.mount), ts, pct, SLOW_GAP_MS)?;
    }
    Ok(())
}

pub fn record_battery(db: &Db, health_pct: Option<f64>, cycles: Option<u32>, ts: i64) -> Result<()> {
    if let Some(h) = health_pct {
        add_spaced(db, BAT_HEALTH, ts, h, SLOW_GAP_MS)?;
    }
    if let Some(c) = cycles {
        add_spaced(db, BAT_CYCLES, ts, c as f64, SLOW_GAP_MS)?;
    }
    Ok(())
}

/// Ogni avvio ha il suo orario: lo stesso avvio letto due volte non crea un doppione.
pub fn record_boots(db: &Db, boots: &[(i64, f64)]) -> Result<()> {
    for (ts, secs) in boots {
        if *secs > 0.0 && *secs < 3600.0 {
            add(db, BOOT_SECS, *ts, *secs)?;
        }
    }
    Ok(())
}

/// Legge l'uscita di `boot.ps1`: (orario dell'evento in ms, durata dell'avvio in secondi).
pub fn parse_boots(v: &serde_json::Value) -> Vec<(i64, f64)> {
    let items: Vec<&serde_json::Value> = match &v["boots"] {
        serde_json::Value::Array(a) => a.iter().collect(),
        o @ serde_json::Value::Object(_) => vec![o],
        _ => vec![],
    };
    items.into_iter().filter_map(|b| Some((b["ts"].as_i64()?, b["boot_ms"].as_f64()? / 1000.0))).collect()
}

// ───────────────────────────── lettura e giudizio ─────────────────────────────

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TrendPoint"))]
pub struct Point {
    pub ts: i64,
    pub v: f64,
}

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TrendMetric"))]
pub struct Metric {
    pub id: String,
    pub title: String,
    pub unit: String,
    pub points: Vec<Point>,
    pub latest: Option<f64>,
    /// "ok" | "watch" | "waiting" (pochi dati: nessun giudizio) | "info"
    #[cfg_attr(test, ts(type = "\"ok\" | \"watch\" | \"waiting\" | \"info\""))]
    pub state: String,
    pub summary: String,
    pub caveat: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TrendsData"))]
pub struct Trends {
    pub metrics: Vec<Metric>,
    /// Cosa non si sta registrando e perché (sensore assente, solo portatili…).
    pub missing: Vec<String>,
    pub first_ms: Option<i64>,
    pub generated_ms: i64,
}

const SEASON: &str = "Cobalto non misura la temperatura della stanza: in estate qualche grado in più è normale.";

fn downsample(p: &[(i64, f64)], max: usize) -> Vec<Point> {
    if p.len() <= max {
        return p.iter().map(|(ts, v)| Point { ts: *ts, v: *v }).collect();
    }
    let step = p.len() as f64 / max as f64;
    let mut out: Vec<Point> = (0..max).map(|i| p[((i as f64 * step) as usize).min(p.len() - 1)]).map(|(ts, v)| Point { ts, v }).collect();
    if let Some(l) = p.last() {
        if out.last().map(|x| x.ts) != Some(l.0) {
            out.push(Point { ts: l.0, v: l.1 });
        }
    }
    out
}

/// (mediana recente, mediana precedente, n recente, n precedente): ultimi `recent_days` contro i `before_days` giorni prima.
fn compare(p: &[(i64, f64)], now: i64, recent_days: i64, before_days: i64) -> (Option<f64>, Option<f64>, usize, usize) {
    let cut = now - recent_days * DAY_MS;
    let from = cut - before_days * DAY_MS;
    let mut r: Vec<f64> = p.iter().filter(|(t, _)| *t >= cut).map(|x| x.1).collect();
    let mut b: Vec<f64> = p.iter().filter(|(t, _)| *t < cut && *t >= from).map(|x| x.1).collect();
    let (nr, nb) = (r.len(), b.len());
    (median(&mut r), median(&mut b), nr, nb)
}

fn days_between(a: i64, b: i64) -> i64 {
    ((b - a) as f64 / DAY_MS as f64).round() as i64
}

fn temp_metric(id: &str, title: &str, pts: Vec<(i64, f64)>, now: i64, judge: bool) -> Metric {
    let latest = pts.last().map(|x| x.1);
    let first = pts.first().map(|x| x.0).unwrap_or(now);
    let span = days_between(first, now);
    let (rec, bef, nr, nb) = compare(&pts, now, 30, 90);
    let (state, summary) = if !judge {
        ("info", format!("Ultima misura: {:.0} °C. Sotto sforzo la temperatura dipende da quanto lavora il PC, quindi non la confronto nel tempo.", latest.unwrap_or(0.0)))
    } else if pts.len() < 6 || span < 14 {
        ("waiting", format!("Sto raccogliendo i dati ({} misure in {} giorni). Servono almeno due settimane di uso per cominciare a confrontare.", pts.len(), span.max(0)))
    } else if let (Some(r), Some(b), true) = (rec, bef, nr >= 6 && nb >= 6) {
        let d = r - b;
        if d >= 6.0 {
            ("watch", format!("A riposo è circa {:.0} °C più caldo di prima ({:.0} °C contro {:.0} °C). Può essere polvere o pasta termica da rinnovare, ma anche una stanza più calda.", d, r, b))
        } else if d <= -6.0 {
            ("ok", format!("A riposo è circa {:.0} °C più fresco di prima ({:.0} °C contro {:.0} °C).", -d, r, b))
        } else {
            ("ok", format!("Stabile: {:.0} °C a riposo, come prima ({:.0} °C).", r, b))
        }
    } else {
        (
            "info",
            format!("Ultima misura a riposo: {:.0} °C. Per dire se è cambiato servono misure di due periodi diversi (ultimi 30 giorni e i 90 prima): continua a usare Cobalto.", latest.unwrap_or(0.0)),
        )
    };
    Metric { id: id.into(), title: title.into(), unit: "°C".into(), points: downsample(&pts, 120), latest, state: state.into(), summary, caveat: Some(SEASON.into()) }
}

fn wear_metric(id: &str, title: String, pts: Vec<(i64, f64)>, now: i64) -> Metric {
    let latest = pts.last().map(|x| x.1);
    let (first_ts, first_v) = pts.first().copied().unwrap_or((now, 0.0));
    let (last_ts, last_v) = pts.last().copied().unwrap_or((now, 0.0));
    let span = days_between(first_ts, last_ts);
    let (state, summary) = if pts.len() < 2 || span < 14 {
        ("waiting", format!("Usura attuale: {:.0}%. Per vedere come cambia servono misure a distanza di almeno due settimane.", last_v))
    } else {
        let rise = last_v - first_v;
        let per_month = rise / span as f64 * 30.4;
        if per_month >= 1.0 {
            (
                "watch",
                format!(
                    "L'usura è salita da {:.0}% a {:.0}% in {} giorni (circa {:.1} punti al mese). Non è un guasto: tieni una copia aggiornata dei dati importanti.",
                    first_v, last_v, span, per_month
                ),
            )
        } else {
            ("ok", format!("Usura {:.0}%, cambiata di poco in {} giorni (da {:.0}%).", last_v, span, first_v))
        }
    };
    Metric {
        id: id.into(),
        title,
        unit: "%".into(),
        points: downsample(&pts, 120),
        latest,
        state: state.into(),
        summary,
        caveat: Some("L'usura è quella dichiarata dal disco stesso: Cobalto non la ricalcola e non prevede quando smetterà di funzionare.".into()),
    }
}

fn free_metric(id: &str, mount: &str, pts: Vec<(i64, f64)>) -> Metric {
    let latest = pts.last().map(|x| x.1);
    let v = latest.unwrap_or(0.0);
    let (state, summary) = if v < 10.0 {
        ("watch", format!("Libero solo il {v:.0}%: sotto il 10% Windows e i programmi rallentano. Libera spazio da «Fai spazio»."))
    } else if v < 15.0 {
        ("watch", format!("Libero il {v:.0}%: conviene non scendere sotto il 10%."))
    } else {
        ("ok", format!("Libero il {v:.0}%."))
    };
    Metric { id: id.into(), title: format!("Spazio libero su {mount}"), unit: "%".into(), points: downsample(&pts, 120), latest, state: state.into(), summary, caveat: None }
}

fn battery_metric(pts: Vec<(i64, f64)>, now: i64) -> Metric {
    let latest = pts.last().map(|x| x.1);
    let v = latest.unwrap_or(0.0);
    let first = pts.first().copied().unwrap_or((now, v));
    let span = days_between(first.0, now);
    let level = if v >= 80.0 {
        ("ok", format!("La batteria tiene il {v:.0}% della capacità con cui è nata: in buona forma."))
    } else if v >= 60.0 {
        ("watch", format!("La batteria tiene il {v:.0}% della capacità originale: è consumata e dura meno di prima. Si usa ancora."))
    } else {
        ("watch", format!("La batteria tiene solo il {v:.0}% della capacità originale: dura poco. Valuta la sostituzione."))
    };
    let mut summary = level.1;
    if pts.len() >= 2 && span >= 30 && first.1 > v {
        summary.push_str(&format!(" Era {:.0}% {} giorni fa.", first.1, span));
    }
    Metric {
        id: BAT_HEALTH.into(),
        title: "Salute della batteria".into(),
        unit: "%".into(),
        points: downsample(&pts, 120),
        latest,
        state: level.0.into(),
        summary,
        caveat: Some("Le fasce (80% e 60%) sono scelte di Cobalto, non del produttore. La capacità è quella che Windows legge dalla batteria.".into()),
    }
}

fn boot_metric(pts: Vec<(i64, f64)>, now: i64) -> Metric {
    let latest = pts.last().map(|x| x.1);
    let (rec, bef, nr, nb) = compare(&pts, now, 30, 90);
    let (state, summary) = match (rec, bef) {
        (Some(r), Some(b)) if nr >= 3 && nb >= 3 => {
            if r >= b * 1.25 && r - b >= 10.0 {
                ("watch", format!("L'avvio è più lento di prima: circa {r:.0} secondi contro {b:.0}. Guarda i programmi all'avvio."))
            } else {
                ("ok", format!("Avvio di circa {r:.0} secondi, come prima (circa {b:.0})."))
            }
        }
        _ => ("info", format!("Ultimo avvio: circa {:.0} secondi. Per confrontare servono almeno tre avvii recenti e tre più vecchi.", latest.unwrap_or(0.0))),
    };
    Metric {
        id: BOOT_SECS.into(),
        title: "Tempo di avvio di Windows".into(),
        unit: "s".into(),
        points: downsample(&pts, 120),
        latest,
        state: state.into(),
        summary,
        caveat: Some("Il tempo lo misura Windows stesso e lo scrive nel suo registro eventi: Cobalto lo legge soltanto.".into()),
    }
}

/// Costruisce la pagina «Nel tempo» da quello che c'è nel database.
pub fn build(db: &Db, now: i64, has_battery: Option<bool>, cpu_temp_available: bool) -> Result<Trends> {
    let since = now - KEEP_DAYS * DAY_MS;
    let mut metrics = Vec::new();
    let mut missing = Vec::new();
    let mut first: Option<i64> = None;
    let mut note_first = |p: &[(i64, f64)]| {
        if let Some(f) = p.first() {
            first = Some(first.map_or(f.0, |x: i64| x.min(f.0)));
        }
    };

    for (key, title, judge) in [(CPU_IDLE, "CPU a riposo", true), (CPU_LOAD, "CPU sotto sforzo", false), (GPU_IDLE, "Scheda video a riposo", true), (GPU_LOAD, "Scheda video sotto sforzo", false)] {
        let p = series(db, key, since)?;
        if p.is_empty() {
            continue;
        }
        note_first(&p);
        metrics.push(temp_metric(key, title, p, now, judge));
    }
    if series(db, CPU_IDLE, since)?.is_empty() {
        missing.push(if cpu_temp_available {
            "Temperatura della CPU: ancora nessuna misura a riposo. Ne serve una finestra di dieci minuti con il PC fermo e Cobalto aperto.".to_string()
        } else {
            "Temperatura della CPU: non disponibile su questo PC (servono i sensori avanzati: vedi Impostazioni → Sensori), quindi non la registro.".to_string()
        });
    }

    for key in keys_with_prefix(db, DISK_WEAR)? {
        let p = series(db, &key, since)?;
        note_first(&p);
        let name = key.strip_prefix(DISK_WEAR).unwrap_or(&key).split_once(':').map(|x| x.1).unwrap_or("disco").to_string();
        metrics.push(wear_metric(&key, format!("Usura del disco «{name}»"), p, now));
    }
    for key in keys_with_prefix(db, VOL_FREE)? {
        let p = series(db, &key, since)?;
        note_first(&p);
        let mount = key.strip_prefix(VOL_FREE).unwrap_or(&key).to_string();
        metrics.push(free_metric(&key, &mount, p));
    }
    let bat = series(db, BAT_HEALTH, since)?;
    if !bat.is_empty() {
        note_first(&bat);
        metrics.push(battery_metric(bat, now));
        let cyc = series(db, BAT_CYCLES, since)?;
        if let Some(c) = cyc.last() {
            metrics.push(Metric {
                id: BAT_CYCLES.into(),
                title: "Cicli di carica della batteria".into(),
                unit: "cicli".into(),
                points: downsample(&cyc, 120),
                latest: Some(c.1),
                state: "info".into(),
                summary: format!("{:.0} cicli di carica completi finora.", c.1),
                caveat: Some("Non tutte le batterie dichiarano i cicli a Windows.".into()),
            });
        }
    } else if has_battery == Some(true) {
        missing.push("Batteria: Windows non ha dato capacità e capacità di progetto, quindi non posso calcolarne la salute.".to_string());
    }
    let boots = series(db, BOOT_SECS, since)?;
    if !boots.is_empty() {
        note_first(&boots);
        metrics.push(boot_metric(boots, now));
    } else {
        missing.push("Tempo di avvio: Windows non ha dato nessun avvio misurato (può servire avviare Cobalto come amministratore).".to_string());
    }
    Ok(Trends { metrics, missing, first_ms: first, generated_ms: now })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{GpuLive, Sensor};

    fn sample(ts: i64, cpu: f64, cpu_t: Option<f64>, gpu_util: Option<f64>, gpu_t: Option<f64>) -> LiveSample {
        let mut s = LiveSample { ts_ms: ts, cpu_pct: cpu, ..Default::default() };
        if let Some(t) = cpu_t {
            s.cpu_temp_c = Sensor { value: Some(t), ..Default::default() };
        }
        if gpu_t.is_some() || gpu_util.is_some() {
            s.gpus = vec![GpuLive { util_pct: gpu_util, temp_c: gpu_t, ..Default::default() }];
        }
        s
    }

    /// Alimenta il registratore con `secs` secondi di campioni identici.
    fn run(r: &ThermalRecorder, start: i64, secs: i64, cpu: f64, cpu_t: Option<f64>) -> Vec<(&'static str, f64)> {
        let mut out = vec![];
        for i in 0..secs {
            out.extend(r.feed(&sample(start + i * 1000, cpu, cpu_t, None, None)));
        }
        out
    }

    #[test]
    fn idle_window_records_median_temperature() {
        let r = ThermalRecorder::default();
        let out = run(&r, 0, 601, 3.0, Some(41.0));
        assert_eq!(out, vec![(CPU_IDLE, 41.0)]);
    }

    #[test]
    fn busy_window_is_load_and_mixed_window_records_nothing() {
        let r = ThermalRecorder::default();
        assert_eq!(run(&r, 0, 601, 90.0, Some(78.0)), vec![(CPU_LOAD, 78.0)]);
        let r = ThermalRecorder::default();
        // Carico medio (30%): né a riposo né sotto sforzo.
        assert!(run(&r, 0, 601, 30.0, Some(55.0)).is_empty());
    }

    #[test]
    fn missing_sensor_records_nothing() {
        let r = ThermalRecorder::default();
        assert!(run(&r, 0, 601, 2.0, None).is_empty());
        // Sensore presente solo per metà della finestra: non basta.
        let r = ThermalRecorder::default();
        let mut out = vec![];
        for i in 0..601 {
            out.extend(r.feed(&sample(i * 1000, 2.0, if i < 200 { Some(40.0) } else { None }, None, None)));
        }
        assert!(out.is_empty());
    }

    #[test]
    fn idle_with_a_spike_is_not_idle() {
        let r = ThermalRecorder::default();
        let mut out = vec![];
        for i in 0..601 {
            let cpu = if i == 100 { 95.0 } else { 2.0 };
            out.extend(r.feed(&sample(i * 1000, cpu, Some(40.0), None, None)));
        }
        assert!(out.is_empty(), "un picco al 95% non è un riposo");
    }

    #[test]
    fn gpu_idle_and_load() {
        let r = ThermalRecorder::default();
        let mut out = vec![];
        for i in 0..601 {
            out.extend(r.feed(&sample(i * 1000, 5.0, None, Some(2.0), Some(36.0))));
        }
        assert_eq!(out, vec![(GPU_IDLE, 36.0)]);
        let r = ThermalRecorder::default();
        let mut out = vec![];
        for i in 0..601 {
            out.extend(r.feed(&sample(i * 1000, 5.0, None, Some(97.0), Some(71.0))));
        }
        assert_eq!(out, vec![(GPU_LOAD, 71.0)]);
    }

    #[test]
    fn storage_spacing_and_pruning() {
        let db = Db::open_in_memory().unwrap();
        assert!(add_spaced(&db, "k", 1_000_000_000_000, 40.0, TEMP_GAP_MS).unwrap());
        assert!(!add_spaced(&db, "k", 1_000_000_000_000 + 60_000, 41.0, TEMP_GAP_MS).unwrap(), "meno di un'ora dopo: non si scrive");
        assert!(add_spaced(&db, "k", 1_000_000_000_000 + 2 * 3_600_000, 42.0, TEMP_GAP_MS).unwrap());
        assert_eq!(series(&db, "k", 0).unwrap().len(), 2);
        add(&db, "k", 5, f64::NAN).unwrap();
        assert_eq!(series(&db, "k", 0).unwrap().len(), 2, "un NaN non si scrive");
        let removed = prune(&db, 1_000_000_000_000 + 1000 * DAY_MS).unwrap();
        assert_eq!(removed, 2);
    }

    fn fill(db: &Db, key: &str, now: i64, from_days_ago: i64, to_days_ago: i64, step_days: i64, v: impl Fn(i64) -> f64) {
        let mut d = from_days_ago;
        while d >= to_days_ago {
            add(db, key, now - d * DAY_MS, v(d)).unwrap();
            d -= step_days;
        }
    }

    #[test]
    fn idle_temperature_rise_is_flagged_only_with_enough_data() {
        let now = 1_800_000_000_000;
        // Pochi dati: nessun giudizio.
        let db = Db::open_in_memory().unwrap();
        fill(&db, CPU_IDLE, now, 5, 0, 1, |_| 50.0);
        let t = build(&db, now, None, true).unwrap();
        let m = t.metrics.iter().find(|m| m.id == CPU_IDLE).unwrap();
        assert_eq!(m.state, "waiting", "{}", m.summary);

        // Tre mesi stabili a 38 °C, poi un mese a 47 °C: +9 °C.
        let db = Db::open_in_memory().unwrap();
        fill(&db, CPU_IDLE, now, 100, 31, 3, |_| 38.0);
        fill(&db, CPU_IDLE, now, 29, 0, 2, |_| 47.0);
        let t = build(&db, now, None, true).unwrap();
        let m = t.metrics.iter().find(|m| m.id == CPU_IDLE).unwrap();
        assert_eq!(m.state, "watch", "{}", m.summary);
        assert!(m.summary.contains("9 °C"), "{}", m.summary);
        assert!(m.caveat.as_deref().unwrap().contains("stanza"), "la stagione va sempre dichiarata");

        // Variazione piccola: stabile.
        let db = Db::open_in_memory().unwrap();
        fill(&db, CPU_IDLE, now, 100, 31, 3, |_| 38.0);
        fill(&db, CPU_IDLE, now, 29, 0, 2, |_| 40.0);
        let m = build(&db, now, None, true).unwrap().metrics.into_iter().find(|m| m.id == CPU_IDLE).unwrap();
        assert_eq!(m.state, "ok", "{}", m.summary);

        // Solo dati recenti ma molti: non c'è un «prima» da confrontare.
        let db = Db::open_in_memory().unwrap();
        fill(&db, CPU_IDLE, now, 29, 0, 2, |_| 47.0);
        let m = build(&db, now, None, true).unwrap().metrics.into_iter().find(|m| m.id == CPU_IDLE).unwrap();
        assert_eq!(m.state, "info", "{}", m.summary);
    }

    #[test]
    fn load_temperatures_are_never_judged() {
        let now = 1_800_000_000_000;
        let db = Db::open_in_memory().unwrap();
        fill(&db, CPU_LOAD, now, 100, 31, 3, |_| 60.0);
        fill(&db, CPU_LOAD, now, 29, 0, 2, |_| 85.0);
        let m = build(&db, now, None, true).unwrap().metrics.into_iter().find(|m| m.id == CPU_LOAD).unwrap();
        assert_eq!(m.state, "info");
    }

    #[test]
    fn disk_wear_rate() {
        let now = 1_800_000_000_000;
        let db = Db::open_in_memory().unwrap();
        let key = format!("{DISK_WEAR}0:Samsung SSD 980");
        fill(&db, &key, now, 120, 0, 10, |d| 2.0 + (120 - d) as f64 / 30.0 * 1.5);
        let t = build(&db, now, None, true).unwrap();
        let m = t.metrics.iter().find(|m| m.id == key).unwrap();
        assert!(m.title.contains("Samsung SSD 980") && !m.title.contains("0:"), "{}", m.title);
        assert_eq!(m.state, "watch", "{}", m.summary);
        // Quasi ferma.
        let db = Db::open_in_memory().unwrap();
        fill(&db, &key, now, 120, 0, 10, |d| 2.0 + (120 - d) as f64 / 120.0 * 0.4);
        let m = build(&db, now, None, true).unwrap().metrics.into_iter().find(|m| m.id == key).unwrap();
        assert_eq!(m.state, "ok", "{}", m.summary);
        // Una sola misura: nessuna tendenza.
        let db = Db::open_in_memory().unwrap();
        add(&db, &key, now, 3.0).unwrap();
        let m = build(&db, now, None, true).unwrap().metrics.into_iter().find(|m| m.id == key).unwrap();
        assert_eq!(m.state, "waiting");
    }

    #[test]
    fn battery_levels_and_boot_time() {
        let now = 1_800_000_000_000;
        let db = Db::open_in_memory().unwrap();
        record_battery(&db, Some(91.0), Some(120), now).unwrap();
        let t = build(&db, now, Some(true), true).unwrap();
        assert_eq!(t.metrics.iter().find(|m| m.id == BAT_HEALTH).unwrap().state, "ok");
        assert!(t.metrics.iter().any(|m| m.id == BAT_CYCLES));
        let db = Db::open_in_memory().unwrap();
        record_battery(&db, Some(55.0), None, now).unwrap();
        let m = build(&db, now, Some(true), true).unwrap().metrics.into_iter().find(|m| m.id == BAT_HEALTH).unwrap();
        assert_eq!(m.state, "watch");
        assert!(m.summary.contains("sostituzione"));
        // Portatile senza dati di batteria: lo dice, non inventa.
        let db = Db::open_in_memory().unwrap();
        let t = build(&db, now, Some(true), true).unwrap();
        assert!(t.missing.iter().any(|m| m.contains("Batteria")));
        // Desktop: nessun avviso sulla batteria.
        let t = build(&db, now, Some(false), true).unwrap();
        assert!(!t.missing.iter().any(|m| m.contains("Batteria")));

        // Avvio più lento: da 30 s a 50 s.
        let db = Db::open_in_memory().unwrap();
        let boots: Vec<(i64, f64)> = (0..5).map(|i| (now - (60 + i * 5) * DAY_MS, 30.0)).chain((0..5).map(|i| (now - (3 + i * 4) * DAY_MS, 50.0))).collect();
        record_boots(&db, &boots).unwrap();
        record_boots(&db, &boots).unwrap();
        assert_eq!(series(&db, BOOT_SECS, 0).unwrap().len(), 10, "lo stesso avvio letto due volte non si duplica");
        let m = build(&db, now, None, true).unwrap().metrics.into_iter().find(|m| m.id == BOOT_SECS).unwrap();
        assert_eq!(m.state, "watch", "{}", m.summary);
        // Valori impossibili si scartano.
        record_boots(&db, &[(now, 0.0), (now + 1, 99999.0)]).unwrap();
        assert_eq!(series(&db, BOOT_SECS, 0).unwrap().len(), 10);
    }

    #[test]
    fn boot_output_is_parsed_even_with_a_single_object() {
        use serde_json::json;
        assert_eq!(parse_boots(&json!({"ok": true, "boots": [{"ts": 10, "boot_ms": 25000.0}, {"ts": 20, "boot_ms": 31000}]})), vec![(10, 25.0), (20, 31.0)]);
        assert_eq!(parse_boots(&json!({"boots": {"ts": 10, "boot_ms": 25000}})), vec![(10, 25.0)]);
        assert!(parse_boots(&json!({"ok": false, "boots": []})).is_empty());
        assert!(parse_boots(&json!({})).is_empty());
    }

    #[test]
    fn missing_cpu_sensor_is_explained() {
        let db = Db::open_in_memory().unwrap();
        let t = build(&db, 1_800_000_000_000, None, false).unwrap();
        assert!(t.missing.iter().any(|m| m.contains("non disponibile") && m.contains("Sensori")));
        let t = build(&db, 1_800_000_000_000, None, true).unwrap();
        assert!(t.missing.iter().any(|m| m.contains("dieci minuti")));
        assert!(t.metrics.is_empty());
    }

    #[test]
    fn inventory_snapshot_records_wear_and_free_space() {
        use crate::model::{PhysicalDisk, Volume};
        let mut inv = Inventory::default();
        inv.disks = vec![
            PhysicalDisk { number: "0".into(), name: "Disco A".into(), wear: Some(4.0), ..Default::default() },
            PhysicalDisk { number: "1".into(), name: "Disco B".into(), wear: None, ..Default::default() },
        ];
        inv.volumes = vec![
            Volume { mount: "C:".into(), total_bytes: 1000, free_bytes: 250, removable: false, ..Default::default() },
            Volume { mount: "E:".into(), total_bytes: 1000, free_bytes: 500, removable: true, ..Default::default() },
        ];
        let db = Db::open_in_memory().unwrap();
        record_inventory(&db, &inv, 1_800_000_000_000).unwrap();
        assert_eq!(keys_with_prefix(&db, DISK_WEAR).unwrap(), vec!["disk.wear:0:Disco A".to_string()]);
        assert_eq!(keys_with_prefix(&db, VOL_FREE).unwrap(), vec!["vol.free:C:".to_string()]);
        assert_eq!(series(&db, "vol.free:C:", 0).unwrap()[0].1, 25.0);
        // Due controlli a distanza di minuti: una sola misura al giorno.
        record_inventory(&db, &inv, 1_800_000_000_000 + 600_000).unwrap();
        assert_eq!(series(&db, "vol.free:C:", 0).unwrap().len(), 1);
    }

    #[test]
    fn downsampling_keeps_last_point() {
        let p: Vec<(i64, f64)> = (0..1000).map(|i| (i, i as f64)).collect();
        let d = downsample(&p, 100);
        assert!(d.len() <= 101);
        assert_eq!(d.last().unwrap().ts, 999);
    }
}
