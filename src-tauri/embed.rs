//! Generatore (usato da build.rs) del codice che incorpora nell'eseguibile i componenti opzionali presenti in
//! `resources/` al momento della compilazione (PresentMon, sensori). Se la cartella è vuota, l'elenco è vuoto e
//! l'app funziona lo stesso dichiarando cosa manca. Solo libreria standard: si prova da solo con `rustc --test`.

use std::fs;
use std::path::{Path, PathBuf};

/// File da incorporare: (percorso relativo con `/`, percorso assoluto), in ordine stabile.
pub fn collect(base: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    walk(base, base, &mut out);
    out.sort();
    out
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        // Gli .xml sono documentazione dei componenti, tranne quelli di NVIDIA Profile Inspector (dati che può leggere accanto all'eseguibile).
        let npi = dir.starts_with(base.join("nvidiaprofileinspector"));
        if name.starts_with('.') || lower == "leggimi.txt" || lower.ends_with(".pdb") || (lower.ends_with(".xml") && !npi) {
            continue;
        }
        if p.is_dir() {
            walk(base, &p, out);
        } else if p.is_file() {
            let rel = p.strip_prefix(base).unwrap().components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/");
            out.push((rel, p));
        }
    }
}

/// Codice Rust da includere con `include!`.
pub fn generate(items: &[(String, PathBuf)]) -> String {
    let mut s = String::from("// Generato da build.rs: non modificare.\npub static EMBEDDED: &[cobalto_core::components::Embedded] = &[\n");
    for (rel, abs) in items {
        s.push_str(&format!("    cobalto_core::components::Embedded {{ path: {:?}, bytes: include_bytes!({:?}) }},\n", rel, abs.to_string_lossy()));
    }
    s.push_str("];\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_nested_files_skips_notes_symbols_and_hidden_and_is_sorted() {
        let base = std::env::temp_dir().join(format!("cobalto-embed-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("sensors")).unwrap();
        fs::write(base.join("PresentMon.exe"), b"pm").unwrap();
        fs::write(base.join("LEGGIMI.txt"), b"nota").unwrap();
        fs::write(base.join(".gitkeep"), b"").unwrap();
        fs::write(base.join("sensors").join("CobaltoSensori.pdb"), b"d").unwrap();
        fs::write(base.join("sensors").join("CobaltoSensori.exe"), b"s").unwrap();
        fs::write(base.join("sensors").join("Doc.xml"), b"d").unwrap();
        fs::create_dir_all(base.join("nvidiaprofileinspector")).unwrap();
        fs::write(base.join("nvidiaprofileinspector").join("nvidiaProfileInspector.exe"), b"n").unwrap();
        fs::write(base.join("nvidiaprofileinspector").join("Reference.xml"), b"r").unwrap();
        let items = collect(&base);
        let names: Vec<&str> = items.iter().map(|(r, _)| r.as_str()).collect();
        assert_eq!(names, vec!["PresentMon.exe", "nvidiaprofileinspector/Reference.xml", "nvidiaprofileinspector/nvidiaProfileInspector.exe", "sensors/CobaltoSensori.exe"]);
        let code = generate(&items);
        assert!(code.contains("path: \"sensors/CobaltoSensori.exe\""));
        assert!(code.contains("include_bytes!("));
        assert!(!code.contains("LEGGIMI"));
        assert_eq!(generate(&[]).matches("Embedded {").count(), 0);
        let _ = fs::remove_dir_all(&base);
    }
}
