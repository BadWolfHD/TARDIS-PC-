//! Rilevamento dei giochi installati. Si leggono solo file di configurazione dei launcher
//! (nessuna scansione dell'intero disco, nessun dato inviato in rete).
//!
//! Sorgenti: Steam (libraryfolders.vdf + appmanifest_*.acf), Epic Games (Manifests/*.item),
//! Riot (Metadata/*/*.product_settings.yaml). GOG Galaxy non è ancora supportato: richiede la
//! lettura del registro e non è stato implementato né verificato.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Game {
    pub id: String,
    pub name: String,
    /// "steam" | "epic" | "riot"
    pub launcher: String,
    pub install_dir: String,
    /// Eseguibili candidati (nome file) da usare per riconoscere il processo del gioco.
    pub process_names: Vec<String>,
    pub size_bytes: Option<u64>,
    pub app_id: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Roots {
    pub program_files_x86: Option<PathBuf>,
    pub program_data: Option<PathBuf>,
    /// Radici dei volumi fissi (es. "D:\\"): vi si cercano `SteamLibrary` e `Steam`.
    pub volume_roots: Vec<PathBuf>,
}

impl Roots {
    pub fn from_env(volume_roots: Vec<PathBuf>) -> Roots {
        Roots { program_files_x86: std::env::var_os("ProgramFiles(x86)").map(PathBuf::from), program_data: std::env::var_os("ProgramData").map(PathBuf::from), volume_roots }
    }
}

/// Coppie chiave/valore da un file Valve KeyValues (VDF/ACF): righe `"chiave"  "valore"`.
pub fn parse_vdf_pairs(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if !l.starts_with('"') {
            continue;
        }
        let mut toks: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut inq = false;
        let mut esc = false;
        for ch in l.chars() {
            if inq {
                if esc {
                    cur.push(ch);
                    esc = false;
                } else if ch == '\\' {
                    esc = true;
                } else if ch == '"' {
                    toks.push(std::mem::take(&mut cur));
                    inq = false;
                } else {
                    cur.push(ch);
                }
            } else if ch == '"' {
                inq = true;
            }
        }
        if toks.len() == 2 {
            out.push((toks[0].clone(), toks[1].clone()));
        }
    }
    out
}

fn vdf_get(pairs: &[(String, String)], key: &str) -> Option<String> {
    pairs.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.clone())
}

fn is_noise_exe(n: &str) -> bool {
    let l = n.to_lowercase();
    ["crash", "setup", "redist", "uninst", "unins", "dxsetup", "vcredist", "installer", "cefprocess", "helper", "report"].iter().any(|b| l.contains(b))
}

fn candidate_exes(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(dir).map(|rd| rd.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.to_lowercase().ends_with(".exe") && !is_noise_exe(n)).collect()).unwrap_or_default();
    v.sort();
    v.truncate(8);
    v
}

pub fn steam_libraries(roots: &Roots) -> Vec<PathBuf> {
    let mut steam_dirs: Vec<PathBuf> = Vec::new();
    if let Some(p) = &roots.program_files_x86 {
        steam_dirs.push(p.join("Steam"));
    }
    for v in &roots.volume_roots {
        steam_dirs.push(v.join("Steam"));
        steam_dirs.push(v.join("SteamLibrary"));
        steam_dirs.push(v.join("Program Files (x86)").join("Steam"));
        steam_dirs.push(v.join("Games").join("Steam"));
    }
    let mut libs: Vec<PathBuf> = Vec::new();
    let push = |p: PathBuf, libs: &mut Vec<PathBuf>| {
        if p.join("steamapps").is_dir() && !libs.iter().any(|x| x == &p) {
            libs.push(p);
        }
    };
    for d in steam_dirs {
        if let Ok(t) = fs::read_to_string(d.join("steamapps").join("libraryfolders.vdf")) {
            for (k, v) in parse_vdf_pairs(&t) {
                if k.eq_ignore_ascii_case("path") {
                    push(PathBuf::from(v), &mut libs);
                }
            }
        }
        push(d, &mut libs);
    }
    libs
}

fn detect_steam(roots: &Roots) -> Vec<Game> {
    let mut out: Vec<Game> = Vec::new();
    for lib in steam_libraries(roots) {
        let apps = lib.join("steamapps");
        let Ok(rd) = fs::read_dir(&apps) else { continue };
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().to_string();
            if !(fname.starts_with("appmanifest_") && fname.ends_with(".acf")) {
                continue;
            }
            let Ok(text) = fs::read_to_string(e.path()) else { continue };
            let kv = parse_vdf_pairs(&text);
            let (Some(appid), Some(name), Some(inst)) = (vdf_get(&kv, "appid"), vdf_get(&kv, "name"), vdf_get(&kv, "installdir")) else { continue };
            let lname = name.to_lowercase();
            if lname.starts_with("steamworks common") || lname.starts_with("proton") || lname.starts_with("steam linux runtime") || lname.starts_with("steam controller") {
                continue;
            }
            let dir = apps.join("common").join(&inst);
            if !dir.is_dir() || inst.contains("..") {
                continue;
            }
            if out.iter().any(|g| g.launcher == "steam" && g.app_id.as_deref() == Some(appid.as_str())) {
                continue;
            }
            out.push(Game {
                id: format!("steam:{appid}"),
                name,
                launcher: "steam".into(),
                install_dir: dir.to_string_lossy().to_string(),
                process_names: candidate_exes(&dir),
                size_bytes: vdf_get(&kv, "SizeOnDisk").and_then(|s| s.parse().ok()),
                app_id: Some(appid),
            });
        }
    }
    out
}

fn detect_epic(roots: &Roots) -> Vec<Game> {
    let mut out = Vec::new();
    let Some(pd) = &roots.program_data else { return out };
    let Ok(rd) = fs::read_dir(pd.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests")) else { return out };
    for e in rd.flatten() {
        if e.path().extension().and_then(|x| x.to_str()) != Some("item") {
            continue;
        }
        let Ok(text) = fs::read_to_string(e.path()) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else { continue };
        let (Some(name), Some(loc)) = (v["DisplayName"].as_str(), v["InstallLocation"].as_str()) else { continue };
        let mut procs: Vec<String> = Vec::new();
        if let Some(exe) = v["LaunchExecutable"].as_str() {
            if let Some(n) = exe.rsplit(['\\', '/']).next() {
                procs.push(n.to_string());
            }
        }
        out.push(Game {
            id: format!("epic:{}", v["AppName"].as_str().unwrap_or(name)),
            name: name.to_string(),
            launcher: "epic".into(),
            install_dir: loc.to_string(),
            process_names: procs,
            size_bytes: v["InstallSize"].as_u64(),
            app_id: v["AppName"].as_str().map(String::from),
        });
    }
    out
}

/// `product_install_full_path: "C:/Riot Games/League of Legends"` dentro un file YAML.
fn yaml_install_path(text: &str) -> Option<String> {
    for l in text.lines() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("product_install_full_path:") {
            let v = rest.trim().trim_matches('"').trim_matches('\'');
            if !v.is_empty() {
                return Some(v.replace('/', "\\"));
            }
        }
    }
    None
}

pub fn riot_product_name(folder: &str) -> Option<(&'static str, Vec<String>)> {
    let f = folder.to_lowercase();
    if f.starts_with("league_of_legends") {
        Some(("League of Legends", vec!["League of Legends.exe".into(), "LeagueClient.exe".into()]))
    } else if f.starts_with("valorant") {
        Some(("VALORANT", vec!["VALORANT-Win64-Shipping.exe".into()]))
    } else {
        None
    }
}

fn detect_riot(roots: &Roots) -> Vec<Game> {
    let mut out = Vec::new();
    let Some(pd) = &roots.program_data else { return out };
    let Ok(rd) = fs::read_dir(pd.join("Riot Games").join("Metadata")) else { return out };
    for e in rd.flatten() {
        let folder = e.file_name().to_string_lossy().to_string();
        let Some((name, procs)) = riot_product_name(&folder) else { continue };
        let Ok(files) = fs::read_dir(e.path()) else { continue };
        for f in files.flatten() {
            if !f.file_name().to_string_lossy().ends_with(".product_settings.yaml") {
                continue;
            }
            if let Some(path) = fs::read_to_string(f.path()).ok().and_then(|t| yaml_install_path(&t)) {
                out.push(Game { id: format!("riot:{folder}"), name: name.into(), launcher: "riot".into(), install_dir: path, process_names: procs.clone(), size_bytes: None, app_id: None });
                break;
            }
        }
    }
    out
}

pub fn detect(roots: &Roots) -> Vec<Game> {
    let mut v = Vec::new();
    v.extend(detect_riot(roots));
    v.extend(detect_steam(roots));
    v.extend(detect_epic(roots));
    v.sort_by_key(|a| a.name.to_lowercase());
    v
}

// ───────────────────────────── Requisiti (opt-in) ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Requirements {
    pub minimum: String,
    pub recommended: String,
    pub source: String,
}

fn strip_html(s: &str) -> String {
    let s = s.replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n").replace("</li>", "\n").replace("<li>", "• ");
    let mut out = String::new();
    let mut intag = false;
    for c in s.chars() {
        match c {
            '<' => intag = true,
            '>' => intag = false,
            _ if !intag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&nbsp;", " ").replace("&quot;", "\"").lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// `raw` è la risposta di `appdetails` (oggetto con chiave = app id).
pub fn parse_steam_requirements(raw: &Value, app_id: &str) -> Option<Requirements> {
    let e = raw.get(app_id)?;
    if e["success"].as_bool() != Some(true) {
        return None;
    }
    let pc = &e["data"]["pc_requirements"];
    let min = pc["minimum"].as_str().map(strip_html).unwrap_or_default();
    let rec = pc["recommended"].as_str().map(strip_html).unwrap_or_default();
    if min.is_empty() && rec.is_empty() {
        return None;
    }
    Some(Requirements { minimum: min, recommended: rec, source: "Steam Store (dichiarati dall'editore)".into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vdf_with_escaped_paths() {
        let t = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t\t\"label\"\t\t\"\"\n\t}\n}";
        let kv = parse_vdf_pairs(t);
        assert_eq!(vdf_get(&kv, "path").as_deref(), Some("D:\\SteamLibrary"));
    }

    #[test]
    fn detects_steam_epic_and_riot_from_fixture_files() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        // Steam in una libreria su un "volume"
        let lib = r.join("vol").join("SteamLibrary");
        let game = lib.join("steamapps").join("common").join("Hades");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("Hades.exe"), b"x").unwrap();
        fs::write(game.join("UnityCrashHandler64.exe"), b"x").unwrap();
        fs::write(
            lib.join("steamapps").join("appmanifest_1145360.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"1145360\"\n\t\"name\"\t\t\"Hades\"\n\t\"installdir\"\t\t\"Hades\"\n\t\"SizeOnDisk\"\t\t\"15000000000\"\n}\n",
        )
        .unwrap();
        fs::write(
            lib.join("steamapps").join("appmanifest_228980.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\"228980\"\n\t\"name\"\t\"Steamworks Common Redistributables\"\n\t\"installdir\"\t\"Steamworks Shared\"\n}\n",
        )
        .unwrap();
        // Epic
        let pd = r.join("ProgramData");
        let man = pd.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests");
        fs::create_dir_all(&man).unwrap();
        fs::write(man.join("A.item"), "{\"DisplayName\":\"Fortnite\",\"InstallLocation\":\"C:\\\\Epic\\\\Fortnite\",\"LaunchExecutable\":\"FortniteGame\\\\Binaries\\\\Win64\\\\FortniteClient-Win64-Shipping.exe\",\"AppName\":\"Fortnite\",\"InstallSize\":123}").unwrap();
        // Riot
        let meta = pd.join("Riot Games").join("Metadata").join("league_of_legends.live");
        fs::create_dir_all(&meta).unwrap();
        fs::write(meta.join("league_of_legends.live.product_settings.yaml"), "product_install_full_path: \"C:/Riot Games/League of Legends\"\nfoo: 1\n").unwrap();
        let roots = Roots { program_files_x86: None, program_data: Some(pd), volume_roots: vec![r.join("vol")] };
        let games = detect(&roots);
        let names: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, vec!["Fortnite", "Hades", "League of Legends"]);
        let hades = games.iter().find(|g| g.name == "Hades").unwrap();
        assert_eq!(hades.process_names, vec!["Hades.exe"], "il gestore dei crash non è un processo di gioco");
        assert_eq!(hades.size_bytes, Some(15_000_000_000));
        let lol = games.iter().find(|g| g.launcher == "riot").unwrap();
        assert_eq!(lol.install_dir, "C:\\Riot Games\\League of Legends");
        assert!(lol.process_names.contains(&"League of Legends.exe".to_string()));
        assert_eq!(games.iter().find(|g| g.name == "Fortnite").unwrap().process_names, vec!["FortniteClient-Win64-Shipping.exe"]);
    }

    #[test]
    fn nothing_installed_means_empty_list_not_invented_games() {
        let d = tempfile::tempdir().unwrap();
        let roots = Roots { program_files_x86: Some(d.path().join("pf")), program_data: Some(d.path().join("pd")), volume_roots: vec![d.path().to_path_buf()] };
        assert!(detect(&roots).is_empty());
    }

    #[test]
    fn steam_requirements_are_cleaned_from_html() {
        let raw = serde_json::json!({ "42": { "success": true, "data": { "pc_requirements": { "minimum": "<strong>Minimum:</strong><br><ul class=\"bb_ul\"><li><strong>OS:</strong> Windows 10<br></li><li><strong>Memory:</strong> 8 GB RAM<br></li></ul>", "recommended": "" } } } });
        let r = parse_steam_requirements(&raw, "42").unwrap();
        assert!(r.minimum.contains("Windows 10") && r.minimum.contains("8 GB RAM") && !r.minimum.contains('<'));
        assert!(parse_steam_requirements(&serde_json::json!({ "42": { "success": false } }), "42").is_none());
    }
}
