//! Pulizia dei file temporanei. Regole di sicurezza:
//! * le cartelle da pulire sono decise dal programma (mai dall'interfaccia);
//! * si toccano solo file più vecchi di una soglia (default 24 ore);
//! * link simbolici e punti di giunzione non vengono seguiti né eliminati;
//! * non si eliminano mai cartelle personali (Documenti, Desktop, Download, radice del disco);
//! * i file in uso vengono semplicemente saltati.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Debug)]
pub struct CleanTarget {
    pub id: &'static str,
    pub label: &'static str,
    pub path: PathBuf,
    pub needs_admin: bool,
    /// "A" sicura, "B" consigliata, "C" avanzata
    pub tier: &'static str,
    pub note: &'static str,
}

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

fn env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn targets() -> Vec<CleanTarget> {
    let mut v = Vec::new();
    v.push(CleanTarget { id: "user_temp", label: "File temporanei dell'utente", path: crate::paths::user_temp(), needs_admin: false, tier: "A", note: "Cartella %TEMP%: i programmi la usano per file di lavoro che possono ricreare." });
    if let Some(local) = crate::paths::local_app_data() {
        v.push(CleanTarget { id: "wer", label: "Rapporti di errore di Windows (utente)", path: local.join("Microsoft").join("Windows").join("WER"), needs_admin: false, tier: "A", note: "Rapporti di arresto anomalo già inviati o in coda." });
        v.push(CleanTarget { id: "crash_dumps", label: "Dump di arresto anomalo dei programmi", path: local.join("CrashDumps"), needs_admin: false, tier: "A", note: "File .dmp lasciati da programmi andati in crash." });
        v.push(CleanTarget { id: "d3d_cache", label: "Cache shader DirectX", path: local.join("D3DSCache"), needs_admin: false, tier: "B", note: "Windows la ricostruisce, ma il primo avvio dei giochi dopo la pulizia può avere piccoli rallentamenti." });
        v.push(CleanTarget { id: "chrome_cache", label: "Cache di Google Chrome", path: local.join("Google").join("Chrome").join("User Data").join("Default").join("Cache"), needs_admin: false, tier: "B", note: "Solo cache: non tocca password, cookie o cronologia. Le pagine si ricaricheranno più lentamente la prima volta." });
        v.push(CleanTarget { id: "edge_cache", label: "Cache di Microsoft Edge", path: local.join("Microsoft").join("Edge").join("User Data").join("Default").join("Cache"), needs_admin: false, tier: "B", note: "Solo cache: non tocca password, cookie o cronologia." });
    }
    if cfg!(windows) {
        v.push(CleanTarget { id: "win_temp", label: "File temporanei di Windows", path: crate::paths::windir().join("Temp"), needs_admin: true, tier: "C", note: "Richiede amministratore." });
    }
    v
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

pub fn scan(root: &Path, min_age: Duration, time_limit: Duration) -> ScanResult {
    let mut out = ScanResult::default();
    if !is_safe_root(root) || !root.is_dir() {
        return out;
    }
    let started = Instant::now();
    let now = SystemTime::now();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for e in rd.flatten() {
            if started.elapsed() > time_limit {
                out.truncated = true;
                return out;
            }
            let meta = match fs::symlink_metadata(e.path()) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.file_type().is_symlink() || is_reparse(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(e.path());
            } else if meta.is_file() && old_enough(&meta, min_age, now) {
                out.bytes += meta.len();
                out.files += 1;
            }
        }
    }
    out
}

pub fn clean(root: &Path, min_age: Duration, time_limit: Duration) -> CleanResult {
    let mut out = CleanResult::default();
    if !is_safe_root(root) || !root.is_dir() {
        out.errors.push(format!("Cartella non pulibile in sicurezza: {}", root.display()));
        return out;
    }
    let started = Instant::now();
    let now = SystemTime::now();
    let mut stack = vec![root.to_path_buf()];
    let mut dirs: Vec<PathBuf> = Vec::new();
    while let Some(dir) = stack.pop() {
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(e) => {
                if out.errors.len() < 20 {
                    out.errors.push(format!("{}: {e}", dir.display()));
                }
                continue;
            }
        };
        for e in rd.flatten() {
            if started.elapsed() > time_limit {
                out.truncated = true;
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
                dirs.push(path.clone());
                stack.push(path);
            } else if meta.is_file() && old_enough(&meta, min_age, now) {
                let len = meta.len();
                let mut res = fs::remove_file(&path);
                if res.is_err() {
                    // File di sola lettura: toglie l'attributo e riprova una volta.
                    if let Ok(m) = fs::metadata(&path) {
                        let mut perm = m.permissions();
                        #[allow(clippy::permissions_set_readonly_false)]
                        perm.set_readonly(false);
                        let _ = fs::set_permissions(&path, perm);
                        res = fs::remove_file(&path);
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
        }
        if out.truncated {
            break;
        }
    }
    // Rimuove le sottocartelle rimaste vuote (dalla più profonda); fallisce da sola se non vuote.
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = fs::remove_dir(&d);
    }
    out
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
}
