//! Scheda video: riconoscimento NVIDIA, eseguibili del gioco e preferenza della scheda video di Windows.
//!
//! Il profilo del driver NVIDIA (con NVIDIA Profile Inspector, strumento di terze parti) è stato RIMOSSO: l'app NVIDIA
//! fa già le stesse cose in modo ufficiale, anche per i programmi che hanno un profilo predefinito, e non esiste una
//! riga di comando o un'API documentata per pilotarla. Cobalto mostra cosa impostare e come (vedi `nvtech`).

use crate::deepclean::GameProfile;
use crate::gametune::{Goal, Pc};
use crate::ps::{scripts, Runner};
use anyhow::{bail, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Impostazione del driver che l'utente può cambiare a mano nell'app NVIDIA (Cobalto non la scrive).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "NvManualSetting"))]
pub struct ManualSetting {
    pub key: &'static str,
    /// Nome della voce come compare nell'app NVIDIA (Grafica → Impostazioni programma → Impostazioni driver).
    pub name: &'static str,
    pub value: &'static str,
    pub why: String,
    pub caution: Option<String>,
    pub selected: bool,
}

/// Le due voci che Cobalto proponeva in passato. Si cambiano nell'app NVIDIA per il singolo gioco.
pub fn manual_settings(pc: &Pc, goal: Goal) -> Vec<ManualSetting> {
    let laptop = pc.laptop == Some(true);
    vec![
        ManualSetting {
            key: "power_mode",
            name: "Modalità di gestione dell'alimentazione",
            value: "Massime prestazioni (in inglese «Prefer maximum performance»)",
            why: "Impedisce alla scheda di scendere di frequenza mentre il gioco è aperto, utile nei giochi con carico irregolare. L'effetto dipende dal gioco e può essere nullo.".into(),
            caution: Some(if laptop { "Su un portatile aumenta consumi e calore e riduce l'autonomia: non è consigliata.".into() } else { "La scheda consuma e scalda di più mentre il gioco è aperto.".into() }),
            selected: !laptop,
        },
        ManualSetting {
            key: "low_latency",
            name: "Modalità bassa latenza",
            value: "Attivato",
            why: "La CPU prepara meno fotogrammi in anticipo: meno ritardo ai comandi. Vale per i giochi DirectX 11; i giochi che usano DirectX 12 o Vulkan gestiscono questa coda da soli, quindi lì non cambia nulla.".into(),
            caution: Some("Se la CPU è già al limite può dare un po' meno fluidità. Consigliata solo con l'obiettivo «più fluidità».".into()),
            selected: goal == Goal::Fluidity,
        },
    ]
}

pub fn is_nvidia(pc: &Pc) -> bool {
    pc.gpu_vendor.to_lowercase().contains("nvidia") || pc.gpu_name.to_lowercase().contains("nvidia") || pc.gpu_name.to_lowercase().contains("geforce")
}

/// Eseguibili del gioco da associare al profilo: quelli noti al rilevamento, senza programmi di servizio.
pub fn likely_game_exes(g: &GameProfile) -> Vec<String> {
    const SKIP: &[&str] =
        &["crash", "unins", "setup", "redist", "vc_redist", "dxsetup", "dotnet", "install", "launcher", "eac", "easyanticheat", "battleye", "beservice", "helper", "updater", "report", "client.exe"];
    let mut v: Vec<String> = g
        .process_names
        .iter()
        .filter(|n| n.to_lowercase().ends_with(".exe") && !n.contains(['/', '\\', '"', '<', '>', '|', '*', '?']))
        .filter(|n| !SKIP.iter().any(|s| n.to_lowercase().contains(s)) || n.to_lowercase().contains("shipping"))
        .cloned()
        .collect();
    v.sort_by_key(|s| s.to_lowercase());
    v.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    v
}

// ───────────────────────────── Preferenza della scheda video di Windows ─────────────────────────────

/// Combina il valore esistente (es. `SwapEffectUpgradeEnable=1;`) con `GpuPreference=<n>;`, lasciando gli altri parametri.
pub fn merge_gpu_pref(old: Option<&str>, pref: u8) -> String {
    let mut parts: Vec<String> = old.unwrap_or("").split(';').map(|p| p.trim().to_string()).filter(|p| !p.is_empty() && !p.to_lowercase().starts_with("gpupreference=")).collect();
    parts.push(format!("GpuPreference={pref}"));
    format!("{};", parts.join(";"))
}

pub fn gpu_pref_of(raw: &str) -> Option<u8> {
    raw.split(';').find_map(|p| p.trim().to_lowercase().strip_prefix("gpupreference=").and_then(|v| v.parse().ok()))
}

/// L'eseguibile deve stare nella cartella del gioco, essere un `.exe` esistente e non un collegamento.
pub fn validate_game_exe(exe: &Path, install_dir: &Path) -> Result<()> {
    if !exe.is_absolute() || exe.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        bail!("Percorso dell'eseguibile non valido.");
    }
    let name = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !name.ends_with(".exe") || name.contains(['*', '?', '<', '>', '|', '"']) {
        bail!("Non è un eseguibile.");
    }
    let norm = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    if !norm(exe).starts_with(&format!("{}\\", norm(install_dir).trim_end_matches('\\'))) {
        bail!("L'eseguibile non è nella cartella del gioco.");
    }
    match std::fs::symlink_metadata(exe) {
        Ok(m) if m.is_file() && !m.file_type().is_symlink() => Ok(()),
        _ => bail!("L'eseguibile non esiste o è un collegamento."),
    }
}

/// Eseguibili `.exe` presenti nella cartella del gioco (primo livello e, per le cartelle tipo `Binaries\Win64`, fino a 4 livelli).
pub fn find_game_exes(install_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(install_dir.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                if depth < 3 {
                    stack.push((p, depth + 1));
                }
            } else if m.is_file() && e.file_name().to_string_lossy().to_lowercase().ends_with(".exe") {
                out.push(p);
            }
        }
    }
    out.sort();
    out.truncate(60);
    out
}

pub fn gpu_pref_get(runner: &dyn Runner, exes: &[PathBuf]) -> Result<Vec<(String, Option<String>)>> {
    let v = runner.run_json(&scripts::ACT_GPUPREF, Some(&serde_json::json!({ "op": "get", "exes": exes })), Duration::from_secs(60))?;
    Ok(v["items"].as_array().map(|a| a.iter().map(|i| (i["exe"].as_str().unwrap_or("").to_string(), i["value"].as_str().map(String::from))).collect()).unwrap_or_default())
}

pub fn gpu_pref_set(runner: &dyn Runner, exe: &Path, data: &str) -> Result<()> {
    let v = runner.run_json(&scripts::ACT_GPUPREF, Some(&serde_json::json!({ "op": "set", "exe": exe, "data": data })), Duration::from_secs(60))?;
    if v["ok"].as_bool() != Some(true) {
        bail!("Windows non ha accettato la modifica.");
    }
    Ok(())
}

pub fn gpu_pref_remove(runner: &dyn Runner, exe: &Path) -> Result<()> {
    let v = runner.run_json(&scripts::ACT_GPUPREF, Some(&serde_json::json!({ "op": "remove", "exe": exe })), Duration::from_secs(60))?;
    if v["ok"].as_bool() != Some(true) {
        bail!("Windows non ha accettato la modifica.");
    }
    Ok(())
}

/// L'app NVIDIA è tra le app del menu Start? (sola lettura)
pub fn app_find(runner: &dyn Runner) -> Result<bool> {
    let v = runner.run_json(&scripts::ACT_NVIDIAAPP, Some(&serde_json::json!({ "op": "find" })), Duration::from_secs(30))?;
    Ok(v["found"].as_bool() == Some(true))
}

/// Apre l'app NVIDIA (solo su richiesta dell'utente).
pub fn app_open(runner: &dyn Runner) -> Result<()> {
    let v = runner.run_json(&scripts::ACT_NVIDIAAPP, Some(&serde_json::json!({ "op": "open" })), Duration::from_secs(30))?;
    if v["ok"].as_bool() != Some(true) {
        bail!("Windows non ha aperto l'app NVIDIA.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_settings_follow_goal_and_laptop_and_never_claim_more_than_they_know() {
        let pc = |laptop: Option<bool>| Pc { gpu_vendor: "NVIDIA".into(), gpu_name: "NVIDIA X".into(), laptop, ..Default::default() };
        let desk = manual_settings(&pc(Some(false)), Goal::Balanced);
        assert_eq!(desk.iter().map(|s| (s.key, s.selected)).collect::<Vec<_>>(), vec![("power_mode", true), ("low_latency", false)]);
        assert!(manual_settings(&pc(Some(false)), Goal::Fluidity)[1].selected);
        let lap = manual_settings(&pc(Some(true)), Goal::Fluidity);
        assert!(!lap[0].selected, "su un portatile la massima prestazione non è consigliata");
        assert!(lap[0].caution.as_deref().unwrap().contains("portatile"));
        assert!(desk[1].why.contains("DirectX 12"), "dice che vale solo per DirectX 11");
        assert!(is_nvidia(&pc(None)));
        assert!(!is_nvidia(&Pc { gpu_vendor: "AMD".into(), gpu_name: "Radeon".into(), ..Default::default() }));
    }

    #[test]
    fn gpu_preference_merge_keeps_other_flags_and_validates_exe_location() {
        assert_eq!(merge_gpu_pref(None, 2), "GpuPreference=2;");
        assert_eq!(merge_gpu_pref(Some("SwapEffectUpgradeEnable=1;GpuPreference=1;"), 2), "SwapEffectUpgradeEnable=1;GpuPreference=2;");
        assert_eq!(gpu_pref_of("SwapEffectUpgradeEnable=1;GpuPreference=2;"), Some(2));
        assert_eq!(gpu_pref_of("SwapEffectUpgradeEnable=1;"), None);
        let d = tempfile::tempdir().unwrap();
        let game = d.path().join("Gioco");
        std::fs::create_dir_all(game.join("bin")).unwrap();
        std::fs::write(game.join("bin").join("g.exe"), b"x").unwrap();
        std::fs::write(d.path().join("fuori.exe"), b"x").unwrap();
        std::fs::write(game.join("nota.txt"), b"x").unwrap();
        assert!(validate_game_exe(&game.join("bin").join("g.exe"), &game).is_ok());
        assert!(validate_game_exe(&d.path().join("fuori.exe"), &game).is_err());
        assert!(validate_game_exe(&game.join("nota.txt"), &game).is_err());
        assert!(validate_game_exe(&game.join("bin").join("manca.exe"), &game).is_err());
        assert!(validate_game_exe(&game.join("..").join("fuori.exe"), &game).is_err());
        assert!(validate_game_exe(Path::new("g.exe"), &game).is_err());
        let found = find_game_exes(&game);
        assert_eq!(found.len(), 1);
    }
}
