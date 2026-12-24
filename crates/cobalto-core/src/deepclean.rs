//! Pulizia profonda: Windows, browser, schede video, launcher e giochi indicati dall'utente.
//!
//! Principi (tutti coperti da test):
//! * il programma decide COSA si può pulire (catalogo interno); l'interfaccia può solo scegliere tra gli
//!   identificatori che il catalogo ha appena proposto, mai indicare percorsi;
//! * si eliminano solo cache, log, rapporti di errore e dump: cose che Windows o i programmi ricreano;
//! * mai salvataggi, configurazioni, profili, account, screenshot, mod, replay (elenco `DENY`);
//! * ogni voce mostra la dimensione reale prima e dichiara cosa comporta (es. «shader da ricompilare»);
//! * per default sono preselezionate solo le voci senza alcun effetto visibile (livello A);
//! * link simbolici e cartelle personali non si toccano (vedi `cleaner`).

use crate::cleaner::{self, Opts};
use crate::games::Game;
use crate::ps::{scripts, Runner};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const DAY: u64 = 86_400;
const SCAN_LIMIT: Duration = Duration::from_secs(5);
const RUN_LIMIT: Duration = Duration::from_secs(180);

/// Nomi di cartelle in cui NON si entra mai (salvataggi, configurazioni, dati dell'utente).
pub const DENY: &[&str] = &[
    "saves",
    "savegames",
    "savegame",
    "save",
    "savedata",
    "saved games",
    "config",
    "configs",
    "configuration",
    "settings",
    "profile",
    "profiles",
    "screenshots",
    "mods",
    "userdata",
    "replays",
    "accounts",
    "keys",
    "backup",
    "backups",
    "worlds",
];

/// Cartelle dei log e dei rapporti di errore (minuscolo).
const LOG_DIRS: &[&str] = &["logs", "log", "crashes", "crash", "crashdumps", "crash dumps", "crash reports", "crashreports"];
/// Cartelle di cache riconoscibili (minuscolo). `cache` generica è l'unica «ambigua»: voce a parte, non preselezionata.
const CACHE_DIRS: &[&str] = &["shadercache", "gpucache", "code cache", "cache"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    ComponentStore,
    DeliveryOptimization,
    RecycleBin,
}

impl Cmd {
    fn op(self) -> &'static str {
        match self {
            Cmd::ComponentStore => "component_store",
            Cmd::DeliveryOptimization => "delivery_opt",
            Cmd::RecycleBin => "recycle_clear",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Env {
    pub is_windows: bool,
    pub is_admin: bool,
    pub temp: PathBuf,
    pub local: Option<PathBuf>,
    pub roaming: Option<PathBuf>,
    pub program_data: Option<PathBuf>,
    pub windir: PathBuf,
    /// Radici delle librerie di Steam (cartelle che contengono `steamapps`).
    pub steam_libs: Vec<PathBuf>,
}

impl Env {
    pub fn from_system(is_admin: bool, steam_libs: Vec<PathBuf>) -> Env {
        Env {
            is_windows: cfg!(windows),
            is_admin,
            temp: crate::paths::user_temp(),
            local: crate::paths::local_app_data(),
            roaming: crate::paths::roaming_app_data(),
            program_data: crate::paths::program_data(),
            windir: crate::paths::windir(),
            steam_libs,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub group: &'static str,
    pub label: String,
    pub note: String,
    pub caution: Option<String>,
    pub needs_admin: bool,
    /// "A" nessun effetto visibile · "B" effetto temporaneo (ricostruzione) · "C" attenzione
    pub tier: &'static str,
    pub dirs: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
    pub min_age_s: u64,
    pub cmd: Option<Cmd>,
    pub windows_only: bool,
    pub long_running: bool,
}

impl Item {
    fn new(id: &str, group: &'static str, label: &str, note: &str, tier: &'static str) -> Item {
        Item {
            id: id.into(),
            group,
            label: label.into(),
            note: note.into(),
            caution: None,
            needs_admin: false,
            tier,
            dirs: vec![],
            files: vec![],
            min_age_s: DAY,
            cmd: None,
            windows_only: false,
            long_running: false,
        }
    }
    fn dirs(mut self, d: Vec<PathBuf>) -> Item {
        self.dirs = d;
        self
    }
    fn admin(mut self) -> Item {
        self.needs_admin = true;
        self
    }
    fn caution(mut self, c: &str) -> Item {
        self.caution = Some(c.into());
        self
    }
    fn age(mut self, secs: u64) -> Item {
        self.min_age_s = secs;
        self
    }
    fn win(mut self) -> Item {
        self.windows_only = true;
        self
    }
    pub fn selected(&self) -> bool {
        self.tier == "A"
    }
}

/// Voce mostrata dall'interfaccia (con le dimensioni reali).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "CleanEntry"))]
pub struct Entry {
    pub id: String,
    pub group: String,
    pub label: String,
    pub note: String,
    pub caution: Option<String>,
    pub needs_admin: bool,
    pub tier: String,
    pub selected: bool,
    pub available: bool,
    pub reason: String,
    /// `None` = dimensione non stimabile (es. archivio componenti di Windows).
    pub bytes: Option<u64>,
    pub files: u64,
    pub truncated: bool,
    pub paths: Vec<String>,
    pub long_running: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "CleanItemResult"))]
pub struct ItemResult {
    pub id: String,
    pub label: String,
    pub ok: bool,
    pub freed_bytes: u64,
    pub deleted_files: u64,
    pub skipped_files: u64,
    pub message: String,
    pub details: Vec<String>,
}

fn join(base: &Option<PathBuf>, parts: &[&str]) -> Vec<PathBuf> {
    match base {
        Some(b) => vec![parts.iter().fold(b.clone(), |p, x| p.join(x))],
        None => vec![],
    }
}

fn subdirs(dir: &Path, keep: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    fs::read_dir(dir).map(|rd| rd.flatten().filter(|e| e.path().is_dir() && keep(&e.file_name().to_string_lossy())).map(|e| e.path()).collect()).unwrap_or_default()
}

/// Cache dei browser basati su Chromium: per ogni profilo (`Default`, `Profile N`) solo le cartelle di cache.
fn chromium_caches(user_data: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for prof in subdirs(user_data, |n| n == "Default" || n.starts_with("Profile ")) {
        for c in ["Cache", "Code Cache", "GPUCache"] {
            v.push(prof.join(c));
        }
    }
    v.push(user_data.join("ShaderCache"));
    v.push(user_data.join("GrShaderCache"));
    v
}

fn firefox_caches(local: &Path) -> Vec<PathBuf> {
    subdirs(&local.join("Mozilla").join("Firefox").join("Profiles"), |_| true).into_iter().map(|p| p.join("cache2")).collect()
}

/// Catalogo delle pulizie di sistema (non legate a un gioco specifico).
pub fn catalog(env: &Env) -> Vec<Item> {
    let mut v: Vec<Item> = Vec::new();
    let l = &env.local;
    let wd = |parts: &[&str]| parts.iter().fold(env.windir.clone(), |p, x| p.join(x));

    // ── Windows ──
    v.push(Item::new("win_user_temp", "windows", "File temporanei dell'utente", "Cartella %TEMP%: file di lavoro dei programmi, che li ricreano quando servono.", "A").dirs(vec![env.temp.clone()]));
    v.push(Item::new("win_temp", "windows", "File temporanei di Windows", "Cartella Windows\\Temp.", "A").dirs(vec![wd(&["Temp"])]).admin().win());
    v.push(
        Item::new("win_wer_user", "windows", "Rapporti di errore (utente)", "Rapporti di arresto anomalo dei programmi, già inviati o in coda.", "A")
            .dirs(join(l, &["Microsoft", "Windows", "WER"]))
            .win(),
    );
    v.push(
        Item::new("win_wer_system", "windows", "Rapporti di errore (sistema)", "Rapporti di errore raccolti da Windows per tutti gli utenti.", "A")
            .dirs(join(&env.program_data, &["Microsoft", "Windows", "WER"]))
            .admin()
            .win(),
    );
    v.push(Item::new("win_crash_apps", "windows", "Dump dei programmi andati in crash", "File .dmp lasciati dai programmi (non da Windows).", "A").dirs(join(l, &["CrashDumps"])).win());
    let mut dumps = Item::new("win_blue_dumps", "windows", "Dump delle schermate blu", "File che Windows salva quando va in schermata blu: servono solo per indagare sulle cause.", "C")
        .dirs(vec![wd(&["Minidump"]), wd(&["LiveKernelReports"])])
        .admin()
        .age(30 * DAY)
        .win()
        .caution("Se stai cercando la causa di schermate blu, tienili: Cobalto e i tecnici li usano per capire cosa è successo.");
    dumps.files = vec![wd(&["MEMORY.DMP"])];
    v.push(dumps);
    v.push(
        Item::new("win_update_cache", "windows", "Aggiornamenti di Windows già scaricati", "Cartella SoftwareDistribution\\Download: pacchetti che Windows ha già scaricato.", "B")
            .dirs(vec![wd(&["SoftwareDistribution", "Download"])])
            .admin()
            .win()
            .caution("Gli aggiornamenti in attesa verranno riscaricati alla prossima ricerca."),
    );
    let mut dopt = Item::new("win_delivery_opt", "windows", "Cache di Ottimizzazione recapito", "File di aggiornamento che Windows tiene per condividerli con altri PC.", "B")
        .admin()
        .win()
        .caution("Windows li riscaricherà se servono.");
    dopt.dirs = vec![wd(&["ServiceProfiles", "NetworkService", "AppData", "Local", "Microsoft", "Windows", "DeliveryOptimization", "Cache"])];
    dopt.cmd = Some(Cmd::DeliveryOptimization);
    v.push(dopt);
    let mut cs = Item::new(
        "win_component_store",
        "windows",
        "Archivio componenti di Windows",
        "Pulizia ufficiale (DISM /StartComponentCleanup) delle versioni sostituite dei componenti: non rimuove aggiornamenti installati.",
        "B",
    )
    .admin()
    .win()
    .caution("Operazione lunga (anche diversi minuti): non chiudere Cobalto. Lo spazio recuperato non è stimabile in anticipo.");
    cs.cmd = Some(Cmd::ComponentStore);
    cs.long_running = true;
    v.push(cs);
    let mut rb = Item::new("win_recycle_bin", "windows", "Cestino", "Svuota il Cestino di tutti i dischi, per il tuo utente.", "C")
        .win()
        .caution("Elimina DEFINITIVAMENTE ciò che hai buttato: controlla il Cestino prima di procedere.");
    rb.cmd = Some(Cmd::RecycleBin);
    v.push(rb);

    // ── Browser (solo cache: mai cookie, password, cronologia) ──
    if let Some(local) = l {
        let ch = |id: &str, label: &str, rel: &[&str]| {
            let ud = rel.iter().fold(local.clone(), |p, x| p.join(x));
            Item::new(id, "browser", label, "Solo cache: non tocca password, cookie, cronologia né segnalibri.", "B")
                .dirs(chromium_caches(&ud))
                .win()
                .caution("Le pagine si ricaricheranno più lentamente la prima volta. Chiudi il browser, altrimenti i file in uso vengono saltati.")
        };
        v.push(ch("br_chrome", "Google Chrome (tutti i profili)", &["Google", "Chrome", "User Data"]));
        v.push(ch("br_edge", "Microsoft Edge (tutti i profili)", &["Microsoft", "Edge", "User Data"]));
        v.push(ch("br_brave", "Brave (tutti i profili)", &["BraveSoftware", "Brave-Browser", "User Data"]));
        v.push(
            Item::new("br_firefox", "browser", "Mozilla Firefox (tutti i profili)", "Solo cache: non tocca password, cookie, cronologia né segnalibri.", "B")
                .dirs(firefox_caches(local))
                .win()
                .caution("Le pagine si ricaricheranno più lentamente la prima volta. Chiudi il browser."),
        );
    }

    // ── Schede video / shader (si ricostruiscono da sole) ──
    let shader_note = "Cache dei programmi grafici: la scheda video la ricostruisce da sola.";
    let shader_caution = "Al primo avvio dei giochi dopo la pulizia possono esserci piccoli scatti mentre gli shader vengono ricompilati.";
    v.push(Item::new("gpu_d3d", "gpu", "Cache shader DirectX", shader_note, "B").dirs(join(l, &["D3DSCache"])).win().caution(shader_caution));
    let mut nv = join(l, &["NVIDIA", "DXCache"]);
    nv.extend(join(l, &["NVIDIA", "GLCache"]));
    v.push(Item::new("gpu_nvidia", "gpu", "Cache shader NVIDIA", shader_note, "B").dirs(nv).win().caution(shader_caution));
    let mut amd = join(l, &["AMD", "DxCache"]);
    amd.extend(join(l, &["AMD", "DxcCache"]));
    amd.extend(join(l, &["AMD", "GLCache"]));
    v.push(Item::new("gpu_amd", "gpu", "Cache shader AMD", shader_note, "B").dirs(amd).win().caution(shader_caution));
    v.push(Item::new("gpu_intel", "gpu", "Cache shader Intel", shader_note, "B").dirs(join(l, &["Intel", "ShaderCache"])).win().caution(shader_caution));

    // ── Launcher e chat ──
    v.push(Item::new("la_steam_html", "launcher", "Steam: cache del negozio e della community", "Pagine web in cache dentro Steam.", "A").dirs(join(l, &["Steam", "htmlcache"])).win());
    let shaders: Vec<PathBuf> = env.steam_libs.iter().map(|p| p.join("steamapps").join("shadercache")).collect();
    v.push(
        Item::new("la_steam_shaders", "launcher", "Steam: cache shader di tutti i giochi", "Shader precompilati che Steam scarica o genera per i giochi.", "B")
            .dirs(shaders)
            .win()
            .caution("Steam e i giochi li ricostruiscono: il primo avvio di ogni gioco può essere più lento."),
    );
    let mut epic = join(l, &["EpicGamesLauncher", "Saved", "Logs"]);
    if let Some(local) = l {
        epic.extend(subdirs(&local.join("EpicGamesLauncher").join("Saved"), |n| n.to_lowercase().starts_with("webcache")));
    }
    v.push(Item::new("la_epic", "launcher", "Epic Games Launcher: cache e log", "Cache web e registri dell'Epic Games Launcher.", "A").dirs(epic).win());
    let mut dc = Vec::new();
    for c in ["Cache", "Code Cache", "GPUCache"] {
        dc.extend(join(&env.roaming, &["discord", c]));
    }
    v.push(
        Item::new("la_discord", "launcher", "Discord: cache", "Immagini e dati temporanei di Discord.", "A")
            .dirs(dc)
            .win()
            .caution("Chiudi Discord prima di pulire, altrimenti i file in uso vengono saltati."),
    );
    v
}

fn paths_text(i: &Item) -> Vec<String> {
    i.dirs.iter().chain(i.files.iter()).take(8).map(|p| p.display().to_string()).collect()
}

fn scan_item(env: &Env, i: &Item, runner: &dyn Runner) -> Entry {
    let mut e = Entry {
        id: i.id.clone(),
        group: i.group.into(),
        label: i.label.clone(),
        note: i.note.clone(),
        caution: i.caution.clone(),
        needs_admin: i.needs_admin,
        tier: i.tier.into(),
        selected: i.selected(),
        available: true,
        bytes: Some(0),
        paths: paths_text(i),
        long_running: i.long_running,
        ..Default::default()
    };
    if i.windows_only && !env.is_windows {
        e.available = false;
        e.reason = "Disponibile solo su Windows.".into();
        e.bytes = None;
        return e;
    }
    if i.needs_admin && !env.is_admin {
        e.available = false;
        e.reason = "Serve avviare Cobalto come amministratore.".into();
        e.bytes = None;
        return e;
    }
    match i.cmd {
        Some(Cmd::ComponentStore) => {
            e.bytes = None;
            return e;
        }
        Some(Cmd::RecycleBin) => {
            match runner.run_json(&scripts::ACT_CLEAN, Some(&json!({ "op": "recycle_size" })), Duration::from_secs(90)) {
                Ok(v) if v.get("error").is_none() => {
                    e.files = v["count"].as_u64().unwrap_or(0);
                    e.bytes = v["bytes"].as_u64().or(Some(0));
                    if e.files > 0 {
                        e.note = format!("{} elementi nel Cestino (la dimensione indicata è un minimo: le cartelle possono risultare di dimensione zero).", e.files);
                    }
                }
                _ => {
                    e.bytes = None;
                    e.reason = "Dimensione del Cestino non leggibile.".into();
                }
            }
            return e;
        }
        _ => {}
    }
    let o = Opts { min_age: Duration::from_secs(i.min_age_s), time_limit: SCAN_LIMIT, skip_dirs: DENY };
    let r = cleaner::scan_roots(&i.dirs, &o);
    let f = cleaner::scan_files(&i.files, Duration::from_secs(i.min_age_s));
    e.bytes = Some(r.bytes + f.bytes);
    e.files = r.files + f.files;
    e.truncated = r.truncated;
    e
}

/// Calcola le dimensioni di tutte le voci, in parallelo (al massimo 6 alla volta).
pub fn scan(env: &Env, items: &[Item], runner: &dyn Runner) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::with_capacity(items.len());
    for chunk in items.chunks(6) {
        let part: Vec<Entry> = std::thread::scope(|s| {
            let hs: Vec<_> = chunk.iter().map(|i| s.spawn(move || scan_item(env, i, runner))).collect();
            hs.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        out.extend(part);
    }
    out
}

pub fn run_item(env: &Env, i: &Item, runner: &dyn Runner) -> ItemResult {
    let mut r = ItemResult { id: i.id.clone(), label: i.label.clone(), ..Default::default() };
    if i.windows_only && !env.is_windows {
        r.message = "Disponibile solo su Windows.".into();
        return r;
    }
    if i.needs_admin && !env.is_admin {
        r.message = "Serve avviare Cobalto come amministratore.".into();
        return r;
    }
    if let Some(cmd) = i.cmd {
        let timeout = if cmd == Cmd::ComponentStore { Duration::from_secs(45 * 60) } else { Duration::from_secs(300) };
        // Per la cache di Ottimizzazione recapito si misura prima, per poter dire quanto si è liberato.
        let before = if i.dirs.is_empty() { 0 } else { cleaner::scan_roots(&i.dirs, &Opts { min_age: Duration::ZERO, time_limit: SCAN_LIMIT, skip_dirs: &[] }).bytes };
        match runner.run_json(&scripts::ACT_CLEAN, Some(&json!({ "op": cmd.op() })), timeout) {
            Ok(v) if v["ok"].as_bool() == Some(true) => {
                r.ok = true;
                r.freed_bytes = before;
                r.message = match cmd {
                    Cmd::ComponentStore => "Pulizia dell'archivio componenti completata (lo spazio recuperato non è misurabile in anticipo).".into(),
                    _ => "Fatto.".into(),
                };
            }
            Ok(v) => r.message = format!("Windows ha risposto con un errore{}.", v["code"].as_i64().map(|c| format!(" (codice {c})")).unwrap_or_default()),
            Err(e) => r.message = format!("{e}"),
        }
        return r;
    }
    let o = Opts { min_age: Duration::from_secs(i.min_age_s), time_limit: RUN_LIMIT, skip_dirs: DENY };
    let a = cleaner::clean_roots(&i.dirs, &o);
    let b = cleaner::clean_files(&i.files, Duration::from_secs(i.min_age_s));
    r.freed_bytes = a.freed_bytes + b.freed_bytes;
    r.deleted_files = a.deleted_files + b.deleted_files;
    r.skipped_files = a.skipped_files + b.skipped_files;
    r.details = a.errors.into_iter().take(5).collect();
    if a.truncated {
        r.details.push("Pulizia interrotta per tempo massimo: puoi rilanciarla.".into());
    }
    r.ok = !(r.deleted_files == 0 && !r.details.is_empty() && r.skipped_files == 0);
    r.message = if r.deleted_files == 0 { "Niente da eliminare.".into() } else { format!("{} file eliminati, {} saltati (in uso o protetti).", r.deleted_files, r.skipped_files) };
    r
}

// ───────────────────────────── Giochi ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct UserGame {
    pub id: String,
    pub name: String,
    pub install_dir: String,
}

/// Gioco su cui lavorare: rilevato dai launcher o inserito dall'utente.
#[derive(Clone, Debug)]
pub struct GameProfile {
    pub id: String,
    pub name: String,
    pub install_dir: PathBuf,
    pub launcher: String,
    pub app_id: Option<String>,
    pub process_names: Vec<String>,
    pub custom: bool,
}

impl GameProfile {
    pub fn from_detected(g: &Game) -> GameProfile {
        GameProfile {
            id: g.id.clone(),
            name: g.name.clone(),
            install_dir: PathBuf::from(&g.install_dir),
            launcher: g.launcher.clone(),
            app_id: g.app_id.clone(),
            process_names: g.process_names.clone(),
            custom: false,
        }
    }
    pub fn from_user(u: &UserGame) -> GameProfile {
        let dir = PathBuf::from(&u.install_dir);
        let process_names =
            fs::read_dir(&dir).map(|rd| rd.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.to_lowercase().ends_with(".exe")).take(12).collect()).unwrap_or_default();
        GameProfile { id: u.id.clone(), name: u.name.clone(), install_dir: dir, launcher: "manuale".into(), app_id: None, process_names, custom: true }
    }
}

fn norm_path(p: &Path) -> String {
    p.to_string_lossy().to_lowercase().replace('/', "\\").trim_end_matches('\\').to_string()
}

/// Una cartella di gioco indicata dall'utente è accettabile solo se non è una cartella di sistema o personale.
pub fn is_safe_game_root(p: &Path, env: &Env) -> bool {
    if !cleaner::is_safe_root(p) || p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return false;
    }
    let n = norm_path(p);
    let mut forbidden: Vec<String> = vec![norm_path(&env.windir)];
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "SystemDrive", "PUBLIC"] {
        if let Some(v) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            forbidden.push(norm_path(&PathBuf::from(v)));
        }
    }
    if let Some(sd) = std::env::var_os("SystemDrive").filter(|v| !v.is_empty()) {
        forbidden.push(format!("{}\\users", norm_path(&PathBuf::from(sd))));
    }
    for x in [&env.program_data, &env.local, &env.roaming].into_iter().flatten() {
        forbidden.push(norm_path(x));
    }
    if forbidden.iter().any(|f| !f.is_empty() && &n == f) {
        return false;
    }
    let win = norm_path(&env.windir);
    !(n == win || n.starts_with(&format!("{win}\\")))
}

pub fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
    s.chars().take(40).collect()
}

fn alnum(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// Cerca cartelle con uno dei nomi indicati, senza mai entrare in quelle protette (`DENY`) né nelle cartelle trovate.
pub fn find_named_dirs(root: &Path, names: &[&str], max_depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        visited += 1;
        if visited > 20_000 {
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(meta) = fs::symlink_metadata(e.path()) else { continue };
            if !meta.is_dir() || meta.file_type().is_symlink() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            if DENY.contains(&name.as_str()) {
                continue;
            }
            if names.contains(&name.as_str()) {
                found.push(e.path());
            } else if depth + 1 < max_depth {
                stack.push((e.path(), depth + 1));
            }
        }
    }
    found.sort();
    found
}

fn files_with_ext(root: &Path, exts: &[&str], max_depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        visited += 1;
        if visited > 20_000 {
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(meta) = fs::symlink_metadata(e.path()) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if depth + 1 < max_depth && !DENY.contains(&name.as_str()) {
                    stack.push((e.path(), depth + 1));
                }
            } else if let Some(ext) = e.path().extension().and_then(|x| x.to_str()) {
                if exts.contains(&ext.to_lowercase().as_str()) {
                    found.push(e.path());
                }
            }
        }
    }
    found.sort();
    found
}

/// Cartelle dati dell'utente (`%LOCALAPPDATA%\<nome>`) che sembrano appartenere al gioco (stile Unreal: `Saved\Logs`, `Saved\Crashes`).
fn user_data_dirs(env: &Env, g: &GameProfile) -> Vec<PathBuf> {
    let Some(local) = &env.local else { return vec![] };
    let mut tokens = vec![alnum(&g.name)];
    if let Some(n) = g.install_dir.file_name() {
        tokens.push(alnum(&n.to_string_lossy()));
    }
    tokens.retain(|t| t.len() >= 5);
    tokens.dedup();
    subdirs(local, |n| {
        let a = alnum(n);
        !a.is_empty() && tokens.iter().any(|t| &a == t || (a.len() >= 6 && (t.starts_with(&a) || a.starts_with(t.as_str()))))
    })
}

/// Voci di pulizia per un gioco. Vuoto se la cartella non è accettabile.
pub fn game_items(env: &Env, g: &GameProfile) -> Vec<Item> {
    if !is_safe_game_root(&g.install_dir, env) || !g.install_dir.is_dir() {
        return vec![];
    }
    let mut logs = find_named_dirs(&g.install_dir, LOG_DIRS, 4);
    let mut caches: Vec<PathBuf> = find_named_dirs(&g.install_dir, CACHE_DIRS, 3);
    for u in user_data_dirs(env, g) {
        let saved = u.join("Saved");
        logs.push(saved.join("Logs"));
        logs.push(saved.join("Crashes"));
        caches.extend(subdirs(&saved, |n| n.to_lowercase().starts_with("webcache")));
    }
    let mut dumps = files_with_ext(&g.install_dir, &["dmp", "mdmp"], 3);
    dumps.extend(files_with_ext(&g.install_dir, &["log"], 1));
    // Un file già dentro una cartella di log non va contato né eliminato due volte.
    dumps.retain(|f| !logs.iter().any(|d| f.starts_with(d)));
    dumps.sort();
    dumps.dedup();
    logs.sort();
    logs.dedup();
    let logs_all = logs.clone();
    logs.retain(|d| !logs_all.iter().any(|o| o != d && d.starts_with(o)));
    let gid = &g.id;
    let mut v = Vec::new();
    let mut l = Item::new(&format!("game:{gid}:logs"), "game", "Log e rapporti di errore", "Registri e dump di crash del gioco, più vecchi di 3 giorni.", "A").dirs(logs).age(3 * DAY);
    l.files = dumps;
    v.push(l);
    if g.launcher == "steam" {
        if let Some(app) = g.app_id.as_ref().filter(|a| a.chars().all(|c| c.is_ascii_digit()) && !a.is_empty()) {
            // La libreria è la cartella che contiene `steamapps` e, sotto, il gioco.
            let lib = g.install_dir.ancestors().find(|a| a.file_name().map(|n| n.eq_ignore_ascii_case("steamapps")).unwrap_or(false)).and_then(|a| a.parent());
            if let Some(lib) = lib {
                v.push(
                    Item::new(&format!("game:{gid}:shader"), "game", "Cache shader di Steam per questo gioco", "Shader precompilati dal gioco.", "B")
                        .dirs(vec![lib.join("steamapps").join("shadercache").join(app)])
                        .age(0)
                        .caution("Al prossimo avvio il gioco ricompila gli shader: possibili piccoli scatti la prima volta."),
                );
            }
        }
    }
    caches.sort();
    caches.dedup();
    let caches_all = caches.clone();
    caches.retain(|d| !caches_all.iter().any(|o| o != d && d.starts_with(o)));
    v.push(
        Item::new(&format!("game:{gid}:cache"), "game", "Cache del gioco", "Cartelle chiamate Cache, ShaderCache, GPUCache… dentro il gioco.", "B")
            .dirs(caches)
            .age(DAY)
            .caution("Può richiedere di rigenerare o riscaricare dati del gioco. Non tocca salvataggi, impostazioni né account."),
    );
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use std::sync::Mutex;

    struct Fake(Mutex<Vec<String>>);
    impl Runner for Fake {
        fn available(&self) -> bool {
            true
        }
        fn run_json(&self, _s: &crate::ps::Script, params: Option<&serde_json::Value>, _t: Duration) -> anyhow::Result<serde_json::Value> {
            let op = params.map(|p| p["op"].as_str().unwrap_or("").to_string()).unwrap_or_default();
            self.0.lock().unwrap().push(op.clone());
            Ok(match op.as_str() {
                "recycle_size" => json!({ "count": 3, "bytes": 1234 }),
                _ => json!({ "ok": true }),
            })
        }
    }

    fn env(root: &Path, admin: bool) -> Env {
        Env {
            is_windows: true,
            is_admin: admin,
            temp: root.join("t").join("u").join("Temp"),
            local: Some(root.join("L").join("AppData").join("Local")),
            roaming: Some(root.join("R").join("AppData").join("Roaming")),
            program_data: Some(root.join("P").join("ProgramData")),
            windir: root.join("W").join("Windows"),
            steam_libs: vec![],
        }
    }

    fn write(p: &Path, n: usize, age_days: u64) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        File::create(p).unwrap().write_all(&vec![7u8; n]).unwrap();
        let t = std::time::SystemTime::now() - Duration::from_secs(age_days * 86_400);
        File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
    }

    #[test]
    fn catalog_has_unique_ids_and_only_tier_a_is_preselected() {
        let d = tempfile::tempdir().unwrap();
        let c = catalog(&env(d.path(), true));
        let mut ids: Vec<_> = c.iter().map(|i| i.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), c.len(), "id duplicati");
        for i in &c {
            assert_eq!(i.selected(), i.tier == "A", "{}", i.id);
            if i.tier != "A" {
                assert!(i.caution.is_some(), "{} senza avvertenza", i.id);
            }
        }
        // Le voci rischiose non sono mai preselezionate.
        assert!(!c.iter().find(|i| i.id == "win_recycle_bin").unwrap().selected());
        assert!(!c.iter().find(|i| i.id == "win_blue_dumps").unwrap().selected());
    }

    #[test]
    fn admin_items_are_unavailable_without_admin_and_never_touched() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path(), false);
        let f = e.windir.join("Temp").join("x.tmp");
        write(&f, 100, 5);
        let items = catalog(&e);
        let fake = Fake(Mutex::new(vec![]));
        let entries = scan(&e, &items, &fake);
        let w = entries.iter().find(|x| x.id == "win_temp").unwrap();
        assert!(!w.available && w.bytes.is_none());
        let r = run_item(&e, items.iter().find(|i| i.id == "win_temp").unwrap(), &fake);
        assert!(!r.ok && f.exists());
    }

    #[test]
    fn scan_reports_real_sizes_and_run_frees_them() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path(), true);
        write(&e.temp.join("a.tmp"), 1000, 3);
        write(&e.temp.join("nuovo.tmp"), 500, 0);
        write(&e.local.clone().unwrap().join("NVIDIA").join("DXCache").join("s.bin"), 4000, 1);
        let items = catalog(&e);
        let fake = Fake(Mutex::new(vec![]));
        let entries = scan(&e, &items, &fake);
        let t = entries.iter().find(|x| x.id == "win_user_temp").unwrap();
        assert_eq!((t.bytes, t.files), (Some(1000), 1), "il file recente non conta");
        assert!(t.selected);
        let n = entries.iter().find(|x| x.id == "gpu_nvidia").unwrap();
        assert_eq!(n.bytes, Some(4000));
        assert!(!n.selected && n.caution.is_some());
        let rb = entries.iter().find(|x| x.id == "win_recycle_bin").unwrap();
        assert_eq!((rb.bytes, rb.files), (Some(1234), 3));
        assert!(entries.iter().find(|x| x.id == "win_component_store").unwrap().bytes.is_none(), "non stimabile");
        let r = run_item(&e, items.iter().find(|i| i.id == "win_user_temp").unwrap(), &fake);
        assert!(r.ok && r.freed_bytes == 1000);
        assert!(e.temp.join("nuovo.tmp").exists());
        let r = run_item(&e, items.iter().find(|i| i.id == "win_recycle_bin").unwrap(), &fake);
        assert!(r.ok);
        assert!(fake.0.lock().unwrap().contains(&"recycle_clear".to_string()));
    }

    #[test]
    fn browser_cleaning_never_touches_cookies_or_passwords() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path(), true);
        let ud = e.local.clone().unwrap().join("Google").join("Chrome").join("User Data");
        write(&ud.join("Default").join("Cache").join("Cache_Data").join("f_1"), 900, 2);
        write(&ud.join("Profile 2").join("GPUCache").join("g"), 100, 2);
        write(&ud.join("Default").join("Network").join("Cookies"), 50, 30);
        write(&ud.join("Default").join("Login Data"), 60, 30);
        write(&ud.join("Default").join("History"), 70, 30);
        let items = catalog(&e);
        let fake = Fake(Mutex::new(vec![]));
        let it = items.iter().find(|i| i.id == "br_chrome").unwrap();
        let r = run_item(&e, it, &fake);
        assert_eq!(r.freed_bytes, 1000);
        assert!(ud.join("Default").join("Network").join("Cookies").exists());
        assert!(ud.join("Default").join("Login Data").exists());
        assert!(ud.join("Default").join("History").exists());
    }

    #[test]
    fn game_cleaning_removes_logs_but_never_saves_or_config() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path(), true);
        let dir = d.path().join("G").join("Games").join("MioGioco");
        write(&dir.join("Logs").join("a.log"), 100, 5);
        write(&dir.join("Saved").join("Logs").join("b.log"), 200, 5);
        write(&dir.join("Saved").join("Crashes").join("c.dmp"), 300, 5);
        write(&dir.join("Saved").join("SaveGames").join("slot.sav"), 999, 400);
        write(&dir.join("Saved").join("Config").join("Engine.ini"), 888, 400);
        write(&dir.join("Saved").join("Logs").join("SaveGames").join("x.sav"), 777, 400);
        write(&dir.join("savegames").join("Logs").join("y.log"), 555, 400);
        write(&dir.join("Content").join("level.pak"), 5000, 400);
        write(&dir.join("crash.dmp"), 40, 5);
        write(&dir.join("Cache").join("blob"), 60, 5);
        let g = GameProfile { id: "custom:mio".into(), name: "Mio Gioco".into(), install_dir: dir.clone(), launcher: "manuale".into(), app_id: None, process_names: vec![], custom: true };
        let items = game_items(&e, &g);
        let fake = Fake(Mutex::new(vec![]));
        let entries = scan(&e, &items, &fake);
        let logs = entries.iter().find(|x| x.id.ends_with(":logs")).unwrap();
        assert_eq!(logs.bytes, Some(100 + 200 + 300 + 40), "solo log e dump: niente salvataggi/config/contenuti");
        assert!(logs.selected);
        let cache = entries.iter().find(|x| x.id.ends_with(":cache")).unwrap();
        assert_eq!(cache.bytes, Some(60));
        assert!(!cache.selected && cache.caution.is_some());
        for i in &items {
            run_item(&e, i, &fake);
        }
        for keep in [
            dir.join("Saved").join("SaveGames").join("slot.sav"),
            dir.join("Saved").join("Config").join("Engine.ini"),
            dir.join("Saved").join("Logs").join("SaveGames").join("x.sav"),
            dir.join("savegames").join("Logs").join("y.log"),
            dir.join("Content").join("level.pak"),
        ] {
            assert!(keep.exists(), "{} non andava toccato", keep.display());
        }
        assert!(!dir.join("Logs").join("a.log").exists() && !dir.join("crash.dmp").exists() && !dir.join("Saved").join("Logs").join("b.log").exists());
    }

    #[test]
    fn unreal_style_user_data_is_found_by_game_name() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path(), true);
        let local = e.local.clone().unwrap();
        write(&local.join("MioGioco").join("Saved").join("Logs").join("l.log"), 111, 5);
        write(&local.join("MioGioco").join("Saved").join("Config").join("c.ini"), 222, 5);
        write(&local.join("AltroGioco").join("Saved").join("Logs").join("m.log"), 333, 5);
        let dir = d.path().join("G").join("Games").join("Mio Gioco");
        fs::create_dir_all(&dir).unwrap();
        let g = GameProfile { id: "custom:mio-gioco".into(), name: "Mio Gioco".into(), install_dir: dir, launcher: "manuale".into(), app_id: None, process_names: vec![], custom: true };
        let items = game_items(&e, &g);
        let fake = Fake(Mutex::new(vec![]));
        let entries = scan(&e, &items, &fake);
        assert_eq!(entries.iter().find(|x| x.id.ends_with(":logs")).unwrap().bytes, Some(111), "solo la cartella del gioco giusto");
    }

    #[test]
    fn steam_shader_cache_path_comes_from_the_library_and_app_id() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path(), true);
        let lib = d.path().join("S").join("SteamLibrary");
        let dir = lib.join("steamapps").join("common").join("Gioco");
        let sc = lib.join("steamapps").join("shadercache").join("12345").join("blob");
        write(&sc, 2000, 3);
        write(&dir.join("g.exe"), 10, 100);
        let g = GameProfile { id: "steam:12345".into(), name: "Gioco".into(), install_dir: dir, launcher: "steam".into(), app_id: Some("12345".into()), process_names: vec![], custom: false };
        let items = game_items(&e, &g);
        let sh = items.iter().find(|i| i.id.ends_with(":shader")).unwrap();
        assert_eq!(scan(&e, std::slice::from_ref(sh), &Fake(Mutex::new(vec![])))[0].bytes, Some(2000));
        // app id non numerico: nessuna voce shader
        let bad = GameProfile { app_id: Some("../x".into()), ..g };
        assert!(!game_items(&e, &bad).iter().any(|i| i.id.ends_with(":shader")));
    }

    #[test]
    fn unsafe_game_folders_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path(), true);
        assert!(!is_safe_game_root(Path::new("/"), &e));
        assert!(!is_safe_game_root(&e.windir, &e));
        assert!(!is_safe_game_root(&e.windir.join("System32"), &e));
        assert!(!is_safe_game_root(&e.local.clone().unwrap(), &e));
        assert!(!is_safe_game_root(&d.path().join("a").join("..").join("b").join("c"), &e));
        assert!(!is_safe_game_root(Path::new("relativa/x"), &e));
        assert!(is_safe_game_root(&d.path().join("G").join("Games").join("X"), &e));
        let g = GameProfile { id: "custom:x".into(), name: "X".into(), install_dir: e.windir.clone(), launcher: "manuale".into(), app_id: None, process_names: vec![], custom: true };
        assert!(game_items(&e, &g).is_empty());
    }

    #[test]
    fn slug_is_safe_and_stable() {
        assert_eq!(slug("League of Legends!"), "league-of-legends");
        assert_eq!(slug("../../etc"), "etc");
        assert_eq!(slug("  "), "");
    }
}
