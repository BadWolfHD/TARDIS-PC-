//! Componenti opzionali incorporati nell'eseguibile (PresentMon, sensori avanzati) ed estratti al primo avvio
//! nella cartella `tools`, accanto ai dati. Nessuna rete: i byte sono quelli compilati nell'eseguibile.
//!
//! L'estrazione è prudente: percorsi solo relativi e senza `..`, scrittura su file temporaneo e poi rinomina
//! (un'interruzione non lascia file a metà), nessun file toccato se il contenuto è già identico.

use std::path::{Component, Path};

/// Un file incorporato. `path` è relativo alla cartella `tools` e usa `/` come separatore.
pub struct Embedded {
    pub path: &'static str,
    pub bytes: &'static [u8],
}

#[derive(Debug, Default)]
pub struct ExtractReport {
    pub written: Vec<String>,
    pub unchanged: usize,
    pub failed: Vec<String>,
}

pub fn extract(dir: &Path, items: &[Embedded]) -> ExtractReport {
    let mut r = ExtractReport::default();
    for it in items {
        let rel = Path::new(it.path);
        if it.path.is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
            r.failed.push(format!("{}: percorso non valido", it.path));
            continue;
        }
        let target = dir.join(rel);
        if let Ok(m) = std::fs::metadata(&target) {
            if m.len() == it.bytes.len() as u64 && std::fs::read(&target).map(|b| b == it.bytes).unwrap_or(false) {
                r.unchanged += 1;
                continue;
            }
        }
        match write_atomic(&target, it.bytes) {
            Ok(()) => r.written.push(it.path.to_string()),
            Err(e) => r.failed.push(format!("{}: {e}", it.path)),
        }
    }
    r
}

fn write_atomic(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".parte");
    let tmp = target.with_file_name(name);
    let res = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, target));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &'static str, bytes: &'static [u8]) -> Embedded {
        Embedded { path, bytes }
    }

    #[test]
    fn writes_new_files_including_nested_folders() {
        let d = tempfile::tempdir().unwrap();
        let r = extract(d.path(), &[item("PresentMon.exe", b"aaa"), item("sensors/CobaltoSensori.exe", b"bbb")]);
        assert_eq!(r.written.len(), 2);
        assert!(r.failed.is_empty());
        assert_eq!(std::fs::read(d.path().join("sensors").join("CobaltoSensori.exe")).unwrap(), b"bbb");
        assert!(!d.path().join("PresentMon.exe.parte").exists());
    }

    #[test]
    fn second_run_touches_nothing_and_changed_content_is_replaced() {
        let d = tempfile::tempdir().unwrap();
        extract(d.path(), &[item("a.bin", b"uno")]);
        let r = extract(d.path(), &[item("a.bin", b"uno")]);
        assert_eq!((r.written.len(), r.unchanged), (0, 1));
        let r = extract(d.path(), &[item("a.bin", b"due!")]);
        assert_eq!(r.written, vec!["a.bin".to_string()]);
        assert_eq!(std::fs::read(d.path().join("a.bin")).unwrap(), b"due!");
    }

    #[test]
    fn paths_that_could_escape_the_folder_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let inner = d.path().join("tools");
        std::fs::create_dir_all(&inner).unwrap();
        let r = extract(&inner, &[item("../fuori.exe", b"x"), item("/assoluto.exe", b"x"), item("a/../../b.exe", b"x"), item("", b"x")]);
        assert_eq!(r.failed.len(), 4);
        assert!(r.written.is_empty());
        assert!(!d.path().join("fuori.exe").exists());
    }
}
