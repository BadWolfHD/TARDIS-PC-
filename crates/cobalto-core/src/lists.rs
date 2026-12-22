//! Elenchi di sistema (avvio, servizi, applicazioni) letti in sola lettura e arricchiti con
//! la classificazione informativa. Nessuna modifica avviene qui.

use crate::lenient::{lb, lf, ls, lu, lv};
use crate::processes;
use crate::ps::{scripts, Runner};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct StartupEntry {
    #[serde(deserialize_with = "ls::deserialize")]
    pub id: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub name: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub command: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub exe: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub scope: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub location: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub approved_path: String,
    #[serde(deserialize_with = "lb::deserialize")]
    pub enabled: Option<bool>,
    #[serde(deserialize_with = "ls::deserialize")]
    pub publisher: String,
    #[serde(deserialize_with = "lb::deserialize")]
    pub exists: Option<bool>,
    #[serde(deserialize_with = "lu::deserialize")]
    pub size: Option<u64>,
    #[serde(deserialize_with = "ls::deserialize")]
    pub kind: String,
    // arricchimento
    pub class: String,
    pub class_label: String,
    pub note: String,
    pub candidate: bool,
    pub candidate_reason: String,
    pub requires_admin: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawStartup {
    #[serde(deserialize_with = "lv::deserialize")]
    items: Vec<StartupEntry>,
}

pub fn exe_name(path_or_cmd: &str) -> String {
    let exe = exe_path(path_or_cmd);
    exe.rsplit(['\\', '/']).next().unwrap_or("").to_string()
}

/// Estrae il percorso dell'eseguibile da una riga di comando (con o senza virgolette).
pub fn exe_path(cmd: &str) -> String {
    let c = cmd.trim();
    if let Some(rest) = c.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].to_string();
        }
    }
    let lower = c.to_lowercase();
    for ext in [".exe", ".bat", ".cmd", ".lnk", ".com"] {
        if let Some(i) = lower.find(ext) {
            return c[..i + ext.len()].to_string();
        }
    }
    c.to_string()
}

pub fn enrich_startup(mut e: StartupEntry) -> StartupEntry {
    if e.exe.is_empty() {
        e.exe = exe_path(&e.command);
    }
    let name = exe_name(&e.exe);
    let c = processes::classify(if name.is_empty() { &e.name } else { &name }, Some(&e.exe));
    e.class = c.id.to_string();
    e.class_label = c.label.to_string();
    e.note = c.note.to_string();
    e.requires_admin = e.scope == "machine";
    let enabled = e.enabled.unwrap_or(true);
    if enabled && e.exists == Some(false) && e.kind == "registry" {
        e.candidate = true;
        e.candidate_reason = "Il programma indicato non esiste più: la voce è orfana e non serve.".into();
    } else if enabled && matches!(c.id, "launcher" | "communication" | "overlay" | "sync" | "peripheral") {
        e.candidate = true;
        e.candidate_reason = format!("{}: di solito non serve all'avvio e rallenta l'accesso al desktop; si può aprire quando serve.", c.label);
    }
    // Mai suggerire elementi protetti.
    if matches!(c.id, "system" | "security" | "driver") {
        e.candidate = false;
        e.candidate_reason.clear();
    }
    e
}

pub fn list_startup(r: &dyn Runner) -> anyhow::Result<Vec<StartupEntry>> {
    let v = r.run_json(&scripts::STARTUP, None, Duration::from_secs(60))?;
    let raw: RawStartup = serde_json::from_value(v)?;
    let mut out: Vec<StartupEntry> = raw.items.into_iter().map(enrich_startup).collect();
    out.sort_by(|a, b| b.candidate.cmp(&a.candidate).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub struct ServiceInfo {
    #[serde(deserialize_with = "ls::deserialize")]
    pub name: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub display: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub state: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub start_mode: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub path: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub account: String,
    #[serde(deserialize_with = "lu::deserialize")]
    pub pid: Option<u64>,
    #[serde(deserialize_with = "lb::deserialize")]
    pub delayed: Option<bool>,
    // arricchimento
    pub vendor_class: String,
    pub third_party: bool,
    pub candidate: bool,
    pub reason: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawServices {
    #[serde(deserialize_with = "lv::deserialize")]
    services: Vec<ServiceInfo>,
}

pub fn enrich_service(mut s: ServiceInfo) -> ServiceInfo {
    let exe = exe_path(&s.path);
    let low = exe.to_lowercase().replace('/', "\\");
    let win = crate::paths::windir().to_string_lossy().to_lowercase().replace('/', "\\");
    let in_windows = low.starts_with(&win) || low.contains("\\windows defender\\") || low.contains("\\windowsapps\\") || low.contains("\\microsoft\\edge") || low.contains("\\microsoft shared\\");
    let c = processes::classify(&exe_name(&exe), Some(&exe));
    s.third_party = !in_windows && !exe.is_empty();
    s.vendor_class = c.id.to_string();
    let hw_vendor =
        ["nvidia", "intel", "amd", "advanced micro", "realtek", "qualcomm", "broadcom", "logitech", "razer", "corsair"].iter().any(|v| low.contains(v) || s.display.to_lowercase().contains(v));
    if s.third_party && s.start_mode.eq_ignore_ascii_case("auto") && !matches!(c.id, "system" | "security" | "driver") && !hw_vendor {
        s.candidate = true;
        s.reason = "Servizio di un programma di terze parti avviato automaticamente. Impostarlo su «Manuale» lo fa partire solo quando serve; il programma potrebbe però non aggiornarsi o non sincronizzarsi in background.".into();
    }
    s
}

pub fn list_services(r: &dyn Runner) -> anyhow::Result<Vec<ServiceInfo>> {
    let v = r.run_json(&scripts::SERVICES, None, Duration::from_secs(60))?;
    let raw: RawServices = serde_json::from_value(v)?;
    let mut out: Vec<ServiceInfo> = raw.services.into_iter().map(enrich_service).collect();
    out.sort_by(|a, b| b.candidate.cmp(&a.candidate).then(a.display.to_lowercase().cmp(&b.display.to_lowercase())));
    Ok(out)
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "AppEntry"))]
#[serde(default)]
pub struct AppInfo {
    #[serde(deserialize_with = "ls::deserialize")]
    pub name: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub version: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub publisher: String,
    #[serde(deserialize_with = "ls::deserialize")]
    pub install_date: String,
    #[serde(deserialize_with = "lf::deserialize")]
    pub size_kb: Option<f64>,
    #[serde(deserialize_with = "ls::deserialize")]
    pub location: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawApps {
    #[serde(deserialize_with = "lv::deserialize")]
    apps: Vec<AppInfo>,
}

pub fn list_apps(r: &dyn Runner) -> anyhow::Result<Vec<AppInfo>> {
    let v = r.run_json(&scripts::APPS, None, Duration::from_secs(60))?;
    let raw: RawApps = serde_json::from_value(v)?;
    let mut out = raw.apps;
    out.sort_by(|a, b| b.size_kb.unwrap_or(0.0).partial_cmp(&a.size_kb.unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_exe_from_commands() {
        assert_eq!(exe_path(r#""C:\Program Files\Discord\Update.exe" --processStart Discord.exe"#), r"C:\Program Files\Discord\Update.exe");
        assert_eq!(exe_path(r"C:\Tools\app.exe /silent"), r"C:\Tools\app.exe");
        assert_eq!(exe_name(r#""C:\Program Files\Steam\steam.exe" -silent"#), "steam.exe");
    }

    #[test]
    fn startup_candidates_never_include_protected_items() {
        let mk = |name: &str, exe: &str| StartupEntry {
            name: name.into(),
            exe: exe.into(),
            command: exe.into(),
            enabled: Some(true),
            exists: Some(true),
            kind: "registry".into(),
            scope: "user".into(),
            ..Default::default()
        };
        assert!(enrich_startup(mk("Discord", r"C:\Users\x\AppData\Local\Discord\Discord.exe")).candidate);
        assert!(enrich_startup(mk("Steam", r"C:\Steam\steam.exe")).candidate);
        assert!(!enrich_startup(mk("SecurityHealth", r"C:\Windows\System32\SecurityHealthSystray.exe")).candidate);
        assert!(!enrich_startup(mk("Avast", r"C:\Program Files\Avast\avgui.exe")).candidate);
        assert!(!enrich_startup(mk("Editor", r"C:\Programmi\editor.exe")).candidate);
        let mut orphan = mk("Vecchio", r"C:\Rimosso\vecchio.exe");
        orphan.exists = Some(false);
        let o = enrich_startup(orphan);
        assert!(o.candidate && o.candidate_reason.contains("orfana"));
        let mut machine = mk("Razer", r"C:\Program Files\Razer\Synapse\Razer Synapse 3.exe");
        machine.scope = "machine".into();
        assert!(enrich_startup(machine).requires_admin);
    }

    #[test]
    fn service_candidates_exclude_windows_and_hardware_vendors() {
        let mk = |name: &str, path: &str, mode: &str| ServiceInfo { name: name.into(), display: name.into(), path: path.into(), start_mode: mode.into(), ..Default::default() };
        if cfg!(windows) {
            return; // il percorso di Windows dipende da %SystemRoot% reale
        }
        assert!(enrich_service(mk("EpicOnlineServices", r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\EpicOnlineServices.exe", "Auto")).candidate);
        assert!(!enrich_service(mk("NVDisplay.ContainerLocalSystem", r"C:\Program Files\NVIDIA Corporation\Display.NvContainer\NVDisplay.Container.exe", "Auto")).candidate);
        assert!(!enrich_service(mk("Qualcosa", r"C:\Program Files\X\x.exe", "Manual")).candidate);
        assert!(!enrich_service(mk("AvastSvc", r"C:\Program Files\Avast\AvastSvc.exe", "Auto")).candidate);
    }
}
