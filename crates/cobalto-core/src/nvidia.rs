//! Impostazioni del driver NVIDIA per un gioco (tramite NVIDIA Profile Inspector) e preferenza della scheda video di Windows.
//!
//! NVIDIA Profile Inspector (di Orbmu2k, licenza MIT) NON è un prodotto NVIDIA: è uno strumento di terze parti che
//! scrive nel database dei profili del driver. Per questo:
//! * viene incorporato in Cobalto al momento della compilazione, da una versione fissata e con impronta SHA-256
//!   verificata (vedi `scripts/fetch-nvidia-profile-inspector.ps1`): Cobalto non scarica nulla mentre lo usi;
//! * prima di ogni esecuzione se ne ricalcola l'impronta e la si confronta con quella incorporata in Cobalto;
//! * si crea un profilo NUOVO chiamato «Cobalto - <gioco>» che contiene solo due impostazioni verificate nel codice
//!   dello strumento; i profili predefiniti di NVIDIA e quelli dell'utente non vengono mai modificati;
//! * prima si esporta lo stato attuale dei profili personalizzati (backup .nip), poi si applica, poi si riesporta e si
//!   controlla che il profilo esista davvero con i valori attesi: se non è così, lo si dice;
//! * serve l'amministratore: la richiesta di Windows (UAC) compare e può essere rifiutata.

use crate::deepclean::GameProfile;
use crate::gametune::{Goal, Pc};
use crate::ps::{scripts, Runner};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const TOOL_DIR: &str = "nvidiaprofileinspector";
pub const TOOL_EXE: &str = "nvidiaProfileInspector.exe";
pub const TOOL_SHA_FILE: &str = "npi.sha256";
pub const PROFILE_PREFIX: &str = "Cobalto - ";

// ───────────────────────────── Impostazioni scelte ─────────────────────────────

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct NvSetting {
    pub key: &'static str,
    /// Identificatore dell'impostazione nel database del driver (verificato in `CustomSettingNames.xml` e `NvApiDriverSettings` dello strumento).
    pub id: u32,
    pub name: &'static str,
    pub value: u32,
    pub value_label: &'static str,
    pub why: String,
    pub caution: Option<String>,
    /// Come si imposta la stessa cosa a mano nel Pannello di controllo NVIDIA (Gestisci impostazioni 3D → Impostazioni programma).
    pub panel: &'static str,
    pub selected: bool,
}

/// Solo due impostazioni, entrambe lette nel codice sorgente dello strumento alla versione fissata:
/// * `PREFERRED_PSTATE` (0x1057EB71) valore 1 = «Prefer maximum performance»;
/// * `PRERENDERLIMIT` (0x007BA09E) valore 1 = «Maximum Pre-Rendered Frames: 1».
pub fn settings(pc: &Pc, goal: Goal) -> Vec<NvSetting> {
    let laptop = pc.laptop == Some(true);
    vec![
        NvSetting {
            key: "power_mode",
            id: 0x1057EB71,
            name: "Gestione energia: massime prestazioni",
            value: 1,
            value_label: "Preferisci massime prestazioni",
            why: "Impedisce alla scheda di scendere di frequenza mentre il gioco è aperto, utile nei giochi con carico irregolare. L'effetto dipende dal gioco e può essere nullo.".into(),
            caution: Some(if laptop { "Su un portatile aumenta consumi e calore e riduce l'autonomia: non è preselezionata.".into() } else { "La scheda consuma e scalda di più mentre il gioco è aperto.".into() }),
            panel: "Gestione alimentazione → Preferisci massime prestazioni (Prefer maximum performance)",
            selected: !laptop,
        },
        NvSetting {
            key: "prerender",
            id: 0x007BA09E,
            name: "Fotogrammi pre-renderizzati: 1",
            value: 1,
            value_label: "1 fotogramma",
            why: "La CPU prepara al massimo un fotogramma in anticipo: meno ritardo ai comandi. Vale per i giochi DirectX 11; i giochi che usano DirectX 12 o Vulkan gestiscono questa coda da soli.".into(),
            caution: Some("Se la CPU è già al limite può dare un po' meno fluidità. Preselezionata solo con l'obiettivo «più fluidità».".into()),
            panel: "Modalità bassa latenza → Attiva (On). Nei driver più vecchi: Numero massimo di fotogrammi pre-renderizzati → 1",
            selected: goal == Goal::Fluidity,
        },
    ]
}

pub fn is_nvidia(pc: &Pc) -> bool {
    pc.gpu_vendor.to_lowercase().contains("nvidia") || pc.gpu_name.to_lowercase().contains("nvidia") || pc.gpu_name.to_lowercase().contains("geforce")
}

pub fn profile_name(game: &str) -> String {
    let clean: String = game.chars().filter(|c| !c.is_control() && !matches!(c, '<' | '>' | '&' | '"' | '\'')).collect();
    let clean = clean.trim();
    format!("{PROFILE_PREFIX}{}", clean.chars().take(60).collect::<String>())
}

/// Eseguibili del gioco da associare al profilo: quelli noti al rilevamento, senza programmi di servizio.
pub fn likely_game_exes(g: &GameProfile) -> Vec<String> {
    const SKIP: &[&str] = &["crash", "unins", "setup", "redist", "vc_redist", "dxsetup", "dotnet", "install", "launcher", "eac", "easyanticheat", "battleye", "beservice", "helper", "updater", "report", "client.exe"];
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

// ───────────────────────────── File .nip ─────────────────────────────

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// Genera un `.nip` con la stessa struttura che lo strumento esporta e importa (`ArrayOfProfile` → `Profile`).
pub fn build_nip(profile: &str, exes: &[String], settings: &[(u32, &str, u32)]) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"utf-16\"?>\n<ArrayOfProfile>\n  <Profile>\n");
    s.push_str(&format!("    <ProfileName>{}</ProfileName>\n", xml_escape(profile)));
    if exes.is_empty() {
        s.push_str("    <Executeables />\n");
    } else {
        s.push_str("    <Executeables>\n");
        for e in exes {
            s.push_str(&format!("      <string>{}</string>\n", xml_escape(e)));
        }
        s.push_str("    </Executeables>\n");
    }
    if settings.is_empty() {
        s.push_str("    <Settings />\n");
    } else {
        s.push_str("    <Settings>\n");
        for (id, name, val) in settings {
            s.push_str(&format!("      <ProfileSetting>\n        <SettingNameInfo>{}</SettingNameInfo>\n        <SettingID>{id}</SettingID>\n        <SettingValue>{val}</SettingValue>\n        <ValueType>Dword</ValueType>\n      </ProfileSetting>\n", xml_escape(name)));
        }
        s.push_str("    </Settings>\n");
    }
    s.push_str("  </Profile>\n</ArrayOfProfile>\n");
    s
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct NipProfile {
    pub name: String,
    pub exes: Vec<String>,
    /// (id impostazione, valore come testo)
    pub settings: Vec<(u32, String)>,
}

fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let a = s.find(open)? + open.len();
    let b = a + s[a..].find(close)?;
    Some(&s[a..b])
}

fn blocks<'a>(s: &'a str, tag: &str) -> Vec<&'a str> {
    let (o, c) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(a) = rest.find(&o) {
        let after = &rest[a + o.len()..];
        match after.find(&c) {
            Some(b) => {
                out.push(&after[..b]);
                rest = &after[b + c.len()..];
            }
            None => break,
        }
    }
    out
}

pub fn parse_nip(text: &str) -> Vec<NipProfile> {
    let text = text.trim_start_matches('\u{feff}');
    blocks(text, "Profile")
        .into_iter()
        .filter_map(|p| {
            let name = xml_unescape(between(p, "<ProfileName>", "</ProfileName>")?.trim());
            let exes = between(p, "<Executeables>", "</Executeables>").map(|x| blocks(x, "string").into_iter().map(|e| xml_unescape(e.trim())).collect()).unwrap_or_default();
            let settings = blocks(p, "ProfileSetting")
                .into_iter()
                .filter_map(|b| {
                    let id = between(b, "<SettingID>", "</SettingID>")?.trim().parse::<u32>().ok()?;
                    let val = xml_unescape(between(b, "<SettingValue>", "</SettingValue>")?.trim());
                    Some((id, val))
                })
                .collect();
            Some(NipProfile { name, exes, settings })
        })
        .collect()
}

/// Legge un `.nip` (UTF-8 o UTF-16 con BOM).
pub fn read_nip(path: &Path) -> Result<Vec<NipProfile>> {
    let bytes = std::fs::read(path).map_err(|e| anyhow!("Impossibile leggere {}: {e}", path.display()))?;
    let (text, _) = crate::gametune::decode(&bytes)?;
    Ok(parse_nip(&text))
}

// ───────────────────────────── Strumento incorporato ─────────────────────────────

pub fn tool_exe(tools_dir: &Path) -> PathBuf {
    tools_dir.join(TOOL_DIR).join(TOOL_EXE)
}

pub fn sha256_file(p: &Path) -> Result<String> {
    let b = std::fs::read(p)?;
    Ok(Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect())
}

/// Verifica che l'eseguibile esista e abbia l'impronta incorporata in Cobalto (non quella scritta su disco).
pub fn verify_tool(tools_dir: &Path, expected_sha: Option<&str>) -> Result<PathBuf> {
    let exe = tool_exe(tools_dir);
    if !exe.is_file() {
        bail!("NVIDIA Profile Inspector non è incluso in questa versione di Cobalto (la compilazione non è riuscita a incorporarlo).");
    }
    let expected = expected_sha.map(|s| s.trim().to_lowercase()).filter(|s| s.len() == 64).ok_or_else(|| anyhow!("Manca l'impronta SHA-256 incorporata per NVIDIA Profile Inspector: non lo eseguo."))?;
    let actual = sha256_file(&exe)?;
    if actual != expected {
        bail!("L'impronta di NVIDIA Profile Inspector non coincide con quella incorporata in Cobalto: non lo eseguo. Chiudi e riapri Cobalto per ripristinare il componente.");
    }
    Ok(exe)
}

// ───────────────────────────── Esecuzione (con esecutore sostituibile nei test) ─────────────────────────────

const T: Duration = Duration::from_secs(420);

fn run_op(runner: &dyn Runner, params: serde_json::Value) -> Result<serde_json::Value> {
    let v = runner.run_json(&scripts::ACT_NVIDIA, Some(&params), T)?;
    if v["cancelled"].as_bool() == Some(true) {
        bail!("Hai annullato la richiesta di amministratore di Windows: non è stato cambiato nulla.");
    }
    if v["ok"].as_bool() != Some(true) {
        bail!("{}", v["message"].as_str().unwrap_or("Lo strumento non ha completato l'operazione."));
    }
    Ok(v)
}

pub struct Snapshot {
    pub nip_path: PathBuf,
    /// Profilo «Cobalto - …» già presente prima dell'operazione (da riportare allo stesso stato in caso di ripristino).
    pub previous: Option<NipProfile>,
    pub custom_profiles: usize,
}

/// Esporta lo stato attuale dei profili personalizzati. Sola lettura (richiede comunque l'amministratore).
pub fn snapshot(runner: &dyn Runner, exe: &Path, work: &Path, stamp: i64, profile: &str) -> Result<Snapshot> {
    std::fs::create_dir_all(work)?;
    let dest = work.join(format!("backup-{stamp}.nip"));
    run_op(runner, serde_json::json!({ "op": "export", "exe": exe, "dest": dest }))?;
    if !dest.is_file() {
        bail!("Il backup dei profili NVIDIA non è stato creato: non cambio nulla.");
    }
    let all = read_nip(&dest)?;
    let previous = all.iter().find(|p| p.name.eq_ignore_ascii_case(profile)).cloned();
    Ok(Snapshot { nip_path: dest, previous, custom_profiles: all.len() })
}

#[derive(Serialize, Clone, Debug)]
pub struct ProfileOutcome {
    pub applied: bool,
    /// Il profilo «Cobalto - …» esiste nel driver dopo l'importazione (anche se i valori non coincidono).
    pub present: bool,
    pub message: String,
    pub profile: String,
    pub nip_path: String,
}

fn matches_expected(found: &NipProfile, exes: &[String], settings: &[(u32, &str, u32)]) -> bool {
    exes.iter().all(|e| found.exes.iter().any(|x| x.eq_ignore_ascii_case(e)))
        && settings.iter().all(|(id, _, v)| found.settings.iter().any(|(i, x)| i == id && x == &v.to_string()))
        && found.settings.len() == settings.len()
}

fn reexport_and_find(runner: &dyn Runner, exe: &Path, work: &Path, stamp: i64, tag: &str, profile: &str) -> Result<Option<NipProfile>> {
    let dest = work.join(format!("{tag}-{stamp}.nip"));
    run_op(runner, serde_json::json!({ "op": "export", "exe": exe, "dest": dest }))?;
    let found = read_nip(&dest)?.into_iter().find(|p| p.name.eq_ignore_ascii_case(profile));
    let _ = std::fs::remove_file(&dest);
    Ok(found)
}

/// Importa il profilo «Cobalto - …» (modalità «sostituisci»: agisce solo su quel profilo) e controlla il risultato.
pub fn apply(runner: &dyn Runner, exe: &Path, work: &Path, stamp: i64, profile: &str, exes: &[String], settings: &[(u32, &str, u32)]) -> Result<ProfileOutcome> {
    if !profile.starts_with(PROFILE_PREFIX) {
        bail!("Nome di profilo non valido.");
    }
    if exes.is_empty() || settings.is_empty() {
        bail!("Servono almeno un eseguibile e un'impostazione.");
    }
    let nip = work.join(format!("cobalto-{stamp}.nip"));
    std::fs::write(&nip, build_nip(profile, exes, settings))?;
    run_op(runner, serde_json::json!({ "op": "import", "exe": exe, "nip": nip }))?;
    let found = reexport_and_find(runner, exe, work, stamp, "verifica", profile)?;
    let nip_s = nip.to_string_lossy().to_string();
    Ok(match found {
        Some(f) if matches_expected(&f, exes, settings) => ProfileOutcome { applied: true, present: true, message: format!("Profilo «{profile}» creato nel driver NVIDIA e verificato: {} eseguibili, {} impostazioni.", f.exes.len(), f.settings.len()), profile: profile.into(), nip_path: nip_s },
        Some(_) => ProfileOutcome { applied: false, present: true, message: "Il profilo esiste ma i valori riletti dal driver non coincidono con quelli richiesti: non lo considero applicato. Puoi ripristinare.".into(), profile: profile.into(), nip_path: nip_s },
        None => ProfileOutcome {
            applied: false,
            present: false,
            message: "Il driver non ha creato il profilo. La causa più comune è che l'eseguibile del gioco appartiene già a un profilo predefinito di NVIDIA (un'applicazione può stare in un solo profilo) e Cobalto non modifica i profili di NVIDIA. Puoi fare le stesse due modifiche dal Pannello di controllo NVIDIA: Gestisci impostazioni 3D → Impostazioni programma.".into(),
            profile: profile.into(),
            nip_path: nip_s,
        },
    })
}

/// Riporta il profilo «Cobalto - …» allo stato precedente (o lo svuota se prima non esisteva) e lo verifica.
pub fn restore(runner: &dyn Runner, exe: &Path, work: &Path, stamp: i64, profile: &str, previous: Option<&NipProfile>) -> Result<String> {
    if !profile.starts_with(PROFILE_PREFIX) {
        bail!("Nome di profilo non valido.");
    }
    std::fs::create_dir_all(work)?;
    let prev_settings: Vec<(u32, String, u32)> = previous.map(|p| p.settings.iter().filter_map(|(i, v)| v.parse::<u32>().ok().map(|n| (*i, String::new(), n))).collect()).unwrap_or_default();
    let refs: Vec<(u32, &str, u32)> = prev_settings.iter().map(|(i, n, v)| (*i, n.as_str(), *v)).collect();
    let exes: Vec<String> = previous.map(|p| p.exes.clone()).unwrap_or_default();
    let nip = work.join(format!("ripristino-{stamp}.nip"));
    std::fs::write(&nip, build_nip(profile, &exes, &refs))?;
    run_op(runner, serde_json::json!({ "op": "import", "exe": exe, "nip": nip }))?;
    let found = reexport_and_find(runner, exe, work, stamp, "verifica-ripristino", profile)?;
    let _ = std::fs::remove_file(&nip);
    let ok = match (&found, previous) {
        (None, None) => true,
        (Some(f), None) => f.settings.is_empty() && f.exes.is_empty(),
        (Some(f), Some(_)) => matches_expected(f, &exes, &refs),
        (None, Some(_)) => false,
    };
    if !ok {
        bail!("Dopo il ripristino il profilo nel driver non risulta com'era prima. Controllalo con NVIDIA Profile Inspector o dal Pannello di controllo NVIDIA.");
    }
    Ok(if previous.is_some() { format!("Profilo «{profile}» riportato allo stato precedente.") } else { format!("Profilo «{profile}» svuotato: non ha più impostazioni né programmi associati (il driver conserva un profilo vuoto con quel nome, che non ha alcun effetto).") })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ps::Script;
    use serde_json::{json, Value};
    use std::sync::Mutex;

    fn pc(vendor: &str, laptop: Option<bool>) -> Pc {
        Pc { gpu_vendor: vendor.into(), gpu_name: format!("{vendor} X"), laptop, ..Default::default() }
    }

    #[test]
    fn settings_use_the_ids_verified_in_the_tool_source_and_defaults_follow_goal_and_laptop() {
        let s = settings(&pc("NVIDIA", Some(false)), Goal::Balanced);
        assert_eq!((s[0].id, s[0].value), (0x1057EB71, 1));
        assert_eq!((s[1].id, s[1].value), (0x007BA09E, 1));
        assert_eq!(0x1057EB71u32, 274_197_361);
        assert_eq!(0x007BA09Eu32, 8_102_046);
        assert!(s[0].selected && !s[1].selected);
        assert!(settings(&pc("NVIDIA", Some(false)), Goal::Fluidity)[1].selected);
        let lap = settings(&pc("NVIDIA", Some(true)), Goal::Fluidity);
        assert!(!lap[0].selected && lap[0].caution.as_deref().unwrap().contains("portatile"));
        assert!(is_nvidia(&pc("NVIDIA Corporation", None)) && !is_nvidia(&pc("AMD", None)));
    }

    #[test]
    fn nip_roundtrips_through_the_parser_and_escapes_xml() {
        let nip = build_nip("Cobalto - Giochi & <Co>", &["a.exe".into(), "B C.exe".into()], &[(274197361, "Power", 1), (8102046, "Pre", 1)]);
        assert!(nip.contains("<ArrayOfProfile>") && nip.contains("<SettingID>274197361</SettingID>") && nip.contains("<ValueType>Dword</ValueType>"));
        assert!(nip.contains("Giochi &amp; &lt;Co&gt;"));
        let p = parse_nip(&nip);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0], NipProfile { name: "Cobalto - Giochi & <Co>".into(), exes: vec!["a.exe".into(), "B C.exe".into()], settings: vec![(274197361, "1".into()), (8102046, "1".into())] });
        // Profilo vuoto e file vuoto.
        let e = parse_nip(&build_nip("Cobalto - X", &[], &[]));
        assert_eq!(e[0].exes.len() + e[0].settings.len(), 0);
        assert!(parse_nip("<ArrayOfProfile />").is_empty());
        // File esportato dallo strumento con BOM e più profili.
        let two = "\u{feff}<ArrayOfProfile><Profile><ProfileName>Altro</ProfileName><Executeables><string>z.exe</string></Executeables><Settings><ProfileSetting><SettingNameInfo>x</SettingNameInfo><SettingID>5</SettingID><SettingValue>7</SettingValue><ValueType>Dword</ValueType></ProfileSetting></Settings></Profile><Profile><ProfileName>B</ProfileName><Executeables /><Settings /></Profile></ArrayOfProfile>";
        let p = parse_nip(two);
        assert_eq!((p.len(), p[0].name.as_str(), p[0].settings.clone()), (2, "Altro", vec![(5, "7".to_string())]));
    }

    #[test]
    fn profile_names_and_exes_are_sanitised() {
        assert_eq!(profile_name("Mio <Gioco> & \"Co\""), "Cobalto - Mio Gioco  Co");
        assert!(profile_name(&"x".repeat(200)).len() <= PROFILE_PREFIX.len() + 60);
        let g = GameProfile { id: "a".into(), name: "G".into(), install_dir: PathBuf::from("C:\\G"), launcher: "steam".into(), app_id: None, process_names: vec!["Gioco.exe".into(), "CrashReportClient.exe".into(), "unins000.exe".into(), "VALORANT-Win64-Shipping.exe".into(), "gioco.EXE".into(), "bad\\path.exe".into(), "file.dll".into()], custom: false };
        assert_eq!(likely_game_exes(&g), vec!["Gioco.exe".to_string(), "VALORANT-Win64-Shipping.exe".to_string()]);
    }

    #[test]
    fn tool_is_executed_only_if_its_hash_matches_the_embedded_one() {
        let d = tempfile::tempdir().unwrap();
        assert!(verify_tool(d.path(), Some(&"0".repeat(64))).is_err(), "componente assente");
        std::fs::create_dir_all(d.path().join(TOOL_DIR)).unwrap();
        std::fs::write(tool_exe(d.path()), b"programma").unwrap();
        let good: String = Sha256::digest(b"programma").iter().map(|x| format!("{x:02x}")).collect();
        assert!(verify_tool(d.path(), Some(&good)).is_ok());
        assert!(verify_tool(d.path(), Some(&good.to_uppercase())).is_ok());
        assert!(verify_tool(d.path(), Some(&"0".repeat(64))).is_err());
        assert!(verify_tool(d.path(), None).is_err(), "senza impronta incorporata non si esegue");
        assert!(verify_tool(d.path(), Some("abc")).is_err());
        std::fs::write(tool_exe(d.path()), b"manomesso").unwrap();
        assert!(verify_tool(d.path(), Some(&good)).is_err());
    }

    /// Driver finto: tiene i profili in memoria; l'esportazione scrive un `.nip`, l'importazione lo legge.
    struct FakeDriver {
        profiles: Mutex<Vec<NipProfile>>,
        /// Eseguibili già appartenenti a un profilo predefinito di NVIDIA.
        reserved: Vec<String>,
        cancel: bool,
        calls: Mutex<Vec<String>>,
    }
    impl FakeDriver {
        fn new(reserved: &[&str]) -> FakeDriver {
            FakeDriver { profiles: Mutex::new(vec![NipProfile { name: "Profilo dell'utente".into(), exes: vec!["utente.exe".into()], settings: vec![(1, "2".into())] }]), reserved: reserved.iter().map(|s| s.to_string()).collect(), cancel: false, calls: Mutex::new(vec![]) }
        }
        fn state(&self) -> Vec<NipProfile> {
            self.profiles.lock().unwrap().clone()
        }
    }
    impl Runner for FakeDriver {
        fn available(&self) -> bool {
            true
        }
        fn run_json(&self, s: &Script, params: Option<&Value>, _t: Duration) -> Result<Value> {
            assert_eq!(s.name, "act_nvidia");
            let p = params.unwrap();
            self.calls.lock().unwrap().push(p["op"].as_str().unwrap().to_string());
            if self.cancel {
                return Ok(json!({ "ok": false, "cancelled": true }));
            }
            match p["op"].as_str().unwrap() {
                "export" => {
                    let mut text = String::from("<ArrayOfProfile>");
                    for pr in self.state() {
                        let settings: Vec<(u32, &str, u32)> = pr.settings.iter().map(|(i, v)| (*i, "", v.parse().unwrap())).collect();
                        let one = build_nip(&pr.name, &pr.exes, &settings);
                        text.push_str(one.split("<ArrayOfProfile>").nth(1).unwrap().split("</ArrayOfProfile>").next().unwrap());
                    }
                    text.push_str("</ArrayOfProfile>");
                    std::fs::write(p["dest"].as_str().unwrap(), text).unwrap();
                    Ok(json!({ "ok": true }))
                }
                "import" => {
                    let imported = read_nip(Path::new(p["nip"].as_str().unwrap())).unwrap();
                    for ip in imported {
                        if ip.exes.iter().any(|e| self.reserved.iter().any(|r| r.eq_ignore_ascii_case(e))) {
                            continue; // il driver rifiuta: nessun profilo creato
                        }
                        let mut st = self.profiles.lock().unwrap();
                        st.retain(|x| !x.name.eq_ignore_ascii_case(&ip.name));
                        st.push(ip);
                    }
                    Ok(json!({ "ok": true }))
                }
                _ => panic!("operazione inattesa"),
            }
        }
    }

    #[test]
    fn full_flow_snapshot_apply_verify_and_restore_never_touches_other_profiles() {
        let d = tempfile::tempdir().unwrap();
        let drv = FakeDriver::new(&["fortnite.exe"]);
        let exe = d.path().join("npi.exe");
        let name = profile_name("Mio Gioco");
        let snap = snapshot(&drv, &exe, d.path(), 1, &name).unwrap();
        assert!(snap.previous.is_none() && snap.custom_profiles == 1 && snap.nip_path.is_file());
        let st = [(0x1057EB71u32, "Power", 1u32), (0x007BA09E, "Pre", 1)];
        let out = apply(&drv, &exe, d.path(), 1, &name, &["gioco.exe".into()], &st).unwrap();
        assert!(out.applied, "{}", out.message);
        assert!(drv.state().iter().any(|p| p.name == "Profilo dell'utente" && p.settings == vec![(1, "2".to_string())]), "il profilo dell'utente resta intatto");
        assert!(drv.state().iter().any(|p| p.name == name && p.settings.len() == 2));
        // Ripristino: il profilo non esisteva prima, quindi viene svuotato.
        let msg = restore(&drv, &exe, d.path(), 2, &name, snap.previous.as_ref()).unwrap();
        assert!(msg.contains("svuotato"));
        let mine = drv.state().into_iter().find(|p| p.name == name).unwrap();
        assert!(mine.settings.is_empty() && mine.exes.is_empty());
        assert!(drv.state().iter().any(|p| p.name == "Profilo dell'utente"));
    }

    #[test]
    fn a_second_application_restores_to_the_first_one_not_to_empty() {
        let d = tempfile::tempdir().unwrap();
        let drv = FakeDriver::new(&[]);
        let exe = d.path().join("npi.exe");
        let name = profile_name("G");
        let first = [(0x1057EB71u32, "Power", 1u32)];
        apply(&drv, &exe, d.path(), 1, &name, &["g.exe".into()], &first).unwrap();
        let snap = snapshot(&drv, &exe, d.path(), 2, &name).unwrap();
        assert_eq!(snap.previous.as_ref().unwrap().settings, vec![(0x1057EB71, "1".to_string())]);
        let both = [(0x1057EB71u32, "Power", 1u32), (0x007BA09E, "Pre", 1)];
        assert!(apply(&drv, &exe, d.path(), 2, &name, &["g.exe".into()], &both).unwrap().applied);
        restore(&drv, &exe, d.path(), 3, &name, snap.previous.as_ref()).unwrap();
        let mine = drv.state().into_iter().find(|p| p.name == name).unwrap();
        assert_eq!(mine.settings, vec![(0x1057EB71, "1".to_string())]);
        assert_eq!(mine.exes, vec!["g.exe".to_string()]);
    }

    #[test]
    fn if_the_driver_refuses_because_the_exe_belongs_to_an_nvidia_profile_it_says_so_and_claims_nothing() {
        let d = tempfile::tempdir().unwrap();
        let drv = FakeDriver::new(&["Fortnite.exe"]);
        let exe = d.path().join("npi.exe");
        let name = profile_name("Fortnite");
        let out = apply(&drv, &exe, d.path(), 1, &name, &["fortnite.exe".into()], &[(0x1057EB71, "Power", 1)]).unwrap();
        assert!(!out.applied);
        assert!(out.message.contains("profilo predefinito di NVIDIA") && out.message.contains("Pannello di controllo NVIDIA"));
        assert!(!drv.state().iter().any(|p| p.name == name));
    }

    #[test]
    fn user_declining_the_admin_prompt_changes_nothing_and_foreign_profile_names_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let mut drv = FakeDriver::new(&[]);
        drv.cancel = true;
        let exe = d.path().join("npi.exe");
        let err = snapshot(&drv, &exe, d.path(), 1, &profile_name("G")).err().unwrap();
        assert!(err.to_string().contains("annullato"));
        let drv = FakeDriver::new(&[]);
        // Mai un profilo che non sia «Cobalto - …».
        assert!(apply(&drv, &exe, d.path(), 1, "Fortnite", &["f.exe".into()], &[(1, "x", 1)]).is_err());
        assert!(restore(&drv, &exe, d.path(), 1, "Profilo dell'utente", None).is_err());
        assert!(drv.calls.lock().unwrap().is_empty());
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
