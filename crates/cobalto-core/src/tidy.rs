//! «Fai spazio»: download dimenticati, file doppi e pesi nascosti, con lo spostamento nel Cestino.
//!
//! Regole (coperte da test):
//! * la scansione è in sola lettura e non segue collegamenti né file «solo online» di OneDrive (non li scarica);
//! * i file doppi sono identici byte per byte: stessa dimensione, stesso impronta SHA-256 sull'intero contenuto;
//! * l'interfaccia manda gli *id* della scansione, mai percorsi: il nucleo ricontrolla che il file esista ancora, non sia
//!   cambiato, stia nelle cartelle scansionate e che di un gruppo di doppioni resti almeno una copia;
//! * si sposta nel Cestino, non si elimina per sempre; nulla è preselezionato;
//! * il «tempo di ultima modifica» non è «ultimo uso»: Cobalto non dice che un file «non serve».

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const BIG_MIN: u64 = 100 * 1024 * 1024;
pub const DUP_MIN: u64 = 1024 * 1024;
const MAX_FILES: u64 = 400_000;
const MAX_TRASH: usize = 300;
const SKIP_DIRS: [&str; 6] = ["node_modules", ".git", "$recycle.bin", "system volume information", "appdata", "__pycache__"];

#[derive(Clone, Debug, Default)]
pub struct Roots {
    /// Cartelle dove cercare i file grandi dimenticati.
    pub big: Vec<PathBuf>,
    /// Cartelle personali dove cercare i doppioni.
    pub dup: Vec<PathBuf>,
}

impl Roots {
    /// Cartelle personali dell'utente (e, se presente, la copia sincronizzata di OneDrive).
    pub fn from_env() -> Roots {
        let mut homes: Vec<PathBuf> = Vec::new();
        for var in ["USERPROFILE", "HOME"] {
            if let Some(h) = std::env::var_os(var).filter(|v| !v.is_empty()) {
                let h = PathBuf::from(h);
                if !homes.contains(&h) {
                    homes.push(h);
                }
            }
        }
        for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Some(h) = std::env::var_os(var).filter(|v| !v.is_empty()) {
                let h = PathBuf::from(h);
                if !homes.contains(&h) {
                    homes.push(h);
                }
            }
        }
        let mut r = Roots::default();
        for h in &homes {
            for n in ["Downloads", "Desktop"] {
                r.big.push(h.join(n));
            }
            for n in ["Downloads", "Documents", "Desktop", "Pictures", "Videos", "Music"] {
                r.dup.push(h.join(n));
            }
        }
        r.big.retain(|p| p.is_dir());
        r.dup.retain(|p| p.is_dir());
        r
    }

    fn all(&self) -> Vec<&PathBuf> {
        self.big.iter().chain(self.dup.iter()).collect()
    }
}

#[derive(Clone, Debug)]
pub struct Rec {
    pub path: PathBuf,
    pub size: u64,
    pub mtime_ms: i64,
}

#[derive(Default, Clone, Debug)]
pub struct Registry {
    pub items: BTreeMap<String, Rec>,
    pub groups: Vec<Vec<String>>,
    pub roots: Vec<PathBuf>,
}

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TidyFile"))]
pub struct FileItem {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub size: u64,
    pub modified_ms: i64,
    pub age_days: i64,
    pub ext: String,
}

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TidyGroup"))]
pub struct DupGroup {
    pub id: String,
    pub size: u64,
    pub files: Vec<FileItem>,
    /// Quanto si libererebbe tenendo una sola copia.
    pub reclaimable: u64,
}

#[derive(Serialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TidyScan"))]
pub struct FileScan {
    pub big: Vec<FileItem>,
    pub groups: Vec<DupGroup>,
    pub reclaimable_bytes: u64,
    /// La ricerca si è fermata per tempo o numero di file: potrebbero mancare dei risultati.
    pub partial: bool,
    pub scanned_files: u64,
    pub elapsed_ms: u64,
    pub folders: Vec<String>,
}

#[cfg(windows)]
fn skip_attrs(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // reparse point (collegamenti, file solo online di OneDrive), nascosto, di sistema
    m.file_attributes() & (0x400 | 0x2 | 0x4) != 0
}
#[cfg(not(windows))]
fn skip_attrs(_m: &fs::Metadata) -> bool {
    false
}

fn mtime_ms(m: &fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

struct Found {
    path: PathBuf,
    size: u64,
    mtime: i64,
}

/// Cammina una cartella senza seguire collegamenti. Si ferma allo scadere del tempo o dopo `MAX_FILES` file.
fn walk(root: &Path, min: u64, started: Instant, limit: Duration, seen: &mut u64, stopped: &mut bool, out: &mut Vec<Found>) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            if started.elapsed() > limit || *seen >= MAX_FILES {
                *stopped = true;
                return;
            }
            let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
            if m.file_type().is_symlink() || skip_attrs(&m) {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            if m.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                    stack.push(e.path());
                }
            } else if m.is_file() {
                *seen += 1;
                if m.len() >= min {
                    out.push(Found { path: e.path(), size: m.len(), mtime: mtime_ms(&m) });
                }
            }
        }
    }
}

fn hash_file(path: &Path, only_edges: bool, started: Instant, limit: Duration) -> Option<[u8; 32]> {
    let mut f = fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut h = Sha256::new();
    h.update(len.to_le_bytes());
    let mut buf = vec![0u8; 1 << 20];
    if only_edges {
        const EDGE: u64 = 64 * 1024;
        let n = f.read(&mut buf[..EDGE as usize]).ok()?;
        h.update(&buf[..n]);
        if len > EDGE * 2 {
            f.seek(SeekFrom::Start(len - EDGE)).ok()?;
            let n = f.read(&mut buf[..EDGE as usize]).ok()?;
            h.update(&buf[..n]);
        }
    } else {
        loop {
            if started.elapsed() > limit {
                return None;
            }
            let n = f.read(&mut buf).ok()?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
        }
    }
    Some(h.finalize().into())
}

fn item_of(id: &str, r: &Rec, now: i64) -> FileItem {
    let name = r.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let ext = Path::new(&name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    FileItem {
        id: id.into(),
        name,
        folder: r.path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        size: r.size,
        modified_ms: r.mtime_ms,
        age_days: ((now - r.mtime_ms).max(0) / 86_400_000),
        ext,
    }
}

pub fn scan(roots: &Roots, limit: Duration) -> (FileScan, Registry) {
    let started = Instant::now();
    let mut seen = 0u64;
    let mut stopped = false;
    let mut reg = Registry { roots: roots.all().into_iter().cloned().collect(), ..Default::default() };
    let mut next = 0usize;
    let mut ids_by_path: HashMap<PathBuf, String> = HashMap::new();
    let mut id_of = |reg: &mut Registry, f: &Found| -> String {
        if let Some(id) = ids_by_path.get(&f.path) {
            return id.clone();
        }
        next += 1;
        let id = format!("f{next}");
        reg.items.insert(id.clone(), Rec { path: f.path.clone(), size: f.size, mtime_ms: f.mtime });
        ids_by_path.insert(f.path.clone(), id.clone());
        id
    };
    let now = now_ms();

    // File grandi in Download e Scrivania.
    let mut big: Vec<Found> = Vec::new();
    for r in &roots.big {
        walk(r, BIG_MIN, started, limit, &mut seen, &mut stopped, &mut big);
    }
    big.sort_by_key(|f| std::cmp::Reverse(f.size));
    big.dedup_by(|a, b| a.path == b.path);
    big.truncate(40);
    let big_items: Vec<FileItem> = big
        .iter()
        .map(|f| {
            let id = id_of(&mut reg, f);
            item_of(&id, &reg.items[&id], now)
        })
        .collect();

    // Doppioni nelle cartelle personali.
    let mut cands: Vec<Found> = Vec::new();
    for r in &roots.dup {
        walk(r, DUP_MIN, started, limit, &mut seen, &mut stopped, &mut cands);
    }
    cands.sort_by(|a, b| a.path.cmp(&b.path));
    cands.dedup_by(|a, b| a.path == b.path);
    let mut by_size: BTreeMap<u64, Vec<&Found>> = BTreeMap::new();
    for f in &cands {
        by_size.entry(f.size).or_default().push(f);
    }
    let mut groups: Vec<DupGroup> = Vec::new();
    'sizes: for (size, same) in by_size.iter().rev().filter(|(_, v)| v.len() >= 2) {
        let mut edge: HashMap<[u8; 32], Vec<&Found>> = HashMap::new();
        for f in same {
            if started.elapsed() > limit {
                stopped = true;
                break 'sizes;
            }
            if let Some(h) = hash_file(&f.path, true, started, limit) {
                edge.entry(h).or_default().push(f);
            }
        }
        for (_, cand) in edge.into_iter().filter(|(_, v)| v.len() >= 2) {
            let mut full: HashMap<[u8; 32], Vec<&Found>> = HashMap::new();
            for f in cand {
                match hash_file(&f.path, false, started, limit) {
                    Some(h) => full.entry(h).or_default().push(f),
                    None => {
                        stopped = true;
                        continue 'sizes;
                    }
                }
            }
            for (_, same_content) in full.into_iter().filter(|(_, v)| v.len() >= 2) {
                let mut files = same_content;
                files.sort_by_key(|f| (f.mtime, f.path.clone()));
                let ids: Vec<String> = files.iter().map(|f| id_of(&mut reg, f)).collect();
                reg.groups.push(ids.clone());
                groups.push(DupGroup {
                    id: format!("g{}", reg.groups.len()),
                    size: *size,
                    reclaimable: *size * (ids.len() as u64 - 1),
                    files: ids.iter().map(|id| item_of(id, &reg.items[id], now)).collect(),
                });
            }
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.reclaimable));
    // Gli id dei gruppi seguono l'ordine finale.
    let order: Vec<Vec<String>> = groups.iter().map(|g| g.files.iter().map(|f| f.id.clone()).collect()).collect();
    reg.groups = order;
    for (i, g) in groups.iter_mut().enumerate() {
        g.id = format!("g{}", i + 1);
    }
    groups.truncate(60);
    reg.groups.truncate(60);
    // Il registro tiene solo ciò che l'interfaccia può vedere.
    let visible: std::collections::HashSet<&String> = big_items.iter().map(|f| &f.id).chain(groups.iter().flat_map(|g| g.files.iter().map(|f| &f.id))).collect();
    reg.items.retain(|k, _| visible.contains(k));
    let reclaimable: u64 = groups.iter().map(|g| g.reclaimable).sum();
    let fs = FileScan {
        big: big_items,
        groups,
        reclaimable_bytes: reclaimable,
        partial: stopped,
        scanned_files: seen,
        elapsed_ms: started.elapsed().as_millis() as u64,
        folders: reg.roots.iter().map(|p| p.to_string_lossy().to_string()).collect(),
    };
    (fs, reg)
}

#[derive(Debug, Clone)]
pub struct ToTrash {
    pub id: String,
    pub path: PathBuf,
    pub size: u64,
}

/// Controlla gli id scelti dall'utente contro la scansione e il disco. Qualunque dubbio rifiuta tutto.
pub fn plan_trash(reg: &Registry, ids: &[String]) -> Result<Vec<ToTrash>, String> {
    if ids.is_empty() {
        return Err("Non hai scelto nessun file.".into());
    }
    if ids.len() > MAX_TRASH {
        return Err(format!("Troppi file in una volta (massimo {MAX_TRASH})."));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for id in ids {
        if !seen.insert(id.clone()) {
            return Err("Lo stesso file è scelto due volte.".into());
        }
        let rec = reg.items.get(id).ok_or("File non presente nell'ultima ricerca: rifai la ricerca.")?;
        if rec.path.components().any(|c| matches!(c, std::path::Component::ParentDir)) || !reg.roots.iter().any(|r| rec.path.starts_with(r)) {
            return Err("Un file è fuori dalle cartelle controllate: non lo tocco.".into());
        }
        check_unchanged(rec)?;
        out.push(ToTrash { id: id.clone(), path: rec.path.clone(), size: rec.size });
    }
    // Di ogni gruppo di doppioni deve restare almeno una copia, ancora presente e uguale a come era.
    for g in &reg.groups {
        let chosen = g.iter().filter(|i| seen.contains(*i)).count();
        if chosen == 0 {
            continue;
        }
        let survivors: Vec<&String> = g.iter().filter(|i| !seen.contains(*i)).collect();
        if survivors.is_empty() {
            return Err("In un gruppo di doppioni hai scelto tutte le copie: ne deve restare almeno una.".into());
        }
        if !survivors.iter().any(|i| reg.items.get(*i).map(|r| check_unchanged(r).is_ok()).unwrap_or(false)) {
            return Err("La copia che dovrebbe restare non c'è più o è cambiata: rifai la ricerca prima di togliere altro.".into());
        }
    }
    Ok(out)
}

fn check_unchanged(rec: &Rec) -> Result<(), String> {
    let m = fs::symlink_metadata(&rec.path).map_err(|_| "Un file non c'è più: rifai la ricerca.".to_string())?;
    if m.file_type().is_symlink() || !m.is_file() || skip_attrs(&m) {
        return Err("Un file non è più un file normale: non lo tocco.".into());
    }
    if m.len() != rec.size || mtime_ms(&m) != rec.mtime_ms {
        return Err("Un file è cambiato dopo la ricerca: rifai la ricerca.".into());
    }
    Ok(())
}

/// Peso di una cartella (sola lettura, con limite di tempo). `None` = non calcolabile in tempo.
pub fn dir_size(root: &Path, limit: Duration) -> Option<u64> {
    let started = Instant::now();
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let rd = fs::read_dir(&d).ok()?;
        for e in rd.flatten() {
            if started.elapsed() > limit {
                return None;
            }
            let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                stack.push(e.path());
            } else {
                total += m.len();
            }
        }
    }
    Some(total)
}

/// Windows li risparmia o li ricrea: la guida lo spiega, Cobalto non li tocca.
pub fn hidden_weights(system_drive: &Path, is_laptop: Option<bool>, limit: Duration) -> Vec<serde_json::Value> {
    use serde_json::json;
    let mut v = Vec::new();
    let old = system_drive.join("Windows.old");
    if old.is_dir() {
        let size = dir_size(&old, limit);
        v.push(json!({
            "id": "windows_old", "title": "Windows.old", "bytes": size,
            "detail": "La copia della versione precedente di Windows, rimasta dopo un grande aggiornamento. Windows la cancella da solo dopo qualche settimana; se vuoi liberarla prima, usa «Impostazioni di archiviazione» → «Versioni precedenti di Windows». Cobalto non la cancella.",
            "action": "storage",
        }));
    }
    let hib = system_drive.join("hiberfil.sys");
    if let Ok(m) = fs::metadata(&hib) {
        let hint = if is_laptop == Some(true) {
            "È il file dell'ibernazione e dell'avvio veloce. Su un portatile di solito conviene tenerlo: serve a non perdere il lavoro se la batteria si scarica."
        } else {
            "È il file dell'ibernazione e dell'avvio veloce. Se non usi mai l'ibernazione puoi disattivarla da «Prompt dei comandi» come amministratore con «powercfg /hibernate off»; per riattivarla «powercfg /hibernate on». Disattivandola, l'avvio veloce non funziona più. Cobalto non lo fa da solo."
        };
        v.push(json!({ "id": "hiberfil", "title": "File di ibernazione", "bytes": m.len(), "detail": hint, "action": null }));
    }
    v
}

/// Programmi che altri programmi o Windows possono usare: Cobalto non li propone per la rimozione.
fn is_shared_component(a: &crate::lists::AppInfo) -> bool {
    let n = a.name.to_lowercase();
    let p = a.publisher.to_lowercase();
    ["redistributable", "runtime", "driver", "framework", ".net", "windows", "directx", "vulkan", "physx", "webview2", "chipset", "firmware", "bios"].iter().any(|k| n.contains(k))
        || (p.contains("microsoft") && (n.contains("visual c++") || n.contains("update")))
}

fn parse_install_date(d: &str) -> Option<String> {
    let d = d.trim();
    if d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()) {
        let (y, m, dd) = (&d[0..4], &d[4..6], &d[6..8]);
        let (mi, di): (u32, u32) = (m.parse().ok()?, dd.parse().ok()?);
        if y >= "1990" && (1..=12).contains(&mi) && (1..=31).contains(&di) {
            return Some(format!("{y}-{m}-{dd}"));
        }
    }
    None
}

/// I programmi che occupano più spazio, con data di installazione se Windows la conosce. Niente giudizi sull'uso:
/// Windows non dice quanto spesso un programma viene aperto.
pub fn heavy_apps(apps: &[crate::lists::AppInfo], min_mb: f64, max: usize) -> Vec<serde_json::Value> {
    let mut v: Vec<&crate::lists::AppInfo> = apps.iter().filter(|a| a.size_kb.map(|k| k.is_finite() && k / 1024.0 >= min_mb).unwrap_or(false) && !is_shared_component(a)).collect();
    v.sort_by(|a, b| b.size_kb.unwrap_or(0.0).partial_cmp(&a.size_kb.unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
    v.truncate(max);
    v.into_iter()
        .map(|a| {
            serde_json::json!({
                "name": a.name, "publisher": a.publisher, "version": a.version,
                "bytes": (a.size_kb.unwrap_or(0.0) * 1024.0) as u64,
                "installed": parse_install_date(&a.install_date),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_apps_are_sorted_skip_shared_components_and_never_claim_unused() {
        use crate::lists::AppInfo;
        let mk = |n: &str, p: &str, mb: f64, d: &str| AppInfo { name: n.into(), publisher: p.into(), size_kb: Some(mb * 1024.0), install_date: d.into(), ..Default::default() };
        let apps = vec![
            mk("Gioco grosso", "Studio", 60_000.0, "20230415"),
            mk("Editor video", "Ditta", 4_000.0, ""),
            mk("NVIDIA Graphics Driver 551", "NVIDIA", 900.0, "20240101"),
            mk("Microsoft Visual C++ 2015-2022 Redistributable (x64)", "Microsoft", 300.0, ""),
            mk("Piccolo", "X", 20.0, ""),
            AppInfo { name: "Senza dimensione".into(), ..Default::default() },
        ];
        let v = heavy_apps(&apps, 200.0, 10);
        assert_eq!(v.len(), 2, "{v:?}");
        assert_eq!(v[0]["name"], "Gioco grosso");
        assert_eq!(v[0]["installed"], "2023-04-15");
        assert!(v[1]["installed"].is_null());
        assert!(v[0].get("unused").is_none() && v[0].get("last_used").is_none());
        assert_eq!(parse_install_date("20231399"), None);
        assert_eq!(parse_install_date("abc"), None);
    }

    fn write(p: &Path, bytes: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    fn roots(d: &Path) -> Roots {
        Roots { big: vec![d.join("Downloads")], dup: vec![d.join("Downloads"), d.join("Documents")] }
    }

    fn big_data(seed: u8, n: usize) -> Vec<u8> {
        (0..n).map(|i| (i as u8).wrapping_mul(7).wrapping_add(seed)).collect()
    }

    #[test]
    fn finds_identical_files_but_not_same_size_different_content() {
        let d = tempfile::tempdir().unwrap();
        let a = big_data(1, 2 * 1024 * 1024);
        let b = big_data(2, 2 * 1024 * 1024); // stessa dimensione, contenuto diverso
        write(&d.path().join("Downloads/foto.zip"), &a);
        write(&d.path().join("Documents/copia di foto.zip"), &a);
        write(&d.path().join("Documents/altro.zip"), &b);
        write(&d.path().join("Documents/piccolo1.txt"), b"ciao");
        write(&d.path().join("Documents/piccolo2.txt"), b"ciao");
        let (s, _) = scan(&roots(d.path()), Duration::from_secs(20));
        assert_eq!(s.groups.len(), 1, "{:?}", s.groups);
        let g = &s.groups[0];
        assert_eq!(g.files.len(), 2);
        assert_eq!(g.reclaimable, 2 * 1024 * 1024);
        assert!(g.files.iter().all(|f| f.name.ends_with("foto.zip")));
        assert!(!s.partial);
    }

    #[test]
    fn files_that_differ_only_in_the_middle_are_not_doubles() {
        let d = tempfile::tempdir().unwrap();
        let mut a = big_data(3, 1024 * 1024 + 500_000);
        let mut b = a.clone();
        let mid = a.len() / 2;
        b[mid] ^= 0xFF; // uguali agli estremi, diversi al centro
        write(&d.path().join("Documents/a.bin"), &a);
        write(&d.path().join("Documents/b.bin"), &b);
        a.clear();
        let (s, _) = scan(&roots(d.path()), Duration::from_secs(20));
        assert!(s.groups.is_empty(), "il controllo completo deve scartarli");
    }

    #[test]
    fn big_forgotten_files_are_listed_with_age_and_nothing_is_claimed_about_use() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("Downloads/film.iso"), &vec![1u8; (BIG_MIN + 10) as usize]);
        write(&d.path().join("Downloads/nota.txt"), b"x");
        let (s, reg) = scan(&roots(d.path()), Duration::from_secs(60));
        assert_eq!(s.big.len(), 1);
        assert_eq!(s.big[0].name, "film.iso");
        assert_eq!(s.big[0].ext, "iso");
        assert_eq!(s.big[0].age_days, 0);
        assert!(reg.items.contains_key(&s.big[0].id));
    }

    #[test]
    fn skips_node_modules_hidden_dirs_and_symlinks() {
        let d = tempfile::tempdir().unwrap();
        let a = big_data(5, 1024 * 1024 + 10);
        write(&d.path().join("Documents/uno.bin"), &a);
        write(&d.path().join("Documents/progetto/node_modules/due.bin"), &a);
        write(&d.path().join("Documents/.git/tre.bin"), &a);
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.path().join("Documents/uno.bin"), d.path().join("Documents/link.bin")).unwrap();
        let (s, _) = scan(&roots(d.path()), Duration::from_secs(20));
        assert!(s.groups.is_empty(), "{:?}", s.groups);
    }

    #[test]
    fn time_limit_is_declared_as_partial() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..20 {
            write(&d.path().join(format!("Documents/f{i}.bin")), &big_data(i as u8, 1024 * 1024 + 1));
        }
        let (s, _) = scan(&roots(d.path()), Duration::from_nanos(1));
        assert!(s.partial);
    }

    fn make_group(d: &Path) -> (Registry, Vec<String>) {
        let a = big_data(9, 1024 * 1024 + 7);
        write(&d.join("Downloads/x.bin"), &a);
        write(&d.join("Documents/y.bin"), &a);
        write(&d.join("Documents/z.bin"), &a);
        let (s, reg) = scan(&roots(d), Duration::from_secs(20));
        assert_eq!(s.groups.len(), 1);
        let ids = s.groups[0].files.iter().map(|f| f.id.clone()).collect();
        (reg, ids)
    }

    #[test]
    fn trash_plan_always_keeps_one_copy() {
        let d = tempfile::tempdir().unwrap();
        let (reg, ids) = make_group(d.path());
        assert_eq!(ids.len(), 3);
        assert!(plan_trash(&reg, &ids).unwrap_err().contains("almeno una"));
        assert!(plan_trash(&reg, &ids[..2]).is_ok());
        assert!(plan_trash(&reg, &ids[..1]).is_ok());
        assert!(plan_trash(&reg, &[ids[0].clone(), ids[0].clone()]).unwrap_err().contains("due volte"));
        assert!(plan_trash(&reg, &[]).is_err());
        assert!(plan_trash(&reg, &["f999".into()]).is_err());
        assert!(plan_trash(&reg, &(0..400).map(|i| format!("f{i}")).collect::<Vec<_>>()).is_err());
    }

    #[test]
    fn trash_plan_refuses_changed_missing_or_vanished_survivor() {
        let d = tempfile::tempdir().unwrap();
        let (reg, ids) = make_group(d.path());
        // Il file da togliere è cambiato dopo la ricerca.
        let p = reg.items[&ids[0]].path.clone();
        fs::write(&p, b"modificato").unwrap();
        assert!(plan_trash(&reg, &ids[..1]).unwrap_err().contains("cambiato"));
        // La copia che dovrebbe restare è sparita: non si toglie nient'altro.
        let d = tempfile::tempdir().unwrap();
        let (reg, ids) = make_group(d.path());
        fs::remove_file(&reg.items[&ids[1]].path).unwrap();
        fs::remove_file(&reg.items[&ids[2]].path).unwrap();
        let e = plan_trash(&reg, &ids[..1]).unwrap_err();
        assert!(e.contains("non c'è più"), "{e}");
    }

    #[test]
    fn trash_plan_refuses_paths_outside_the_scanned_folders() {
        let d = tempfile::tempdir().unwrap();
        let (mut reg, ids) = make_group(d.path());
        let outside = tempfile::tempdir().unwrap();
        let f = outside.path().join("fuori.bin");
        fs::write(&f, b"abc").unwrap();
        let m = fs::metadata(&f).unwrap();
        reg.items.insert("fx".into(), Rec { path: f, size: 3, mtime_ms: mtime_ms(&m) });
        assert!(plan_trash(&reg, &["fx".into()]).unwrap_err().contains("fuori"));
        assert!(plan_trash(&reg, &ids[..1]).is_ok());
        // Un percorso con «..» non passa nemmeno se sembra dentro una cartella controllata.
        let sneaky = d.path().join("Documents/../Documents/y.bin");
        reg.items.insert("fy".into(), Rec { path: sneaky, size: 0, mtime_ms: 0 });
        assert!(plan_trash(&reg, &["fy".into()]).is_err());
    }

    #[test]
    fn hidden_weights_report_only_what_exists() {
        let d = tempfile::tempdir().unwrap();
        assert!(hidden_weights(d.path(), Some(false), Duration::from_secs(5)).is_empty());
        write(&d.path().join("Windows.old/a.bin"), &[0u8; 1000]);
        write(&d.path().join("Windows.old/sub/b.bin"), &[0u8; 500]);
        write(&d.path().join("hiberfil.sys"), &[0u8; 2000]);
        let v = hidden_weights(d.path(), Some(false), Duration::from_secs(5));
        assert_eq!(v.len(), 2);
        assert_eq!(v[0]["bytes"], serde_json::json!(1500));
        assert!(v[0]["detail"].as_str().unwrap().contains("non la cancella"));
        assert!(v[1]["detail"].as_str().unwrap().contains("powercfg /hibernate off"));
        // Su un portatile non si consiglia di disattivarla.
        let l = hidden_weights(d.path(), Some(true), Duration::from_secs(5));
        assert!(!l[1]["detail"].as_str().unwrap().contains("powercfg"));
    }
}
