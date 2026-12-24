//! Firma digitale dei programmi che partono con Windows (sola lettura, solo su richiesta).
//!
//! «Non firmato» non vuol dire «pericoloso»: molti programmi piccoli e legittimi non sono firmati.
//! «Firma non valida» vuol dire che Windows non si fida della firma (file modificato, certificato
//! scaduto o non riconosciuto): è un motivo per guardare meglio, non una condanna.

use crate::lists::StartupEntry;
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SigItemInfo"))]
pub struct SigItem {
    pub path: String,
    /// "valid" | "unsigned" | "invalid" | "unknown" | "missing"
    #[cfg_attr(test, ts(type = "\"valid\" | \"unsigned\" | \"invalid\" | \"unknown\" | \"missing\""))]
    pub status: String,
    pub signer: String,
    pub detail: String,
}

/// I file da controllare: solo gli eseguibili delle voci di avvio che esistono davvero, senza doppioni, al massimo 80.
pub fn candidate_paths(entries: &[StartupEntry]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for e in entries {
        let p = e.exe.trim();
        let l = p.to_lowercase();
        if e.exists != Some(true) || p.is_empty() || !(l.ends_with(".exe") || l.ends_with(".dll")) {
            continue;
        }
        if seen.insert(l) {
            out.push(p.to_string());
        }
        if out.len() >= 80 {
            break;
        }
    }
    out
}

fn norm_status(s: &str) -> &'static str {
    match s {
        "valid" => "valid",
        "unsigned" => "unsigned",
        "invalid" => "invalid",
        "missing" => "missing",
        _ => "unknown",
    }
}

fn cut(s: &str, n: usize) -> String {
    s.trim().chars().take(n).collect()
}

/// Accetta solo i percorsi che Cobalto ha chiesto di controllare: una risposta con altri percorsi viene ignorata.
pub fn parse(v: &Value, asked: &[String]) -> Vec<SigItem> {
    let asked: std::collections::HashSet<String> = asked.iter().map(|p| p.to_lowercase()).collect();
    let items: Vec<&Value> = match &v["items"] {
        Value::Array(a) => a.iter().collect(),
        o @ Value::Object(_) => vec![o],
        _ => vec![],
    };
    items
        .into_iter()
        .filter_map(|it| {
            let path = it["path"].as_str()?.to_string();
            asked.contains(&path.to_lowercase()).then(|| SigItem {
                status: norm_status(it["status"].as_str().unwrap_or("")).to_string(),
                signer: cut(it["signer"].as_str().unwrap_or(""), 80),
                detail: cut(it["detail"].as_str().unwrap_or(""), 120),
                path,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(exe: &str, exists: Option<bool>) -> StartupEntry {
        StartupEntry { exe: exe.into(), exists, ..Default::default() }
    }

    #[test]
    fn only_existing_executables_are_checked_once_each() {
        let es = vec![
            entry(r"C:\A\a.exe", Some(true)),
            entry(r"c:\a\A.EXE", Some(true)),
            entry(r"C:\B\b.bat", Some(true)),
            entry(r"C:\C\c.exe", Some(false)),
            entry("", Some(true)),
            entry(r"C:\D\d.dll", Some(true)),
        ];
        assert_eq!(candidate_paths(&es), vec![r"C:\A\a.exe".to_string(), r"C:\D\d.dll".to_string()]);
    }

    #[test]
    fn answers_for_files_nobody_asked_about_are_dropped() {
        let v = json!({"items": [
            {"path": r"C:\A\a.exe", "status": "valid", "signer": "Microsoft Corporation"},
            {"path": r"C:\Altro\x.exe", "status": "valid", "signer": "Chiunque"},
            {"path": r"c:\a\a.exe", "status": "banana", "signer": ""}
        ]});
        let r = parse(&v, &[r"C:\A\a.exe".to_string()]);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].status, "valid");
        assert_eq!(r[1].status, "unknown", "uno stato non riconosciuto non diventa mai «valida»");
    }
}
