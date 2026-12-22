//! Analisi dello spazio su disco (sola lettura): cartelle e file più grandi di un percorso.
//! Non segue collegamenti simbolici, ha un limite di tempo e dichiara quando il risultato è parziale.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "StorageEntry"))]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    /// `None` = non calcolata entro il limite di tempo.
    pub bytes: Option<u64>,
    pub files: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "BigFile"))]
pub struct FileEntry {
    pub path: String,
    pub bytes: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct StorageScan {
    pub path: String,
    pub entries: Vec<Entry>,
    pub big_files: Vec<FileEntry>,
    pub total_bytes: u64,
    pub partial: bool,
    pub scanned_files: u64,
    pub elapsed_ms: u64,
}

#[cfg(windows)]
fn reparse(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn reparse(_m: &fs::Metadata) -> bool {
    false
}

struct Walker {
    started: Instant,
    limit: Duration,
    files: u64,
    big: Vec<FileEntry>,
    timed_out: bool,
}

impl Walker {
    fn size_of(&mut self, root: &Path) -> (u64, u64) {
        let (mut bytes, mut files) = (0u64, 0u64);
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                if self.started.elapsed() > self.limit {
                    self.timed_out = true;
                    return (bytes, files);
                }
                let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
                if m.file_type().is_symlink() || reparse(&m) {
                    continue;
                }
                if m.is_dir() {
                    stack.push(e.path());
                } else if m.is_file() {
                    bytes += m.len();
                    files += 1;
                    self.files += 1;
                    if m.len() >= 100 * 1024 * 1024 {
                        self.big.push(FileEntry { path: e.path().to_string_lossy().to_string(), bytes: m.len() });
                        if self.big.len() > 200 {
                            self.big.sort_by_key(|f| std::cmp::Reverse(f.bytes));
                            self.big.truncate(30);
                        }
                    }
                }
            }
        }
        (bytes, files)
    }
}

pub fn analyze(path: &Path, limit: Duration) -> anyhow::Result<StorageScan> {
    if !path.is_absolute() || !path.is_dir() {
        anyhow::bail!("Percorso non valido o non è una cartella.");
    }
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        anyhow::bail!("Il percorso è un collegamento: non viene seguito.");
    }
    let mut w = Walker { started: Instant::now(), limit, files: 0, big: vec![], timed_out: false };
    let mut entries: Vec<Entry> = Vec::new();
    let mut loose_bytes = 0u64;
    let mut kids: Vec<(PathBuf, fs::Metadata)> = fs::read_dir(path)?.flatten().filter_map(|e| fs::symlink_metadata(e.path()).ok().map(|m| (e.path(), m))).collect();
    kids.sort_by(|a, b| a.0.cmp(&b.0));
    for (p, m) in kids {
        if m.file_type().is_symlink() || reparse(&m) {
            continue;
        }
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if m.is_file() {
            loose_bytes += m.len();
            w.files += 1;
            entries.push(Entry { name, path: p.to_string_lossy().to_string(), is_dir: false, bytes: Some(m.len()), files: 1 });
        } else if m.is_dir() {
            if w.timed_out {
                entries.push(Entry { name, path: p.to_string_lossy().to_string(), is_dir: true, bytes: None, files: 0 });
            } else {
                let (b, f) = w.size_of(&p);
                entries.push(Entry { name, path: p.to_string_lossy().to_string(), is_dir: true, bytes: if w.timed_out { None } else { Some(b) }, files: f });
            }
        }
    }
    let _ = loose_bytes;
    entries.sort_by_key(|e| std::cmp::Reverse(e.bytes.unwrap_or(0)));
    w.big.sort_by_key(|f| std::cmp::Reverse(f.bytes));
    w.big.truncate(15);
    Ok(StorageScan {
        path: path.to_string_lossy().to_string(),
        total_bytes: entries.iter().filter_map(|e| e.bytes).sum(),
        entries,
        big_files: w.big,
        partial: w.timed_out,
        scanned_files: w.files,
        elapsed_ms: w.started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_exact_sorted_and_partial_is_declared() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("grande").join("sub")).unwrap();
        fs::create_dir_all(d.path().join("piccola")).unwrap();
        fs::write(d.path().join("grande").join("a.bin"), vec![0u8; 5000]).unwrap();
        fs::write(d.path().join("grande").join("sub").join("b.bin"), vec![0u8; 3000]).unwrap();
        fs::write(d.path().join("piccola").join("c.bin"), vec![0u8; 10]).unwrap();
        fs::write(d.path().join("libero.txt"), vec![0u8; 100]).unwrap();
        let s = analyze(d.path(), Duration::from_secs(10)).unwrap();
        assert!(!s.partial);
        assert_eq!(s.entries[0].name, "grande");
        assert_eq!((s.entries[0].bytes, s.entries[0].files), (Some(8000), 2));
        assert_eq!(s.total_bytes, 8110);
        assert_eq!(s.scanned_files, 4);
        let t = analyze(d.path(), Duration::ZERO).unwrap();
        assert!(t.partial, "con tempo esaurito il risultato dichiara di essere parziale");
        assert!(t.entries.iter().any(|e| e.is_dir && e.bytes.is_none()));
    }

    #[test]
    fn invalid_paths_are_refused() {
        assert!(analyze(Path::new("relativo"), Duration::from_secs(1)).is_err());
        assert!(analyze(Path::new("/non/esiste/proprio"), Duration::from_secs(1)).is_err());
    }
}
