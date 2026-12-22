//! League of Legends: analisi dell'installazione (sola lettura) e piano di riparazione guidato.
//!
//! Cosa fa davvero:
//! * individua cartelle, impostazioni (`Config/PersistedSettings.json`, `Config/game.cfg`) e log;
//! * cerca nei log schemi di errore noti e ne riporta il testo come EVIDENZA, non come diagnosi;
//! * fa un controllo PARZIALE dei file `.wad.client` (dimensione zero / intestazione non valida);
//!   non è la verifica completa del Riot Client, che confronta gli hash con il server;
//! * propone la riparazione in ordine di invasività; non elimina mai configurazioni, account o
//!   impostazioni; la reinstallazione completa è solo l'ultimo passo e resta manuale.

use crate::cleaner;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SettingRow {
    pub source: String,
    pub section: String,
    pub name: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LolSettings {
    pub rows: Vec<SettingRow>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// 0 = schermo intero, 1 = finestra, 2 = senza bordi
    pub window_mode: Option<u32>,
    pub window_mode_label: Option<String>,
    pub vsync: Option<bool>,
    /// Valore grezzo: il significato esatto dei codici non è documentato, quindi non si interpreta.
    pub frame_cap_raw: Option<String>,
    pub sources_found: Vec<String>,
    pub parse_errors: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LogFinding {
    pub id: String,
    pub meaning: String,
    pub count: u32,
    pub sample: String,
    pub file: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "LolIntegrity"))]
pub struct Integrity {
    pub checked: u32,
    pub problems: Vec<String>,
    pub missing_key_files: Vec<String>,
    pub truncated: bool,
    pub note: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LolReport {
    pub found: bool,
    pub install_dir: String,
    pub game_exe: Option<String>,
    pub client_exe: Option<String>,
    pub settings: LolSettings,
    pub log_files_scanned: u32,
    pub log_findings: Vec<LogFinding>,
    pub integrity: Integrity,
    pub logs_size_bytes: u64,
    pub old_logs_bytes: u64,
    pub notes: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RepairStep {
    pub id: String,
    pub title: String,
    /// "ok" | "attention" | "unknown" | "manual"
    pub status: String,
    pub detail: String,
    /// Se Cobalto può eseguire il passo da solo (con conferma).
    pub in_app_action: Option<String>,
    pub next: bool,
}

// ───────────────────────────── Impostazioni ─────────────────────────────

pub fn parse_ini(text: &str) -> Vec<(String, String, String)> {
    let mut sec = String::new();
    let mut out = Vec::new();
    for l in text.lines() {
        let t = l.trim().trim_start_matches('\u{feff}');
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') {
            sec = t[1..t.len() - 1].to_string();
        } else if let Some((k, v)) = t.split_once('=') {
            out.push((sec.clone(), k.trim().to_string(), v.trim().to_string()));
        }
    }
    out
}

pub fn parse_persisted(v: &Value) -> Vec<SettingRow> {
    let mut rows = Vec::new();
    for f in v["files"].as_array().into_iter().flatten() {
        let fname = f["name"].as_str().unwrap_or("").to_string();
        for s in f["sections"].as_array().into_iter().flatten() {
            let sname = s["name"].as_str().unwrap_or("").to_string();
            for st in s["settings"].as_array().into_iter().flatten() {
                let name = st["name"].as_str().unwrap_or("").to_string();
                let value = match &st["value"] {
                    Value::String(x) => x.clone(),
                    other => other.to_string(),
                };
                rows.push(SettingRow { source: format!("PersistedSettings.json ({fname})"), section: sname.clone(), name, value });
            }
        }
    }
    rows
}

fn find_row<'a>(rows: &'a [SettingRow], name: &str) -> Option<&'a SettingRow> {
    rows.iter().find(|r| r.name.eq_ignore_ascii_case(name))
}

pub fn read_settings(install: &Path) -> LolSettings {
    let mut s = LolSettings::default();
    let cfg = install.join("Config");
    // Prima game.cfg, poi PersistedSettings (che il client applica all'avvio e quindi prevale).
    match fs::read_to_string(cfg.join("game.cfg")) {
        Ok(t) => {
            s.sources_found.push("game.cfg".into());
            for (sec, k, v) in parse_ini(&t) {
                s.rows.push(SettingRow { source: "game.cfg".into(), section: sec, name: k, value: v });
            }
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => s.parse_errors.push(format!("game.cfg: {e}")),
        _ => {}
    }
    match fs::read_to_string(cfg.join("PersistedSettings.json")) {
        Ok(t) => match serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')) {
            Ok(v) => {
                s.sources_found.push("PersistedSettings.json".into());
                let mut rows = parse_persisted(&v);
                rows.extend(std::mem::take(&mut s.rows));
                s.rows = rows;
            }
            Err(e) => s.parse_errors.push(format!("PersistedSettings.json non è un JSON valido: {e}")),
        },
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => s.parse_errors.push(format!("PersistedSettings.json: {e}")),
        _ => {}
    }
    s.width = find_row(&s.rows, "Width").and_then(|r| r.value.parse().ok());
    s.height = find_row(&s.rows, "Height").and_then(|r| r.value.parse().ok());
    s.window_mode = find_row(&s.rows, "WindowMode").and_then(|r| r.value.parse().ok());
    s.window_mode_label = s.window_mode.map(|m| match m {
        0 => "Schermo intero".to_string(),
        1 => "Finestra".to_string(),
        2 => "Finestra senza bordi".to_string(),
        n => format!("Valore {n} (non riconosciuto)"),
    });
    s.vsync = find_row(&s.rows, "VSync").and_then(|r| match r.value.as_str() {
        "1" | "true" | "True" => Some(true),
        "0" | "false" | "False" => Some(false),
        _ => None,
    });
    s.frame_cap_raw = find_row(&s.rows, "FrameCapType").map(|r| r.value.clone());
    s
}

// ───────────────────────────── Log ─────────────────────────────

struct Pattern {
    id: &'static str,
    needles: &'static [&'static str],
    meaning: &'static str,
}

const PATTERNS: &[Pattern] = &[
    Pattern {
        id: "gpu_device_lost",
        needles: &["device lost", "device removed", "device_removed", "dxgi_error_device"],
        meaning: "Il driver video ha perso il contatto con la scheda (di solito dopo un blocco o un reset del driver).",
    },
    Pattern { id: "out_of_memory", needles: &["out of memory", "outofmemory", "bad_alloc", "not enough memory"], meaning: "È stata segnalata memoria esaurita." },
    Pattern { id: "corruption", needles: &["checksum mismatch", "hash mismatch", "corrupt", "invalid signature"], meaning: "Sono segnalati file danneggiati o non corrispondenti." },
    Pattern { id: "crash", needles: &["unhandled exception", "access violation", "fatal error", "crash report", "minidump"], meaning: "Sono registrati arresti anomali del gioco o del client." },
    Pattern { id: "disk_error", needles: &["disk full", "no space left", "failed to write", "sharing violation"], meaning: "Sono segnalati problemi di scrittura sul disco." },
    Pattern { id: "network", needles: &["connection lost", "timed out", "packet loss", "disconnected"], meaning: "Sono segnalati problemi di rete (non influiscono sugli FPS, ma sul ritardo)." },
];

fn recent_files(dir: &Path, depth: u32, out: &mut Vec<(PathBuf, SystemTime)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
        if m.file_type().is_symlink() {
            continue;
        }
        if m.is_dir() && depth < 3 {
            recent_files(&e.path(), depth + 1, out);
        } else if m.is_file() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.ends_with(".log") || name.ends_with(".txt") {
                out.push((e.path(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
            }
        }
    }
}

pub fn scan_logs(install: &Path, max_files: usize) -> (u32, Vec<LogFinding>) {
    let mut files = Vec::new();
    recent_files(&install.join("Logs"), 0, &mut files);
    files.sort_by_key(|f| std::cmp::Reverse(f.1));
    files.truncate(max_files);
    let mut found: BTreeMap<&'static str, LogFinding> = BTreeMap::new();
    let scanned = files.len() as u32;
    for (path, _) in files {
        let Ok(mut f) = fs::File::open(&path) else { continue };
        let mut buf = Vec::new();
        // Al massimo 4 MB per file: i log recenti stanno in coda, ma qui basta una lettura limitata.
        let _ = (&mut f).take(4 * 1024 * 1024).read_to_end(&mut buf);
        let text = String::from_utf8_lossy(&buf);
        for line in text.lines() {
            let low = line.to_lowercase();
            for p in PATTERNS {
                if p.needles.iter().any(|n| low.contains(n)) {
                    let e = found.entry(p.id).or_insert_with(|| LogFinding {
                        id: p.id.into(),
                        meaning: p.meaning.into(),
                        count: 0,
                        sample: line.trim().chars().take(200).collect(),
                        file: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                    });
                    e.count += 1;
                }
            }
        }
    }
    (scanned, found.into_values().collect())
}

// ───────────────────────────── Integrità parziale ─────────────────────────────

pub fn check_integrity(install: &Path, max_files: u32, limit: Duration) -> Integrity {
    let mut i = Integrity {
        note: "Controllo PARZIALE: cerca file vuoti o con intestazione non valida. Non sostituisce la verifica del Riot Client, che confronta ogni file con il server.".into(),
        ..Default::default()
    };
    for key in ["LeagueClient.exe", "Game/League of Legends.exe"] {
        if !install.join(key).is_file() {
            i.missing_key_files.push(key.into());
        }
    }
    let started = Instant::now();
    let mut stack = vec![install.join("Game").join("DATA")];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            if started.elapsed() > limit || i.checked >= max_files {
                i.truncated = true;
                return i;
            }
            let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                stack.push(e.path());
            } else if e.file_name().to_string_lossy().to_lowercase().ends_with(".wad.client") {
                i.checked += 1;
                let name = e.file_name().to_string_lossy().to_string();
                if m.len() == 0 {
                    i.problems.push(format!("{name}: file vuoto"));
                    continue;
                }
                let mut head = [0u8; 2];
                match fs::File::open(e.path()).and_then(|mut f| f.read_exact(&mut head)) {
                    Ok(_) if &head == b"RW" => {}
                    Ok(_) => i.problems.push(format!("{name}: intestazione non valida")),
                    Err(err) => i.problems.push(format!("{name}: non leggibile ({err})")),
                }
            }
        }
    }
    i
}

// ───────────────────────────── Analisi complessiva ─────────────────────────────

pub fn analyze(install_dir: &str) -> LolReport {
    let install = PathBuf::from(install_dir);
    let mut r = LolReport { install_dir: install_dir.into(), ..Default::default() };
    if install_dir.is_empty() || !install.is_dir() {
        r.notes.push("League of Legends non risulta installato nelle cartelle note (Riot Client e cartella predefinita).".into());
        return r;
    }
    r.found = true;
    let game = install.join("Game").join("League of Legends.exe");
    let client = install.join("LeagueClient.exe");
    r.game_exe = game.is_file().then(|| game.to_string_lossy().to_string());
    r.client_exe = client.is_file().then(|| client.to_string_lossy().to_string());
    r.settings = read_settings(&install);
    let (n, f) = scan_logs(&install, 25);
    r.log_files_scanned = n;
    r.log_findings = f;
    r.integrity = check_integrity(&install, 4000, Duration::from_secs(12));
    let logs = install.join("Logs");
    r.logs_size_bytes = cleaner::scan(&logs, Duration::ZERO, Duration::from_secs(5)).bytes;
    r.old_logs_bytes = cleaner::scan(&logs, Duration::from_secs(14 * 86_400), Duration::from_secs(5)).bytes;
    if r.settings.sources_found.is_empty() {
        r.notes.push("Nessun file di impostazioni trovato in Config: potrebbe non essere mai stato avviato il gioco.".into());
    }
    r
}

/// Elimina SOLO i log più vecchi di 14 giorni della cartella `Logs` di LoL. Il gioco non deve
/// essere in esecuzione.
pub fn clean_old_logs(install_dir: &str, game_running: bool) -> anyhow::Result<cleaner::CleanResult> {
    if game_running {
        anyhow::bail!("Chiudi League of Legends e il Riot Client prima di pulire i log.");
    }
    let logs = Path::new(install_dir).join("Logs");
    if !logs.is_dir() {
        anyhow::bail!("Cartella dei log non trovata.");
    }
    Ok(cleaner::clean(&logs, Duration::from_secs(14 * 86_400), Duration::from_secs(60)))
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RiotProcs {
    pub running: Vec<(String, u32)>,
    pub notes: Vec<String>,
}

pub fn check_processes(running: &[(String, u32)]) -> RiotProcs {
    let names = [
        "riotclientservices.exe",
        "riotclientux.exe",
        "riotclientuxrender.exe",
        "leagueclient.exe",
        "leagueclientux.exe",
        "leagueclientuxrender.exe",
        "league of legends.exe",
        "vgc.exe",
        "vgtray.exe",
    ];
    let mut p = RiotProcs::default();
    for (n, c) in running {
        if names.contains(&n.to_lowercase().as_str()) {
            p.running.push((n.clone(), *c));
        }
    }
    if let Some((_, c)) = p.running.iter().find(|(n, _)| n.eq_ignore_ascii_case("RiotClientServices.exe")) {
        if *c > 1 {
            p.notes.push(format!("RiotClientServices.exe ha {c} istanze: se il client non si apre o resta bloccato, chiuderle tutte e riavviarlo spesso risolve."));
        }
    }
    if !p.running.iter().any(|(n, _)| n.eq_ignore_ascii_case("vgc.exe")) {
        p.notes.push("Il servizio anti-cheat Vanguard (vgc.exe) non risulta in esecuzione: è normale se non giochi a VALORANT.".into());
    }
    p
}

/// Piano di riparazione in ordine di invasività crescente. Non esegue nulla.
pub fn repair_plan(r: &LolReport, procs: &RiotProcs, game_running: bool) -> Vec<RepairStep> {
    let mut steps: Vec<RepairStep> = Vec::new();
    let step = |id: &str, title: &str, status: &str, detail: String, action: Option<&str>| RepairStep {
        id: id.into(),
        title: title.into(),
        status: status.into(),
        detail,
        in_app_action: action.map(String::from),
        next: false,
    };
    if !r.found {
        return vec![step("install", "Installazione non trovata", "unknown", "Apri il Riot Client almeno una volta: Cobalto cerca l'installazione dai suoi file.".into(), None)];
    }
    steps.push(step(
        "diagnose",
        "1. Diagnosi iniziale",
        "ok",
        "Esegui il registratore di sessione durante una partita: i risultati indicano se il problema è termico, di carico o di software.".into(),
        None,
    ));
    let dup = procs.notes.iter().any(|n| n.contains("istanze"));
    steps.push(step(
        "processes",
        "2. Controllo dei processi Riot",
        if dup { "attention" } else { "ok" },
        if procs.running.is_empty() {
            "Nessun processo Riot in esecuzione ora.".into()
        } else {
            format!("In esecuzione: {}.{}", procs.running.iter().map(|(n, c)| format!("{n} ×{c}")).collect::<Vec<_>>().join(", "), procs.notes.iter().map(|n| format!(" {n}")).collect::<String>())
        },
        None,
    ));
    let cfg_bad = !r.settings.parse_errors.is_empty();
    steps.push(step(
        "config",
        "3. Controllo delle impostazioni",
        if cfg_bad {
            "attention"
        } else if r.settings.sources_found.is_empty() {
            "unknown"
        } else {
            "ok"
        },
        if cfg_bad { r.settings.parse_errors.join("; ") } else { format!("Letti: {}. Nulla viene modificato o cancellato.", r.settings.sources_found.join(", ")) },
        None,
    ));
    let integ_bad = !r.integrity.problems.is_empty() || !r.integrity.missing_key_files.is_empty();
    steps.push(step(
        "integrity",
        "4. Verifica dei file",
        if integ_bad { "attention" } else { "ok" },
        if integ_bad {
            format!(
                "{} problemi su {} file controllati. {}",
                r.integrity.problems.len() + r.integrity.missing_key_files.len(),
                r.integrity.checked,
                r.integrity.problems.iter().chain(r.integrity.missing_key_files.iter()).take(3).cloned().collect::<Vec<_>>().join("; ")
            )
        } else {
            format!("Nessuna anomalia su {} file controllati{}. {}", r.integrity.checked, if r.integrity.truncated { " (controllo interrotto per limite di tempo)" } else { "" }, r.integrity.note)
        },
        None,
    ));
    steps.push(step("client_repair", "5. Riparazione dal Riot Client", if integ_bad || r.log_findings.iter().any(|f| f.id == "corruption") { "attention" } else { "manual" }, "Apri il Riot Client > icona del tuo profilo > Impostazioni > League of Legends > «Avvia riparazione completa». È la verifica ufficiale: confronta i file con il server e riscarica solo quelli danneggiati. Cobalto può aprire il client, ma il comando di riparazione si dà da lì.".into(), Some("open_riot_client")));
    steps.push(step(
        "clean_logs",
        "6. Pulizia dei soli log vecchi",
        if r.old_logs_bytes > 0 { "manual" } else { "ok" },
        format!(
            "Log più vecchi di 14 giorni: {} KB. Vengono eliminati solo quelli; mai configurazioni, account o impostazioni di gioco.{}",
            r.old_logs_bytes / 1024,
            if game_running { " Chiudi prima il gioco." } else { "" }
        ),
        if r.old_logs_bytes > 0 { Some("clean_logs") } else { None },
    ));
    steps.push(step("reinstall", "7. Reinstallazione completa (ultima risorsa)", "manual", "Solo se i passi precedenti non bastano e le prove indicano file o client danneggiati. Cobalto non disinstalla nulla: si fa da Impostazioni di Windows > App, dopo aver salvato eventuali impostazioni personalizzate.".into(), None));
    if let Some(first) = steps.iter_mut().find(|s| s.status == "attention") {
        first.next = true;
    }
    steps
}

/// Percorso del Riot Client dal file `RiotClientInstalls.json` (`rc_live` o `rc_default`).
pub fn riot_client_path(program_data: &Path) -> Option<PathBuf> {
    let t = fs::read_to_string(program_data.join("Riot Games").join("RiotClientInstalls.json")).ok()?;
    let v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
    let p = v["rc_live"].as_str().or_else(|| v["rc_default"].as_str())?;
    let path = PathBuf::from(p.replace('/', "\\"));
    (path.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("RiotClientServices.exe")).unwrap_or(false) && path.is_file()).then_some(path)
}

/// Apre il Riot Client sul prodotto League of Legends (non avvia la riparazione).
pub fn open_riot_client(program_data: &Path, is_admin: bool) -> anyhow::Result<()> {
    let exe = riot_client_path(program_data).ok_or_else(|| anyhow::anyhow!("Riot Client non trovato nei file di installazione di Riot."))?;
    if is_admin {
        // Il percorso viene da un file che non è protetto: non si avvia con i diritti di amministratore. Esplora file lo apre
        // con quelli normali dell'utente (senza opzioni: si apre la pagina iniziale del client).
        std::process::Command::new(crate::paths::system_exe("explorer.exe")).arg(exe).spawn()?;
        return Ok(());
    }
    let mut c = std::process::Command::new(exe);
    c.arg("--launch-product=league_of_legends").arg("--launch-patchline=live");
    crate::ps::hide_window(&mut c);
    c.spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("Riot Games").join("League of Legends");
        fs::create_dir_all(root.join("Config")).unwrap();
        fs::create_dir_all(root.join("Game").join("DATA").join("FINAL")).unwrap();
        fs::create_dir_all(root.join("Logs").join("GameLogs")).unwrap();
        fs::write(root.join("LeagueClient.exe"), b"x").unwrap();
        fs::write(root.join("Game").join("League of Legends.exe"), b"x").unwrap();
        fs::write(root.join("Config").join("game.cfg"), "[General]\nWidth=1920\nHeight=1080\nWindowMode=2\nVSync=0\n[Performance]\nFrameCapType=3\n").unwrap();
        fs::write(
            root.join("Config").join("PersistedSettings.json"),
            r#"{"files":[{"name":"Config/game.cfg","sections":[{"name":"General","settings":[{"name":"WindowMode","value":"1"},{"name":"VSync","value":"1"}]}]}]}"#,
        )
        .unwrap();
        let wad = root.join("Game").join("DATA").join("FINAL");
        fs::File::create(wad.join("Buono.wad.client")).unwrap().write_all(b"RW\x03\x00....").unwrap();
        fs::File::create(wad.join("Vuoto.wad.client")).unwrap();
        fs::File::create(wad.join("Rotto.wad.client")).unwrap().write_all(b"ZZ garbage").unwrap();
        (d, root)
    }

    #[test]
    fn settings_prefer_persisted_values_and_keep_raw_frame_cap() {
        let (_d, root) = fixture();
        let s = read_settings(&root);
        assert_eq!((s.width, s.height), (Some(1920), Some(1080)));
        assert_eq!(s.window_mode, Some(1), "PersistedSettings prevale su game.cfg");
        assert_eq!(s.window_mode_label.as_deref(), Some("Finestra"));
        assert_eq!(s.vsync, Some(true));
        assert_eq!(s.frame_cap_raw.as_deref(), Some("3"), "il codice del limite FPS non viene interpretato");
        assert!(s.parse_errors.is_empty());
    }

    #[test]
    fn broken_json_is_reported_not_hidden() {
        let (_d, root) = fixture();
        fs::write(root.join("Config").join("PersistedSettings.json"), "{ non json").unwrap();
        let s = read_settings(&root);
        assert!(s.parse_errors[0].contains("PersistedSettings.json"));
        assert_eq!(s.window_mode, Some(2), "i valori di game.cfg restano leggibili");
    }

    #[test]
    fn partial_integrity_flags_empty_and_bad_header_files_only() {
        let (_d, root) = fixture();
        let i = check_integrity(&root, 100, Duration::from_secs(5));
        assert_eq!(i.checked, 3);
        assert_eq!(i.problems.len(), 2);
        assert!(i.problems.iter().any(|p| p.contains("Vuoto") && p.contains("vuoto")));
        assert!(i.problems.iter().any(|p| p.contains("Rotto") && p.contains("intestazione")));
        assert!(i.missing_key_files.is_empty());
        assert!(i.note.contains("PARZIALE"));
    }

    #[test]
    fn logs_findings_are_evidence_with_sample_and_count() {
        let (_d, root) = fixture();
        fs::write(root.join("Logs").join("GameLogs").join("r3d.log"), "ok\nERROR DXGI_ERROR_DEVICE_REMOVED\nwarning\nout of memory while loading\nDevice Lost again\n").unwrap();
        let (n, f) = scan_logs(&root, 10);
        assert_eq!(n, 1);
        let dev = f.iter().find(|x| x.id == "gpu_device_lost").unwrap();
        assert_eq!(dev.count, 2);
        assert!(dev.sample.contains("DEVICE_REMOVED"));
        assert!(f.iter().any(|x| x.id == "out_of_memory"));
        assert!(!f.iter().any(|x| x.id == "corruption"), "nessuna prova inventata");
    }

    #[test]
    fn repair_plan_is_progressive_and_marks_first_attention_step() {
        let (_d, root) = fixture();
        let r = analyze(&root.to_string_lossy());
        assert!(r.found);
        let p = repair_plan(&r, &RiotProcs::default(), false);
        let ids: Vec<&str> = p.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["diagnose", "processes", "config", "integrity", "client_repair", "clean_logs", "reinstall"]);
        assert_eq!(p.iter().filter(|s| s.next).count(), 1);
        assert_eq!(p.iter().find(|s| s.next).unwrap().id, "integrity");
        assert_eq!(p.last().unwrap().in_app_action, None, "la reinstallazione non è mai automatica");
    }

    #[test]
    fn clean_old_logs_only_deletes_old_logs_and_never_configs() {
        let (_d, root) = fixture();
        let old = root.join("Logs").join("GameLogs").join("vecchio.log");
        let new = root.join("Logs").join("GameLogs").join("nuovo.log");
        fs::write(&old, "x").unwrap();
        fs::write(&new, "x").unwrap();
        fs::File::options().write(true).open(&old).unwrap().set_modified(SystemTime::now() - Duration::from_secs(30 * 86_400)).unwrap();
        assert!(clean_old_logs(&root.to_string_lossy(), true).is_err(), "con il gioco aperto non si pulisce");
        let r = clean_old_logs(&root.to_string_lossy(), false).unwrap();
        assert_eq!(r.deleted_files, 1);
        assert!(!old.exists() && new.exists());
        assert!(root.join("Config").join("game.cfg").exists() && root.join("Config").join("PersistedSettings.json").exists());
    }

    #[test]
    fn missing_install_is_reported_plainly() {
        let r = analyze("");
        assert!(!r.found && !r.notes.is_empty());
        assert_eq!(repair_plan(&r, &RiotProcs::default(), false).len(), 1);
    }

    #[test]
    fn duplicate_riot_services_are_flagged() {
        let p = check_processes(&[("RiotClientServices.exe".into(), 3), ("chrome.exe".into(), 9)]);
        assert_eq!(p.running.len(), 1);
        assert!(p.notes.iter().any(|n| n.contains("3 istanze")));
    }
}
