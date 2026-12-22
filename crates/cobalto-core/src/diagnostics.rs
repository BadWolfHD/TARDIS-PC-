//! Rapporto di diagnostica di Cobalto, da copiare e incollare quando qualcosa non funziona.
//! Contiene versione, sistema, stato delle scansioni e errori recenti: NIENTE nome utente, nome del PC o file personali
//! (vengono oscurati anche dentro i percorsi e i messaggi di errore).

use crate::oplog::LogEntry;
use std::collections::BTreeMap;

pub struct ReportInput<'a> {
    pub version: &'a str,
    pub is_windows: bool,
    pub is_admin: bool,
    pub powershell: bool,
    pub portable: bool,
    pub os: String,
    pub cpu: String,
    pub gpus: Vec<String>,
    pub ram_gb: Option<u64>,
    pub scan_state: &'a BTreeMap<String, String>,
    pub presentmon: String,
    pub sensors: String,
    pub log: &'a [LogEntry],
    pub hide: Vec<String>,
    pub now_ms: i64,
}

/// Sostituisce, senza distinguere maiuscole e minuscole, ogni occorrenza delle parole da nascondere.
pub fn redact(text: &str, hide: &[String]) -> String {
    let mut out = text.to_string();
    for h in hide.iter().filter(|h| h.chars().count() >= 3) {
        let lower_h = h.to_lowercase();
        let mut res = String::with_capacity(out.len());
        let mut rest = out.as_str();
        loop {
            let lower_rest = rest.to_lowercase();
            // le posizioni in `lower_rest` coincidono con quelle in `rest` solo se la lunghezza in byte non cambia
            match (lower_rest.len() == rest.len()).then(|| lower_rest.find(&lower_h)).flatten() {
                Some(i) => {
                    res.push_str(&rest[..i]);
                    res.push_str("<nascosto>");
                    rest = &rest[i + lower_h.len()..];
                }
                None => {
                    res.push_str(rest);
                    break;
                }
            }
        }
        out = res;
    }
    out
}

pub fn build(i: &ReportInput) -> String {
    let mut s = String::new();
    let line = |s: &mut String, t: String| {
        s.push_str(&redact(&t, &i.hide));
        s.push('\n');
    };
    line(&mut s, format!("Cobalto {} — rapporto di diagnostica", i.version));
    line(&mut s, "Non contiene nome utente, nome del PC né file personali (oscurati).".into());
    line(&mut s, String::new());
    line(&mut s, format!("Sistema: {}", if i.os.is_empty() { "n.d.".to_string() } else { i.os.clone() }));
    line(
        &mut s,
        format!(
            "Windows: {} · PowerShell: {} · amministratore: {} · modalità: {}",
            yn(i.is_windows),
            yn(i.powershell),
            yn(i.is_admin),
            if i.portable { "eseguibile unico (cartella dati accanto)" } else { "installata" }
        ),
    );
    line(&mut s, format!("CPU: {}", if i.cpu.is_empty() { "n.d." } else { &i.cpu }));
    line(&mut s, format!("GPU: {}", if i.gpus.is_empty() { "n.d.".to_string() } else { i.gpus.join(" / ") }));
    line(&mut s, format!("RAM: {}", i.ram_gb.map(|g| format!("{g} GB")).unwrap_or_else(|| "n.d.".into())));
    line(&mut s, format!("PresentMon: {}", i.presentmon));
    line(&mut s, format!("Sensori: {}", i.sensors));
    line(&mut s, String::new());
    line(&mut s, "Scansioni:".into());
    if i.scan_state.is_empty() {
        line(&mut s, "  (nessuna ancora)".into());
    }
    for (k, v) in i.scan_state {
        line(&mut s, format!("  {k}: {v}"));
    }
    line(&mut s, String::new());
    let problems: Vec<&LogEntry> = i.log.iter().filter(|e| e.level == "error" || e.level == "warn").take(25).collect();
    line(&mut s, format!("Errori e avvisi recenti ({}):", problems.len()));
    if problems.is_empty() {
        line(&mut s, "  nessuno".into());
    }
    for e in problems {
        let ago = (i.now_ms - e.ts).max(0) / 60_000;
        let det = if e.details.is_empty() { String::new() } else { format!(" — {}", e.details.chars().take(300).collect::<String>()) };
        line(&mut s, format!("  [{}] {} min fa · {} · {}{}", e.level, ago, e.kind, e.message.chars().take(200).collect::<String>(), det));
    }
    line(&mut s, String::new());
    let ok_cmds = i.log.iter().filter(|e| e.kind == "comando" && e.level == "info").count();
    line(&mut s, format!("Comandi di sistema riusciti negli ultimi registri: {ok_cmds}"));
    s
}

fn yn(b: bool) -> &'static str {
    if b {
        "sì"
    } else {
        "no"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_names_case_insensitively_inside_paths() {
        let hide = vec!["mario".to_string(), "PC-PROVA".to_string()];
        let t = redact(r"C:\Users\Mario\AppData\Local\x e PC-prova e MARIO", &hide);
        assert!(!t.to_lowercase().contains("mario") && !t.to_lowercase().contains("pc-prova"), "{t}");
        assert_eq!(redact("niente da nascondere", &hide), "niente da nascondere");
        assert_eq!(redact("ab", &["ab".to_string()]), "ab", "parole troppo corte non si oscurano");
    }

    #[test]
    fn report_lists_problems_without_personal_names() {
        let mut st = BTreeMap::new();
        st.insert("stability".to_string(), "errore: tempo scaduto".to_string());
        let log = vec![
            LogEntry { id: 1, ts: 1_000_000, level: "warn".into(), kind: "comando".into(), message: "powershell:drivers".into(), details: r"uscita Some(1): C:\Users\mario\x non trovato".into() },
            LogEntry { id: 2, ts: 1_100_000, level: "info".into(), kind: "comando".into(), message: "powershell:inventory".into(), details: "ok".into() },
        ];
        let r = build(&ReportInput {
            version: "0.1.0",
            is_windows: true,
            is_admin: false,
            powershell: true,
            portable: true,
            os: "Windows 11 Pro 26100".into(),
            cpu: "i5".into(),
            gpus: vec!["RTX".into()],
            ram_gb: Some(32),
            scan_state: &st,
            presentmon: "pronto".into(),
            sensors: "non disponibili".into(),
            log: &log,
            hide: vec!["mario".into()],
            now_ms: 1_600_000,
        });
        assert!(r.contains("Cobalto 0.1.0") && r.contains("stability: errore: tempo scaduto") && r.contains("powershell:drivers"));
        assert!(!r.to_lowercase().contains("mario"));
        assert!(r.contains("Errori e avvisi recenti (1)") && r.contains("10 min fa"));
    }
}
