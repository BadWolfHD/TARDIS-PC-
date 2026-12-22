//! Tecnologie NVIDIA per gioco (DLSS Super Resolution, DLAA, Frame Generation, Ray Reconstruction, Reflex): cosa supporta la
//! scheda, cosa risulta davvero nei file del gioco e quali valori conviene impostare nel menu del gioco.
//!
//! Nulla è inventato: i requisiti delle schede vengono dalle pagine ufficiali NVIDIA, le librerie cercate sono quelle
//! pubblicate dall'SDK DLSS/Streamline, l'elenco Reflex è la tabella ufficiale NVIDIA (copiata il 19-12-2026). Un gioco senza
//! la libreria nei suoi file **non** viene dichiarato privo della tecnologia: si dice solo che non è stata trovata.

use crate::ps::{scripts, Runner};
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const REFLEX_LIST_URL: &str = "https://www.nvidia.com/en-us/geforce/technologies/reflex/supported-products/";
pub const REFLEX_LIST_DATE: &str = "19-12-2026";
pub const DLSS_URL: &str = "https://www.nvidia.com/en-us/geforce/technologies/dlss/";

/// Tabella «giochi compatibili» della pagina NVIDIA Reflex (157 titoli, copiata tale e quale).
const REFLEX_GAMES: &[&str] = &[
    "A Plague Tale: Requiem",
    "Alan Wake 2",
    "Ambulance Life: A Paramedic Simulator",
    "Apex Legends",
    "ARK: Survival Ascended",
    "Assassin's Creed Shadows",
    "Atomic Heart",
    "Avowed",
    "Banishers: Ghosts of New Eden",
    "Battlefield 2042",
    "Brickadia",
    "Bright Memory Infinite",
    "Call of Duty: Black Ops Cold War",
    "Call of Duty: Modern Warfare",
    "Call of Duty: Modern Warfare II",
    "Call of Duty: Modern Warfare III",
    "Call of Duty: Vanguard",
    "Call of Duty: Warzone",
    "Counter-Strike 2",
    "CRSED F.O.A.D",
    "Cyberpunk 2077",
    "Cycle Frontier",
    "Deadlock",
    "Dead Rising Deluxe Remaster",
    "Deathloop",
    "Deathverse: Let It Die",
    "Deep Rock Galactic",
    "Deliver Us Mars",
    "Delta Force",
    "Desordre",
    "Destiny 2",
    "Destroy All Humans! 2",
    "Desynced",
    "Diablo IV",
    "Doom: The Dark Ages",
    "DOTA 2",
    "Dune Awakening",
    "Dungeonborne",
    "Dying Light 2 Stay Human",
    "Enlisted",
    "Escape from Tarkov",
    "Escape from Tarkov: Arena",
    "Eternal Strands",
    "EVERSPACE 2",
    "Exoborne",
    "F.I.S.T. Forged In Shadow Torch",
    "F1 23",
    "F1 25",
    "FBC: Firebreak",
    "Final Fantasy XVI",
    "Fortnite",
    "Flintlock: The Siege of Dawn",
    "FragPunk",
    "Ghostrunner",
    "Ghostrunner 2",
    "Ghosts of Tsushima",
    "God of War",
    "God of War Ragnarok",
    "Grand Theft Auto V",
    "Gray Zone Warfare",
    "Hi-Fi RUSH",
    "Hitman 3",
    "Hogwarts Legacy",
    "Horizon Forbidden West",
    "Icarus",
    "Immortals of Aveum",
    "Inzoi",
    "iRacing",
    "Jurassic World Evolution 2",
    "Jusant",
    "Justice Path Tracing Demo",
    "Kovaak 2.0 The Meta",
    "Kristala",
    "Kunitsu-Gami: Path of the Goddess",
    "LEAP",
    "Loopmancer",
    "Lost Records: Bloom & Rage",
    "Marvel Rivals",
    "Marvel's Spider-Man 2",
    "Mechwarrior 5: Clans",
    "Metal: Hellsinger",
    "Microsoft Flight Simulator",
    "Midnight Ghost Hunt",
    "Mindseye",
    "Mordhau",
    "My Time at Sandrock",
    "Naraka: Bladepoint",
    "Need For Speed Unbound",
    "Nightingale",
    "Nine to Five",
    "No More Room in Hell 2",
    "Outpost: Infinity Siege",
    "Overwatch 2",
    "Party Animals",
    "Path of Exile 2",
    "PAYDAY 3",
    "Perish",
    "Portal with RTX",
    "Portal: Prelude RTX",
    "Quake: Champions",
    "Rainbow Six Extraction",
    "Rainbow Six Siege",
    "Ratchet & Clank: Rift Apart",
    "Ready or Not",
    "Red Dead Redemption 2",
    "Redfall",
    "Remnant 2",
    "Returnal",
    "RIPOUT",
    "Robocop: Rogue City",
    "Rust",
    "Sackboy",
    "Scathe",
    "SCUM",
    "Senua's Saga: Hellblade II",
    "Serum",
    "Shadow Warrior 3",
    "SMITE 2",
    "Soda Crisis",
    "Spider-Man Miles Morales",
    "Spider-Man Remastered",
    "Spirit of the North 2",
    "Splitgate",
    "Splitgate 2",
    "Squad",
    "S.T.A.L.K.E.R 2",
    "Starfield",
    "Star Wars Outlaws",
    "Steller Blade",
    "Stormgate",
    "SUPER PEOPLE",
    "Talos Principle 2",
    "The Axis Unseen",
    "The Elder Scrolls IV: Oblivion Remastered",
    "THE FINALS",
    "The First Berserker: Khazan",
    "The First Descendant",
    "The Last of Us Part II Remastered",
    "The Lord of the Rings: Gollum",
    "The Swordsmen X: Survival",
    "The Thaumaturge",
    "Throne And Liberty",
    "TRIBES 3",
    "Valorant",
    "War Thunder",
    "Warface",
    "Warhammer 40,000: Darktide",
    "Warhammer: Vermintide 2",
    "Warhaven",
    "Warstride Challenges",
    "Wild Assault",
    "Witcher 3",
    "Witchfire",
    "World of Jade Dynasty",
    "World of Warcraft",
    "WRC Generations",
    "Wuthering Waves",
];

// ───────────────────────────── scheda video ─────────────────────────────

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Tri {
    Yes,
    No,
    Unknown,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "NvCaps"))]
pub struct GpuCaps {
    pub is_nvidia: bool,
    pub generation: Option<&'static str>,
    pub series: Option<u32>,
    pub rtx: Tri,
    pub dlss_sr: Tri,
    pub dlaa: Tri,
    pub ray_reconstruction: Tri,
    pub frame_generation: Tri,
    pub multi_frame_generation: Tri,
    pub reflex: Tri,
}

/// Primo numero di 3 o 4 cifre nel nome (es. «RTX 3060 Laptop» → 3060).
fn model_number(upper: &str) -> Option<u32> {
    let mut run = String::new();
    for c in upper.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            run.push(c);
        } else {
            if run.len() == 3 || run.len() == 4 {
                return run.parse().ok();
            }
            run.clear();
        }
    }
    None
}

/// Cosa supporta la scheda, secondo i requisiti pubblicati da NVIDIA: DLSS Super Resolution, DLAA e Ray Reconstruction su tutte le
/// GeForce RTX; Frame Generation dalla serie 40; Multi Frame Generation dalla serie 50; Reflex dalla serie GTX 900.
/// Nomi che non si riconoscono con certezza (schede professionali, nomi insoliti) danno `Unknown`, mai un «sì» inventato.
pub fn gpu_caps(name: &str, vendor: &str) -> GpuCaps {
    let n = name.to_uppercase();
    let is_nv = n.contains("NVIDIA") || n.contains("GEFORCE") || n.contains("RTX") || n.contains("GTX") || vendor.to_uppercase().contains("NVIDIA");
    if !is_nv {
        return GpuCaps {
            is_nvidia: false,
            generation: None,
            series: None,
            rtx: Tri::No,
            dlss_sr: Tri::No,
            dlaa: Tri::No,
            ray_reconstruction: Tri::No,
            frame_generation: Tri::No,
            multi_frame_generation: Tri::No,
            reflex: Tri::No,
        };
    }
    let pro = ["QUADRO", "TESLA", "RTX A", "RTX PRO", " ADA", "TITAN"].iter().any(|k| n.contains(k));
    let num = model_number(&n);
    if n.contains("RTX") {
        let series = if pro { None } else { num.filter(|v| (2000..6000).contains(v)).map(|v| v / 100) };
        let generation = match series {
            Some(20) => Some("Turing"),
            Some(30) => Some("Ampere"),
            Some(40) => Some("Ada Lovelace"),
            Some(50) => Some("Blackwell"),
            _ => None,
        };
        let by = |min: u32| match series {
            Some(s) if s >= min => Tri::Yes,
            Some(_) => Tri::No,
            None => Tri::Unknown,
        };
        return GpuCaps {
            is_nvidia: true,
            generation,
            series,
            rtx: Tri::Yes,
            dlss_sr: Tri::Yes,
            dlaa: Tri::Yes,
            ray_reconstruction: Tri::Yes,
            frame_generation: by(40),
            multi_frame_generation: by(50),
            reflex: Tri::Yes,
        };
    }
    // Senza «RTX» non c'è DLSS; Reflex vale per la serie GTX 900 e successive.
    let reflex = if n.contains("GTX") {
        match num {
            Some(v) if v >= 900 => Tri::Yes,
            Some(_) => Tri::No,
            None => Tri::Unknown,
        }
    } else {
        Tri::Unknown
    };
    GpuCaps {
        is_nvidia: true,
        generation: None,
        series: None,
        rtx: Tri::No,
        dlss_sr: Tri::No,
        dlaa: Tri::No,
        ray_reconstruction: Tri::No,
        frame_generation: Tri::No,
        multi_frame_generation: Tri::No,
        reflex,
    }
}

/// Versione «pubblica» del driver NVIDIA (quella dell'app NVIDIA) dalla versione di Windows: «32.0.15.6094» → «560.94».
/// Sono le ultime cinque cifre del numero senza punti, con la virgola dopo le prime tre.
pub fn driver_public_version(win: &str) -> Option<String> {
    let parts: Vec<&str> = win.trim().split('.').collect();
    if parts.len() != 4 || parts.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let digits: String = parts.concat();
    if digits.len() < 5 {
        return None;
    }
    let last5 = &digits[digits.len() - 5..];
    Some(format!("{}.{}", &last5[..3], &last5[3..]))
}

// ───────────────────────────── file del gioco ─────────────────────────────

/// (nome del file in minuscolo, tecnologia, nome mostrato). Sono i file pubblicati dall'SDK DLSS (`nvngx_*`) e dai plugin di Streamline (`sl.*`).
const LIBS: &[(&str, &str, &str)] = &[
    ("nvngx_dlss.dll", "dlss_sr", "DLSS Super Resolution"),
    ("nvngx_dlssd.dll", "ray_reconstruction", "DLSS Ray Reconstruction"),
    ("nvngx_dlssg.dll", "frame_generation", "DLSS Frame Generation"),
    ("sl.dlss.dll", "dlss_sr", "Streamline: DLSS Super Resolution"),
    ("sl.dlss_d.dll", "ray_reconstruction", "Streamline: DLSS Ray Reconstruction"),
    ("sl.dlss_g.dll", "frame_generation", "Streamline: DLSS Frame Generation"),
    ("sl.reflex.dll", "reflex", "Streamline: NVIDIA Reflex"),
];

const MAX_DEPTH: usize = 14;
const MAX_ENTRIES: usize = 200_000;
const MAX_PER_TECH: usize = 3;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Found {
    pub tech: &'static str,
    pub lib: &'static str,
    pub rel: String,
    pub path: PathBuf,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Scan {
    pub found: Vec<Found>,
    pub truncated: bool,
    pub visited: usize,
}

/// Cerca le librerie NVIDIA nella cartella del gioco: in ampiezza, senza seguire collegamenti, con limiti di profondità e di voci.
pub fn scan_game(install_dir: &Path) -> Scan {
    let mut scan = Scan::default();
    let mut queue: std::collections::VecDeque<(PathBuf, usize)> = std::collections::VecDeque::new();
    queue.push_back((install_dir.to_path_buf(), 0));
    while let Some((dir, depth)) = queue.pop_front() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            scan.visited += 1;
            if scan.visited > MAX_ENTRIES {
                scan.truncated = true;
                return scan;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if depth < MAX_DEPTH {
                    queue.push_back((e.path(), depth + 1));
                }
            } else if ft.is_file() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if let Some((_, tech, lib)) = LIBS.iter().find(|(f, _, _)| *f == name) {
                    if scan.found.iter().filter(|x| x.tech == *tech).count() < MAX_PER_TECH {
                        let path = e.path();
                        let rel = path.strip_prefix(install_dir).map(|r| r.to_string_lossy().to_string()).unwrap_or_else(|_| path.to_string_lossy().to_string());
                        scan.found.push(Found { tech, lib, rel, path });
                    }
                }
            }
        }
    }
    scan
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct FileInfo {
    pub version: Option<String>,
    pub company: Option<String>,
}

/// Versione sensata tra «ProductVersion» e «FileVersion»: il primo numero dev'essere plausibile (alcune DLL vecchie hanno un FileVersion strano).
pub fn pick_version(product: &str, file: &str) -> Option<String> {
    for s in [product, file] {
        let t = s.trim().replace(',', ".").replace(' ', "");
        if let Some(major) = t.split('.').next().and_then(|m| m.parse::<u32>().ok()) {
            if (1..=999).contains(&major) {
                return Some(t);
            }
        }
    }
    None
}

/// Versione e produttore dei file trovati, tramite lo script di sola lettura `filever` (ripiego silenzioso se non disponibile).
pub fn read_versions(runner: &dyn Runner, found: &[Found]) -> HashMap<PathBuf, FileInfo> {
    let mut out = HashMap::new();
    if found.is_empty() || !runner.available() {
        return out;
    }
    let paths: Vec<&PathBuf> = found.iter().map(|f| &f.path).collect();
    if let Ok(v) = runner.run_json(&scripts::FILEVER, Some(&json!({ "paths": paths })), Duration::from_secs(60)) {
        for f in v["files"].as_array().into_iter().flatten() {
            if f["exists"].as_bool() != Some(true) {
                continue;
            }
            let p = PathBuf::from(f["path"].as_str().unwrap_or(""));
            let company = f["company"].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            out.insert(p, FileInfo { version: pick_version(f["product_version"].as_str().unwrap_or(""), f["file_version"].as_str().unwrap_or("")), company });
        }
    }
    out
}

/// Le librerie `nvngx_*` portano la versione dell'SDK DLSS: dalla 310 in poi c'è il modello transformer (DLSS 4 o successivo).
pub fn dlss_model(lib_file: &str, version: &str) -> Option<&'static str> {
    if !lib_file.to_lowercase().contains("nvngx_") {
        return None;
    }
    let major: u32 = version.split('.').next()?.parse().ok()?;
    Some(if major >= 310 { "transformer" } else { "cnn" })
}

// ───────────────────────────── elenchi ufficiali ─────────────────────────────

/// Solo lettere e cifre in minuscolo: «Counter-Strike 2» e «counter strike 2» coincidono; nessuna corrispondenza parziale.
pub fn normalize(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Listed {
    pub tech: &'static str,
    pub source: &'static str,
}

/// Tecnologie che una fonte ufficiale attribuisce al gioco (per nome esatto). Elenco **parziale**: l'assenza non prova nulla.
pub fn listed_techs(game_name: &str) -> Vec<Listed> {
    let n = normalize(game_name);
    let mut v = Vec::new();
    if REFLEX_GAMES.iter().any(|g| normalize(g) == n) {
        v.push(Listed { tech: "reflex", source: "Elenco giochi compatibili con NVIDIA Reflex (pagina NVIDIA)" });
    }
    if n == "fortnite" {
        v.push(Listed { tech: "dlss_sr", source: "Guida di Epic Games «How to enable NVIDIA DLSS and Reflex in Fortnite»" });
    }
    v
}

// ───────────────────────────── valori consigliati ─────────────────────────────

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "NvAdvice"))]
pub struct Rec {
    pub value: String,
    pub why: String,
}

/// Modalità DLSS Super Resolution consigliata (regola di Cobalto, spiegata): scala di rendering interna secondo le modalità NVIDIA
/// (Quality 66,7 %, Balanced 58 %, Performance 50 %, DLAA 100 %).
pub fn dlss_recommendation(goal: crate::gametune::Goal, w: u32, h: u32) -> Rec {
    use crate::gametune::Goal;
    let px = w as u64 * h as u64;
    let (mode, per_mille): (&str, u32) = match goal {
        Goal::Fluidity => {
            if px > 6_000_000 {
                ("Performance", 500)
            } else if px > 3_000_000 {
                ("Balanced", 580)
            } else {
                ("Quality", 667)
            }
        }
        Goal::Balanced => {
            if px > 6_000_000 {
                ("Balanced", 580)
            } else {
                ("Quality", 667)
            }
        }
        Goal::Quality => {
            if px > 6_000_000 {
                ("Quality", 667)
            } else {
                ("DLAA", 1000)
            }
        }
    };
    let why = if w == 0 || h == 0 {
        format!("Non ho letto la risoluzione dello schermo: parti da {mode} e cambia se l'immagine ti sembra troppo morbida o i frame non bastano.")
    } else {
        let iw = (w as u64 * per_mille as u64 + 500) / 1000;
        let ih = (h as u64 * per_mille as u64 + 500) / 1000;
        if per_mille == 1000 {
            format!("A {w}×{h} il gioco disegna a risoluzione piena e l'IA pulisce i bordi: più qualità, nessun guadagno di FPS. Se i frame non bastano, scendi a Quality.")
        } else {
            format!("A {w}×{h} il gioco disegna a circa {iw}×{ih} e l'IA ricostruisce l'immagine a {w}×{h}. Se i frame non bastano scendi di una modalità; se l'immagine è morbida, sali.")
        }
    };
    Rec { value: mode.to_string(), why }
}

// ───────────────────────────── schede per tecnologia ─────────────────────────────

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "NvCard"))]
pub struct TechCard {
    pub id: &'static str,
    pub name: &'static str,
    pub what: &'static str,
    pub requirement: &'static str,
    pub gpu: Tri,
    /// `gpu_no` | `present` | `listed` | `maybe` | `not_found` | `info` (nessun gioco scelto)
    #[cfg_attr(test, ts(type = "\"gpu_no\" | \"present\" | \"listed\" | \"maybe\" | \"not_found\" | \"info\""))]
    pub status: &'static str,
    pub evidence: Vec<String>,
    #[cfg_attr(test, ts(type = "\"transformer\" | \"cnn\" | null"))]
    pub model: Option<&'static str>,
    pub advice: Option<Rec>,
    pub where_to_set: &'static str,
}

pub struct TechInput<'a> {
    pub caps: &'a GpuCaps,
    pub has_game: bool,
    pub scan: &'a Scan,
    pub versions: &'a HashMap<PathBuf, FileInfo>,
    pub listed: &'a [Listed],
    pub goal: crate::gametune::Goal,
    pub width: u32,
    pub height: u32,
    pub hz: u32,
}

pub fn techs(i: &TechInput) -> Vec<TechCard> {
    use crate::gametune::Goal;
    let c = i.caps;
    let ver_of = |f: &Found| i.versions.get(&f.path).and_then(|x| x.version.clone());
    let evidence_for = |tech: &str| -> (Vec<String>, Option<&'static str>) {
        let mut ev = Vec::new();
        let mut model = None;
        for f in i.scan.found.iter().filter(|f| f.tech == tech) {
            let v = ver_of(f);
            let mut line = format!("{} trovata nei file del gioco: {}", f.lib, f.rel);
            if let Some(v) = &v {
                line.push_str(&format!(" (versione {v})"));
                if let Some(m) = dlss_model(&f.rel, v) {
                    model = Some(m);
                }
            }
            if i.versions.get(&f.path).and_then(|x| x.company.as_deref()).map(|co| !co.to_uppercase().contains("NVIDIA")).unwrap_or(false) {
                line.push_str(" · attenzione: il produttore indicato nel file non è NVIDIA");
            }
            ev.push(line);
        }
        for l in i.listed.iter().filter(|l| l.tech == tech) {
            ev.push(format!("Indicato da: {}", l.source));
        }
        (ev, model)
    };
    let status_for = |gpu: Tri, tech: &str| -> &'static str {
        if gpu == Tri::No {
            "gpu_no"
        } else if i.scan.found.iter().any(|f| f.tech == tech) {
            "present"
        } else if i.listed.iter().any(|l| l.tech == tech) {
            "listed"
        } else if i.has_game {
            "not_found"
        } else {
            "info"
        }
    };
    let usable = |s: &str| matches!(s, "present" | "listed" | "maybe");
    let hz_txt = if i.hz > 0 { format!("{} Hz", i.hz) } else { "dello schermo".to_string() };
    let mut out = Vec::new();

    // DLSS Super Resolution
    let (ev, model) = evidence_for("dlss_sr");
    let st = status_for(c.dlss_sr, "dlss_sr");
    let sr_status = st;
    out.push(TechCard {
        id: "dlss_sr",
        name: "DLSS Super Resolution",
        what: "Il gioco disegna a risoluzione più bassa e l'IA ricostruisce l'immagine a quella del tuo schermo: più FPS con una qualità vicina all'originale.",
        requirement: "Qualsiasi GeForce RTX (serie 20, 30, 40, 50).",
        gpu: c.dlss_sr,
        status: st,
        evidence: ev,
        model,
        advice: usable(st).then(|| dlss_recommendation(i.goal, i.width, i.height)),
        where_to_set: "Opzioni video del gioco → DLSS / Super Resolution",
    });

    // DLAA
    let st = if c.dlaa == Tri::No {
        "gpu_no"
    } else if usable(sr_status) {
        "maybe"
    } else if i.has_game {
        "not_found"
    } else {
        "info"
    };
    let mut ev = Vec::new();
    if st == "maybe" {
        ev.push("Dove c'è DLSS Super Resolution il gioco può offrire anche DLAA come modalità: cerca nel menu video (Anti-aliasing o DLSS).".to_string());
    }
    out.push(TechCard {
        id: "dlaa",
        name: "DLAA",
        what: "Usa la stessa IA del DLSS per rifinire i bordi senza abbassare la risoluzione: immagine più pulita, nessun guadagno di FPS.",
        requirement: "Qualsiasi GeForce RTX.",
        gpu: c.dlaa,
        status: st,
        evidence: ev,
        model: None,
        advice: (usable(st) && i.goal == Goal::Quality)
            .then(|| Rec { value: "Consigliata".into(), why: "Con l'obiettivo «qualità» è la scelta migliore se i frame restano alti; altrimenti usa DLSS Super Resolution.".into() }),
        where_to_set: "Opzioni video del gioco → Anti-aliasing",
    });

    // Frame Generation
    let (ev, model) = evidence_for("frame_generation");
    let st = status_for(c.frame_generation, "frame_generation");
    let fg_status = st;
    out.push(TechCard {
        id: "frame_generation",
        name: "DLSS Frame Generation",
        what: "L'IA inserisce un fotogramma tra due disegnati dal gioco: l'immagine sembra più fluida, ma i comandi non rispondono più in fretta.",
        requirement: "GeForce RTX serie 40 o 50.",
        gpu: c.frame_generation,
        status: st,
        evidence: ev,
        model,
        advice: usable(st).then(|| Rec {
            value: match i.goal {
                Goal::Fluidity => "Spenta nei giochi competitivi",
                Goal::Balanced => "Accesa solo se il gioco è già fluido senza",
                Goal::Quality => "Accesa se il gioco è già fluido senza",
            }
            .to_string(),
            why: "Genera immagini in più ma non riduce il ritardo dei comandi: per questo conviene partire da un gioco già fluido e tenere Reflex acceso.".into(),
        }),
        where_to_set: "Opzioni video del gioco → Frame Generation",
    });

    // Multi Frame Generation
    let st = if c.multi_frame_generation == Tri::No {
        "gpu_no"
    } else if usable(fg_status) {
        "maybe"
    } else if i.has_game {
        "not_found"
    } else {
        "info"
    };
    let mut ev = Vec::new();
    if st == "maybe" {
        ev.push("Il gioco ha Frame Generation: su GeForce RTX 50 può offrire il moltiplicatore nel menu, o si può provare l'override dell'app NVIDIA se il gioco è tra quelli supportati.".to_string());
    }
    out.push(TechCard {
        id: "multi_frame_generation",
        name: "DLSS Multi Frame Generation",
        what: "Come Frame Generation, ma inserisce più di un fotogramma per ogni fotogramma disegnato (fino a 3 con DLSS 4, fino a 5 con DLSS 4.5).",
        requirement: "GeForce RTX serie 50.",
        gpu: c.multi_frame_generation,
        status: st,
        evidence: ev,
        model: None,
        advice: usable(st).then(|| Rec {
            value: "Moltiplicatore che porta i frame vicino allo schermo".into(),
            why: format!("Scegli il moltiplicatore per cui FPS di base × moltiplicatore si avvicina ai {hz_txt} del tuo schermo: oltre non li vedresti."),
        }),
        where_to_set: "Opzioni video del gioco → Frame Generation / Moltiplicatore",
    });

    // Ray Reconstruction
    let (ev, model) = evidence_for("ray_reconstruction");
    let st = status_for(c.ray_reconstruction, "ray_reconstruction");
    out.push(TechCard {
        id: "ray_reconstruction",
        name: "DLSS Ray Reconstruction",
        what: "Sostituisce i filtri anti-rumore del ray tracing con un'IA: riflessi e luci più nitidi quando il ray tracing è acceso.",
        requirement: "Qualsiasi GeForce RTX.",
        gpu: c.ray_reconstruction,
        status: st,
        evidence: ev,
        model,
        advice: usable(st).then(|| Rec { value: "Accesa se usi il ray tracing".into(), why: "Serve solo con il ray tracing o il path tracing attivi nel gioco; senza, non cambia nulla.".into() }),
        where_to_set: "Opzioni video del gioco → Ray Tracing → Ray Reconstruction",
    });

    // Reflex
    let (ev, _) = evidence_for("reflex");
    let st = status_for(c.reflex, "reflex");
    out.push(TechCard {
        id: "reflex",
        name: "NVIDIA Reflex",
        what: "Riduce il ritardo tra il clic e ciò che vedi, sincronizzando CPU e scheda video. Utile soprattutto nei giochi competitivi.",
        requirement: "GeForce GTX 900 e successive (Rainbow Six Siege: serie 10 e successive).",
        gpu: c.reflex,
        status: st,
        evidence: ev,
        model: None,
        advice: usable(st).then(|| Rec {
            value: if i.goal == Goal::Fluidity { "On + Boost (se c'è, altrimenti On)" } else { "On" }.to_string(),
            why: "«On + Boost» tiene la scheda video a frequenze alte per ridurre ancora il ritardo, con un po' più di consumo.".into(),
        }),
        where_to_set: "Opzioni video del gioco → NVIDIA Reflex Low Latency",
    });
    out
}

/// Il gioco ha NVIDIA Reflex secondo un elenco ufficiale o secondo i suoi file?
pub fn has_reflex(game_name: &str, scan: &Scan) -> bool {
    listed_techs(game_name).iter().any(|l| l.tech == "reflex") || scan.found.iter().any(|f| f.tech == "reflex")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gametune::Goal;
    use crate::ps::Script;
    use serde_json::Value;

    fn caps(name: &str) -> GpuCaps {
        gpu_caps(name, "")
    }

    #[test]
    fn caps_follow_nvidia_requirements_and_never_invent_a_yes() {
        let c = caps("NVIDIA GeForce RTX 3060");
        assert_eq!((c.generation, c.dlss_sr, c.frame_generation, c.multi_frame_generation, c.reflex), (Some("Ampere"), Tri::Yes, Tri::No, Tri::No, Tri::Yes));
        let c = caps("NVIDIA GeForce RTX 4070 Ti SUPER");
        assert_eq!((c.generation, c.frame_generation, c.multi_frame_generation), (Some("Ada Lovelace"), Tri::Yes, Tri::No));
        let c = caps("NVIDIA GeForce RTX 5070 Laptop GPU");
        assert_eq!((c.generation, c.frame_generation, c.multi_frame_generation), (Some("Blackwell"), Tri::Yes, Tri::Yes));
        assert_eq!(caps("NVIDIA GeForce RTX 2060").generation, Some("Turing"));
        // GTX: niente DLSS, Reflex dalla serie 900.
        let c = caps("NVIDIA GeForce GTX 1660 SUPER");
        assert_eq!((c.rtx, c.dlss_sr, c.reflex), (Tri::No, Tri::No, Tri::Yes));
        assert_eq!(caps("NVIDIA GeForce GTX 970").reflex, Tri::Yes);
        assert_eq!(caps("NVIDIA GeForce GTX 750 Ti").reflex, Tri::No);
        assert_eq!(caps("NVIDIA GeForce GT 1030").reflex, Tri::Unknown);
        // Professionali: RTX sì, ma niente serie dedotta dal numero.
        for n in ["NVIDIA RTX A4000", "NVIDIA RTX 2000 Ada Generation", "NVIDIA RTX PRO 6000 Blackwell", "NVIDIA TITAN RTX"] {
            let c = caps(n);
            assert_eq!((c.series, c.dlss_sr, c.frame_generation, c.multi_frame_generation), (None, Tri::Yes, Tri::Unknown, Tri::Unknown), "{n}");
        }
        // Altri produttori: nessuna tecnologia NVIDIA.
        let c = gpu_caps("AMD Radeon RX 7800 XT", "AMD");
        assert!(!c.is_nvidia && c.dlss_sr == Tri::No && c.reflex == Tri::No);
        assert!(gpu_caps("Qualcosa", "NVIDIA").is_nvidia);
    }

    #[test]
    fn scan_finds_nvidia_libraries_case_insensitively_without_following_links_or_going_too_deep() {
        let d = tempfile::tempdir().unwrap();
        let g = d.path().join("Gioco");
        let deep = g.join("Engine").join("Plugins").join("Runtime").join("Nvidia").join("DLSS").join("Binaries").join("ThirdParty").join("Win64");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("nvngx_dlss.dll"), b"x").unwrap();
        std::fs::write(g.join("NVNGX_DLSSG.DLL"), b"x").unwrap();
        std::fs::write(g.join("sl.reflex.dll"), b"x").unwrap();
        std::fs::write(g.join("altro.dll"), b"x").unwrap();
        // Troppo in profondità: ignorato.
        let mut too_deep = g.clone();
        for i in 0..(MAX_DEPTH + 3) {
            too_deep = too_deep.join(format!("d{i}"));
        }
        std::fs::create_dir_all(&too_deep).unwrap();
        std::fs::write(too_deep.join("nvngx_dlssd.dll"), b"x").unwrap();
        #[cfg(unix)]
        {
            let outside = d.path().join("Fuori");
            std::fs::create_dir_all(&outside).unwrap();
            std::fs::write(outside.join("sl.dlss.dll"), b"x").unwrap();
            std::os::unix::fs::symlink(&outside, g.join("collegamento")).unwrap();
        }
        let s = scan_game(&g);
        let techs: Vec<&str> = s.found.iter().map(|f| f.tech).collect();
        assert!(techs.contains(&"dlss_sr") && techs.contains(&"frame_generation") && techs.contains(&"reflex"), "{techs:?}");
        assert!(!techs.contains(&"ray_reconstruction"), "troppo in profondità");
        assert_eq!(s.found.iter().filter(|f| f.tech == "dlss_sr").count(), 1, "il collegamento non va seguito");
        assert!(s.found.iter().any(|f| f.rel.ends_with("nvngx_dlss.dll") && f.rel.contains("DLSS")));
        assert!(!s.truncated);
    }

    #[test]
    fn versions_come_from_the_filever_script_and_odd_file_versions_are_ignored() {
        assert_eq!(pick_version("310.2.1.0", "310.2.1.0").as_deref(), Some("310.2.1.0"));
        assert_eq!(pick_version("2.3.0.0", "65263.1213.1.0").as_deref(), Some("2.3.0.0"));
        assert_eq!(pick_version("", "65263.1213.1.0"), None);
        assert_eq!(pick_version("3, 7, 10, 0", "").as_deref(), Some("3.7.10.0"));
        assert_eq!(dlss_model("Win64/nvngx_dlss.dll", "310.3.0.0"), Some("transformer"));
        assert_eq!(dlss_model("nvngx_dlssg.dll", "3.7.10.0"), Some("cnn"));
        assert_eq!(dlss_model("sl.dlss.dll", "2.7.3.0"), None, "i plugin Streamline hanno un'altra numerazione");

        struct Fake;
        impl Runner for Fake {
            fn available(&self) -> bool {
                true
            }
            fn run_json(&self, s: &Script, p: Option<&Value>, _t: Duration) -> anyhow::Result<Value> {
                assert_eq!(s.name, "filever");
                let paths = p.unwrap()["paths"].as_array().unwrap();
                Ok(
                    json!({ "files": paths.iter().map(|x| json!({ "path": x, "exists": true, "file_version": "310.2.1.0", "product_version": "310.2.1.0", "company": "NVIDIA Corporation" })).collect::<Vec<_>>() }),
                )
            }
        }
        let f = Found { tech: "dlss_sr", lib: "x", rel: "nvngx_dlss.dll".into(), path: PathBuf::from("/g/nvngx_dlss.dll") };
        let v = read_versions(&Fake, std::slice::from_ref(&f));
        assert_eq!(v[&f.path], FileInfo { version: Some("310.2.1.0".into()), company: Some("NVIDIA Corporation".into()) });
        assert!(read_versions(&Fake, &[]).is_empty());
    }

    #[test]
    fn windows_driver_version_maps_to_the_public_nvidia_number() {
        assert_eq!(driver_public_version("32.0.15.6094").as_deref(), Some("560.94"));
        assert_eq!(driver_public_version("31.0.15.4601").as_deref(), Some("546.01"));
        assert_eq!(driver_public_version("32.0.15.7260").as_deref(), Some("572.60"));
        assert_eq!(driver_public_version("30.0.14.9729").as_deref(), Some("497.29"));
        assert_eq!(driver_public_version("boh"), None);
        assert_eq!(driver_public_version("1.2.3"), None);
        assert_eq!(driver_public_version(""), None);
    }

    #[test]
    fn official_lists_match_exact_names_only() {
        assert_eq!(listed_techs("VALORANT").iter().map(|l| l.tech).collect::<Vec<_>>(), vec!["reflex"]);
        assert!(listed_techs("Counter-Strike 2").iter().any(|l| l.tech == "reflex"));
        let f = listed_techs("Fortnite");
        assert!(f.iter().any(|l| l.tech == "reflex") && f.iter().any(|l| l.tech == "dlss_sr"));
        assert!(listed_techs("Portal").is_empty(), "«Portal» non è «Portal with RTX»");
        assert!(listed_techs("League of Legends").is_empty());
        assert_eq!(REFLEX_GAMES.len(), 157);
        assert_eq!(normalize("Call of Duty®: Warzone™"), normalize("Call of Duty: Warzone"));
    }

    #[test]
    fn dlss_mode_depends_on_resolution_and_goal_and_shows_the_internal_resolution() {
        let r = dlss_recommendation(Goal::Balanced, 2560, 1440);
        assert_eq!(r.value, "Quality");
        assert!(r.why.contains("1708×960"), "{}", r.why);
        assert_eq!(dlss_recommendation(Goal::Fluidity, 2560, 1440).value, "Balanced");
        assert_eq!(dlss_recommendation(Goal::Fluidity, 3840, 2160).value, "Performance");
        assert_eq!(dlss_recommendation(Goal::Fluidity, 1920, 1080).value, "Quality");
        assert_eq!(dlss_recommendation(Goal::Quality, 1920, 1080).value, "DLAA");
        assert_eq!(dlss_recommendation(Goal::Quality, 3840, 2160).value, "Quality");
        assert!(dlss_recommendation(Goal::Balanced, 0, 0).why.contains("Non ho letto"));
    }

    fn input<'a>(c: &'a GpuCaps, scan: &'a Scan, v: &'a HashMap<PathBuf, FileInfo>, l: &'a [Listed], game: bool) -> TechInput<'a> {
        TechInput { caps: c, has_game: game, scan, versions: v, listed: l, goal: Goal::Balanced, width: 2560, height: 1440, hz: 165 }
    }

    #[test]
    fn cards_state_what_was_found_what_is_only_listed_and_what_the_gpu_cannot_do() {
        let c = caps("NVIDIA GeForce RTX 3060");
        let scan = Scan {
            found: vec![Found { tech: "dlss_sr", lib: "DLSS Super Resolution", rel: "Engine/nvngx_dlss.dll".into(), path: PathBuf::from("/g/Engine/nvngx_dlss.dll") }],
            truncated: false,
            visited: 10,
        };
        let mut vers = HashMap::new();
        vers.insert(PathBuf::from("/g/Engine/nvngx_dlss.dll"), FileInfo { version: Some("310.2.1.0".into()), company: Some("NVIDIA Corporation".into()) });
        let listed = listed_techs("Valorant");
        let cards = techs(&input(&c, &scan, &vers, &listed, true));
        let by = |id: &str| cards.iter().find(|t| t.id == id).unwrap();
        assert_eq!(by("dlss_sr").status, "present");
        assert_eq!(by("dlss_sr").model, Some("transformer"));
        assert!(by("dlss_sr").evidence[0].contains("310.2.1.0"));
        assert_eq!(by("dlss_sr").advice.as_ref().unwrap().value, "Quality");
        assert_eq!(by("dlaa").status, "maybe");
        assert_eq!(by("frame_generation").status, "gpu_no", "RTX 3060 non ha Frame Generation");
        assert!(by("frame_generation").advice.is_none());
        assert_eq!(by("multi_frame_generation").status, "gpu_no");
        assert_eq!(by("ray_reconstruction").status, "not_found", "non trovata: non si dice che manchi");
        assert_eq!(by("reflex").status, "listed");
        assert_eq!(by("reflex").advice.as_ref().unwrap().value, "On");
        // Senza un gioco scelto: solo informazioni.
        let none = techs(&input(&c, &Scan::default(), &HashMap::new(), &[], false));
        assert!(none.iter().all(|t| t.status == "gpu_no" || t.status == "info") && none.iter().all(|t| t.advice.is_none()));
        // Scheda non NVIDIA: tutto «gpu_no».
        let amd = gpu_caps("AMD Radeon RX 7800 XT", "AMD");
        assert!(techs(&input(&amd, &Scan::default(), &HashMap::new(), &[], true)).iter().all(|t| t.status == "gpu_no"));
        // RTX 50 con Frame Generation trovata: Multi Frame Generation «forse», con la frequenza dello schermo nel consiglio.
        let c50 = caps("NVIDIA GeForce RTX 5080");
        let s50 = Scan { found: vec![Found { tech: "frame_generation", lib: "x", rel: "sl.dlss_g.dll".into(), path: PathBuf::from("/g/sl.dlss_g.dll") }], ..Default::default() };
        let cards = techs(&input(&c50, &s50, &HashMap::new(), &[], true));
        let mfg = cards.iter().find(|t| t.id == "multi_frame_generation").unwrap();
        assert_eq!(mfg.status, "maybe");
        assert!(mfg.advice.as_ref().unwrap().why.contains("165 Hz"));
    }

    #[test]
    fn reflex_is_known_from_the_official_list_or_from_the_game_files() {
        assert!(has_reflex("Valorant", &Scan::default()));
        assert!(!has_reflex("Gioco sconosciuto", &Scan::default()));
        let s = Scan { found: vec![Found { tech: "reflex", lib: "x", rel: "sl.reflex.dll".into(), path: PathBuf::from("sl.reflex.dll") }], ..Default::default() };
        assert!(has_reflex("Gioco sconosciuto", &s));
    }
}
