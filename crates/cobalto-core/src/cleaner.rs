//! Motore di pulizia. Regole di sicurezza:
//! * le cartelle da pulire sono decise dal programma (mai dall'interfaccia);
//! * si può escludere per nome intere sottocartelle (salvataggi, configurazioni…);
//! * si toccano solo file più vecchi di una soglia (default 24 ore);
//! * link simbolici e punti di giunzione non vengono seguiti né eliminati;
//! * non si eliminano mai cartelle personali (Documenti, Desktop, Download, radice del disco);
//! * i file in uso vengono semplicemente saltati.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Debug, Default)]
pub struct ScanResult {
    pub bytes: u64,
    pub files: u64,
    pub truncated: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CleanResult {
    pub freed_bytes: u64,
    pub deleted_files: u64,
    pub skipped_files: u64,
    pub errors: Vec<String>,
    pub truncated: bool,
}

/// Opzioni di una pulizia. `skip_dirs`: nomi di cartelle (minuscolo) in cui non si entra mai
/// (es. salvataggi e configurazioni dei giochi).
#[derive(Clone, Copy)]
pub struct Opts<'a> {
    pub min_age: Duration,
    pub time_limit: Duration,
    pub skip_dirs: &'a [&'a str],
}

fn env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Una radice è accettabile solo se è profonda, assoluta e non è una cartella personale.
pub fn is_safe_root(p: &Path) -> bool {
    if !p.is_absolute() || p.components().count() < 3 {
        return false;
    }
    let lower = p.to_string_lossy().to_lowercase().replace('/', "\\");
    let trimmed = lower.trim_end_matches('\\');
    for personal in ["documents", "documenti", "desktop", "downloads", "pictures", "immagini", "music", "musica", "videos", "onedrive"] {
        if trimmed.ends_with(&format!("\\{personal}")) {
            return false;
        }
    }
    for var in ["USERPROFILE", "HOME"] {
        if let Some(h) = env(var) {
            if h.to_string_lossy().to_lowercase().replace('/', "\\").trim_end_matches('\\') == trimmed {
                return false;
            }
        }
    }
    true
}

#[cfg(windows)]
fn is_reparse(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn is_reparse(_meta: &fs::Metadata) -> bool {
    false
}

fn old_enough(meta: &fs::Metadata, min_age: Duration, now: SystemTime) -> bool {
    match meta.modified().ok().and_then(|m| now.duration_since(m).ok()) {
        Some(age) => age >= min_age,
        None => false, // data non leggibile o nel futuro: per prudenza non si tocca
    }
}

fn skipped_dir(name: &std::ffi::OsStr, skip: &[&str]) -> bool {
    let n = name.to_string_lossy().to_lowercase();
    skip.iter().any(|s| *s == n)
}

/// Percorre una radice. Con `delete` elimina i file abbastanza vecchi; altrimenti li conta soltanto.
fn walk(root: &Path, o: &Opts, delete: bool, started: Instant, out: &mut CleanResult, counted: &mut ScanResult) {
    let now = SystemTime::now();
    let mut stack = vec![root.to_path_buf()];
    let mut dirs: Vec<PathBuf> = Vec::new();
    while let Some(dir) = stack.pop() {
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(e) => {
                if delete && out.errors.len() < 20 {
                    out.errors.push(format!("{}: {e}", dir.display()));
                }
                continue;
            }
        };
        for e in rd.flatten() {
            if started.elapsed() > o.time_limit {
                out.truncated = true;
                counted.truncated = true;
                break;
            }
            let path = e.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.file_type().is_symlink() || is_reparse(&meta) {
                continue;
            }
            if meta.is_dir() {
                if skipped_dir(&e.file_name(), o.skip_dirs) {
                    continue;
                }
                dirs.push(path.clone());
                stack.push(path);
            } else if meta.is_file() && old_enough(&meta, o.min_age, now) {
                if delete {
                    remove_one(&path, meta.len(), out);
                } else {
                    counted.bytes += meta.len();
                    counted.files += 1;
                }
            }
        }
        if out.truncated || counted.truncated {
            break;
        }
    }
    if delete {
        // Rimuove le sottocartelle rimaste vuote (dalla più profonda); fallisce da sola se non vuote.
        dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
        for d in dirs {
            let _ = fs::remove_dir(&d);
        }
    }
}

fn remove_one(path: &Path, len: u64, out: &mut CleanResult) {
    let mut res = fs::remove_file(path);
    if res.is_err() {
        // File di sola lettura: toglie l'attributo e riprova una volta.
        if let Ok(m) = fs::metadata(path) {
            let mut perm = m.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            let _ = fs::set_permissions(path, perm);
            res = fs::remove_file(path);
        }
    }
    match res {
        Ok(_) => {
            out.freed_bytes += len;
            out.deleted_files += 1;
        }
        Err(_) => out.skipped_files += 1, // in uso o protetto: va bene così
    }
}

/// Conta (senza toccare nulla) i file eliminabili nelle radici indicate.
pub fn scan_roots(roots: &[PathBuf], o: &Opts) -> ScanResult {
    let started = Instant::now();
    let mut counted = ScanResult::default();
    let mut scratch = CleanResult::default();
    for r in roots {
        if is_safe_root(r) && r.is_dir() {
            walk(r, o, false, started, &mut scratch, &mut counted);
        }
    }
    counted
}

/// Elimina i file abbastanza vecchi nelle radici indicate. Le radici non sicure vengono rifiutate.
pub fn clean_roots(roots: &[PathBuf], o: &Opts) -> CleanResult {
    let started = Instant::now();
    let mut out = CleanResult::default();
    let mut scratch = ScanResult::default();
    for r in roots {
        if !is_safe_root(r) {
            out.errors.push(format!("Cartella non pulibile in sicurezza: {}", r.display()));
        } else if r.is_dir() {
            walk(r, o, true, started, &mut out, &mut scratch);
        }
    }
    out
}

fn file_ok(f: &Path) -> Option<fs::Metadata> {
    let parent = f.parent()?;
    if !is_safe_root(parent) {
        return None;
    }
    let meta = fs::symlink_metadata(f).ok()?;
    if meta.file_type().is_symlink() || is_reparse(&meta) || !meta.is_file() {
        return None;
    }
    Some(meta)
}

/// Conta file singoli (es. MEMORY.DMP) abbastanza vecchi.
pub fn scan_files(files: &[PathBuf], min_age: Duration) -> ScanResult {
    let now = SystemTime::now();
    let mut r = ScanResult::default();
    for f in files {
        if let Some(m) = file_ok(f) {
            if old_enough(&m, min_age, now) {
                r.bytes += m.len();
                r.files += 1;
            }
        }
    }
    r
}

pub fn clean_files(files: &[PathBuf], min_age: Duration) -> CleanResult {
    let now = SystemTime::now();
    let mut out = CleanResult::default();
    for f in files {
        if let Some(m) = file_ok(f) {
            if old_enough(&m, min_age, now) {
                remove_one(f, m.len(), &mut out);
            }
        }
    }
    out
}

pub fn scan(root: &Path, min_age: Duration, time_limit: Duration) -> ScanResult {
    scan_roots(&[root.to_path_buf()], &Opts { min_age, time_limit, skip_dirs: &[] })
}

pub fn clean(root: &Path, min_age: Duration, time_limit: Duration) -> CleanResult {
    clean_roots(&[root.to_path_buf()], &Opts { min_age, time_limit, skip_dirs: &[] })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    fn write(p: &Path, n: usize) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        File::create(p).unwrap().write_all(&vec![1u8; n]).unwrap();
    }

    fn set_old(p: &Path, secs_ago: u64) {
        let t = SystemTime::now() - Duration::from_secs(secs_ago);
        File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
    }

    #[test]
    fn only_old_files_are_removed_and_recent_ones_are_kept() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("a").join("b").join("Temp");
        let old = root.join("sub").join("vecchio.tmp");
        let new = root.join("nuovo.tmp");
        write(&old, 1000);
        write(&new, 500);
        set_old(&old, 3 * 86_400);
        let s = scan(&root, Duration::from_secs(86_400), Duration::from_secs(5));
        assert_eq!((s.files, s.bytes), (1, 1000));
        let c = clean(&root, Duration::from_secs(86_400), Duration::from_secs(5));
        assert_eq!((c.deleted_files, c.freed_bytes), (1, 1000));
        assert!(!old.exists());
        assert!(new.exists(), "i file recenti non si toccano");
        assert!(root.exists(), "la radice non viene mai eliminata");
        assert!(!root.join("sub").exists(), "le sottocartelle svuotate vengono rimosse");
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_not_followed() {
        let d = tempfile::tempdir().unwrap();
        let outside = d.path().join("x").join("y").join("importante");
        let precious = outside.join("dato.txt");
        write(&precious, 10);
        set_old(&precious, 10 * 86_400);
        let root = d.path().join("a").join("b").join("Temp");
        fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        let c = clean(&root, Duration::from_secs(1), Duration::from_secs(5));
        assert_eq!(c.deleted_files, 0);
        assert!(precious.exists(), "un link non deve portare fuori dalla cartella");
    }

    #[test]
    fn unsafe_roots_are_refused() {
        assert!(!is_safe_root(Path::new("/")));
        assert!(!is_safe_root(Path::new("/home")));
        assert!(!is_safe_root(Path::new("relativo/path")));
        assert!(!is_safe_root(Path::new("/home/utente/Documents")));
        assert!(!is_safe_root(Path::new(r"C:\Users\x\Desktop")));
        // Una cartella temporanea profonda e non personale è accettabile (percorso assoluto nel formato del sistema).
        #[cfg(windows)]
        assert!(is_safe_root(Path::new(r"C:\Users\utente\AppData\Local\Temp")));
        #[cfg(not(windows))]
        assert!(is_safe_root(Path::new("/home/utente/.cache/tmp")));
        let d = tempfile::tempdir().unwrap();
        let c = clean(Path::new("/"), Duration::from_secs(0), Duration::from_secs(1));
        assert!(c.deleted_files == 0 && !c.errors.is_empty());
        drop(d);
    }

    #[test]
    fn skip_dirs_and_single_files_are_respected() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("a").join("b").join("Gioco");
        let log = root.join("Logs").join("x.log");
        let save = root.join("Logs").join("SaveGames").join("slot1.sav");
        let cfg = root.join("Logs").join("Config").join("g.ini");
        for (p, n) in [(&log, 100), (&save, 200), (&cfg, 300)] {
            write(p, n);
            set_old(p, 5 * 86_400);
        }
        let o = Opts { min_age: Duration::from_secs(3600), time_limit: Duration::from_secs(5), skip_dirs: &["savegames", "config"] };
        let r = scan_roots(&[root.join("Logs")], &o);
        assert_eq!((r.files, r.bytes), (1, 100), "salvataggi e configurazioni non si contano nemmeno");
        let c = clean_roots(&[root.join("Logs")], &o);
        assert_eq!(c.deleted_files, 1);
        assert!(!log.exists() && save.exists() && cfg.exists(), "salvataggi e configurazioni restano intatti");
        // file singolo
        let dump = d.path().join("a").join("b").join("MEMORY.DMP");
        write(&dump, 50);
        set_old(&dump, 3 * 86_400);
        assert_eq!(scan_files(std::slice::from_ref(&dump), Duration::from_secs(86_400)).bytes, 50);
        let c = clean_files(std::slice::from_ref(&dump), Duration::from_secs(86_400));
        assert_eq!(c.freed_bytes, 50);
        assert!(!dump.exists());
        // un file recente non si tocca
        let fresh = d.path().join("a").join("b").join("nuovo.dmp");
        write(&fresh, 5);
        assert_eq!(clean_files(std::slice::from_ref(&fresh), Duration::from_secs(86_400)).deleted_files, 0);
        assert!(fresh.exists());
    }
}
