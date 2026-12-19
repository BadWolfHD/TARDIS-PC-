//! Dettaglio degli arresti anomali: schermate blu (con codice e significato), riavvii senza spegnimento,
//! reset del driver video e file di dump presenti.
//!
//! Onestà: il codice di arresto indica la CATEGORIA del problema, non il componente colpevole. Per indicare un
//! driver preciso servirebbe analizzare il file di dump (es. con WinDbg), cosa che Cobalto non fa.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Bugcheck {
    pub ms: Option<i64>,
    /// Es. «0x00000133».
    pub code: String,
    pub params: Vec<String>,
    pub name: String,
    pub meaning: String,
    pub area: String,
    pub dump: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct DumpFile {
    pub name: String,
    pub size: u64,
    pub ms: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CrashReport {
    pub scanned_ms: i64,
    pub days: u64,
    pub bugchecks: Vec<Bugcheck>,
    /// Riavvii imprevisti senza schermata blu (alimentazione, blocco totale, reset forzato).
    pub power_losses: Vec<i64>,
    pub display_resets: Vec<i64>,
    pub minidumps: Vec<DumpFile>,
    pub summary: String,
    pub note: String,
    pub errors: Vec<(String, String)>,
}

/// (nome, significato, area probabile) dei codici più comuni.
pub fn explain(code: u32) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match code {
        0x0A => ("IRQL_NOT_LESS_OR_EQUAL", "Un driver o un componente ha usato la memoria in modo non consentito.", "driver o RAM"),
        0x19 => ("BAD_POOL_HEADER", "Dati di sistema in memoria danneggiati.", "driver o RAM"),
        0x1A => ("MEMORY_MANAGEMENT", "Problema nella gestione della memoria.", "RAM o driver"),
        0x1E => ("KMODE_EXCEPTION_NOT_HANDLED", "Un driver ha generato un errore che Windows non ha saputo gestire.", "driver"),
        0x24 => ("NTFS_FILE_SYSTEM", "Problema nel file system NTFS.", "disco o file system"),
        0x3B => ("SYSTEM_SERVICE_EXCEPTION", "Errore durante una chiamata di sistema, spesso causato da un driver (video, antivirus…).", "driver"),
        0x4E => ("PFN_LIST_CORRUPT", "Elenco delle pagine di memoria danneggiato.", "driver o RAM"),
        0x50 => ("PAGE_FAULT_IN_NONPAGED_AREA", "Accesso a memoria non valida: RAM difettosa o driver.", "RAM o driver"),
        0x77 => ("KERNEL_STACK_INPAGE_ERROR", "Windows non è riuscito a leggere dati dal disco.", "disco, cavo o controller"),
        0x7A => ("KERNEL_DATA_INPAGE_ERROR", "Windows non è riuscito a leggere dati dal disco o dal file di paging.", "disco, cavo o controller"),
        0x7B => ("INACCESSIBLE_BOOT_DEVICE", "Windows non ha trovato il disco di avvio.", "disco, controller o driver di archiviazione"),
        0x7E => ("SYSTEM_THREAD_EXCEPTION_NOT_HANDLED", "Un driver ha generato un errore non gestito.", "driver"),
        0x7F => ("UNEXPECTED_KERNEL_MODE_TRAP", "La CPU ha segnalato un errore che Windows non ha saputo gestire.", "hardware (CPU, RAM, overclock) o driver"),
        0x9F => ("DRIVER_POWER_STATE_FAILURE", "Un driver non ha gestito bene sospensione, ripresa o risparmio energetico.", "driver / gestione energetica"),
        0xA5 => ("ACPI_BIOS_ERROR", "Il BIOS/firmware ha un problema con la gestione energetica.", "BIOS"),
        0xBE => ("ATTEMPTED_WRITE_TO_READONLY_MEMORY", "Un driver ha tentato di scrivere in memoria protetta.", "driver"),
        0xC2 => ("BAD_POOL_CALLER", "Un driver ha usato male la memoria di sistema.", "driver"),
        0xC4 => ("DRIVER_VERIFIER_DETECTED_VIOLATION", "Il controllo driver ha trovato un'irregolarità.", "driver"),
        0xC5 => ("DRIVER_CORRUPTED_EXPOOL", "Un driver ha danneggiato la memoria di sistema.", "driver"),
        0xD1 => ("DRIVER_IRQL_NOT_LESS_OR_EQUAL", "Un driver ha usato memoria in modo non consentito (spesso rete o video).", "driver"),
        0xE2 => ("MANUALLY_INITIATED_CRASH", "Schermata blu avviata volontariamente (da tastiera o da un programma di debug).", "voluta"),
        0xEA => ("THREAD_STUCK_IN_DEVICE_DRIVER", "Il driver della scheda video si è bloccato.", "scheda video o driver video"),
        0xEF => ("CRITICAL_PROCESS_DIED", "Un processo essenziale di Windows è terminato.", "disco, file di sistema o driver"),
        0xF4 => ("CRITICAL_OBJECT_TERMINATION", "Un componente essenziale è terminato (spesso un disco che non risponde).", "disco o controller"),
        0x101 => ("CLOCK_WATCHDOG_TIMEOUT", "Un core della CPU non ha risposto in tempo.", "CPU, overclock o BIOS"),
        0x109 => ("CRITICAL_STRUCTURE_CORRUPTION", "Strutture critiche del sistema alterate.", "driver o hardware (RAM)"),
        0x116 => ("VIDEO_TDR_FAILURE", "La scheda video non ha risposto in tempo e non si è ripresa.", "scheda video, driver video, temperature o alimentazione"),
        0x117 => ("VIDEO_TDR_TIMEOUT_DETECTED", "La scheda video non ha risposto in tempo.", "scheda video, driver video, temperature o alimentazione"),
        0x119 => ("VIDEO_SCHEDULER_INTERNAL_ERROR", "Errore interno del gestore video.", "scheda video o driver video"),
        0x124 => ("WHEA_UNCORRECTABLE_ERROR", "La piattaforma ha segnalato un errore hardware non correggibile.", "hardware: CPU, RAM, scheda madre, alimentazione, overclock o undervolt"),
        0x133 => ("DPC_WATCHDOG_VIOLATION", "Un driver ha impiegato troppo tempo per rispondere.", "driver o firmware di archiviazione (SSD/NVMe)"),
        0x139 => ("KERNEL_SECURITY_CHECK_FAILURE", "Windows ha rilevato dati di sistema alterati.", "driver o RAM"),
        0x13A => ("KERNEL_MODE_HEAP_CORRUPTION", "Un driver ha danneggiato la memoria dinamica del sistema.", "driver"),
        0x141 => ("VIDEO_ENGINE_TIMEOUT_DETECTED", "Il motore video non ha risposto in tempo.", "scheda video o driver video"),
        0x154 => ("UNEXPECTED_STORE_EXCEPTION", "Problema nel componente di archiviazione di Windows.", "SSD/disco o antivirus"),
        _ => return None,
    })
}

/// Estrae codice e parametri da testi come «0x00000133 (0x1, 0x500, 0x0, 0x0)» o da un messaggio che contiene «0x…».
pub fn parse_code(text: &str) -> (Option<u32>, Vec<String>) {
    let t = text.trim();
    let start = match t.find("0x").or_else(|| t.find("0X")) {
        Some(s) => s,
        None => return (None, vec![]),
    };
    let rest = &t[start + 2..];
    let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    let code = u32::from_str_radix(&hex, 16).ok();
    let params = match (rest.find('('), rest.find(')')) {
        (Some(a), Some(b)) if b > a => rest[a + 1..b].split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).take(4).collect(),
        _ => vec![],
    };
    (code, params)
}

fn make_bugcheck(v: &Value) -> Bugcheck {
    let raw = v["code"].as_str().unwrap_or("");
    let (num, params) = parse_code(raw);
    let (name, meaning, area) = num.and_then(explain).map(|(n, m, a)| (n.to_string(), m.to_string(), a.to_string())).unwrap_or_else(|| (String::new(), "Codice non presente nella tabella interna di Cobalto: cerca «codice di arresto» sul sito di supporto Microsoft.".into(), String::new()));
    Bugcheck { ms: v["ms"].as_i64(), code: num.map(|n| format!("0x{n:08X}")).unwrap_or_else(|| raw.to_string()), params, name, meaning, area, dump: v["dump"].as_str().unwrap_or("").to_string() }
}

impl CrashReport {
    pub fn from_json(v: &Value, now_ms: i64) -> CrashReport {
        let arr = |k: &str| v.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let mut bugchecks: Vec<Bugcheck> = arr("bugchecks").iter().map(make_bugcheck).collect();
        bugchecks.sort_by_key(|b| std::cmp::Reverse(b.ms.unwrap_or(0)));
        // Kernel-Power 41 con codice 0 = riavvio senza schermata blu; con codice ≠ 0 è lo stesso evento di una schermata blu.
        let power_losses: Vec<i64> = arr("kernel_power").iter().filter(|e| e["bugcheck"].as_i64().unwrap_or(0) == 0).filter_map(|e| e["ms"].as_i64()).collect();
        let display_resets: Vec<i64> = arr("display_resets").iter().filter_map(|e| e["ms"].as_i64()).collect();
        let minidumps: Vec<DumpFile> = arr("minidumps").iter().map(|d| DumpFile { name: d["name"].as_str().unwrap_or("").into(), size: d["size"].as_u64().unwrap_or(0), ms: d["ms"].as_i64() }).collect();
        let mut errors = Vec::new();
        if let Some(Value::Object(m)) = v.get("errors") {
            for (k, e) in m {
                errors.push((k.clone(), e.as_str().unwrap_or("errore").to_string()));
            }
        }
        let days = v.get("days").and_then(|d| d.as_u64()).unwrap_or(90);
        let mut r = CrashReport { scanned_ms: now_ms, days, bugchecks, power_losses, display_resets, minidumps, summary: String::new(), note: "Il codice indica la categoria del problema, non il componente colpevole: per il driver preciso serve analizzare il file di dump (per esempio con WinDbg). Cobalto non lo fa.".into(), errors };
        r.summary = r.make_summary();
        r
    }

    fn make_summary(&self) -> String {
        if self.bugchecks.is_empty() && self.power_losses.is_empty() && self.display_resets.is_empty() {
            return if self.errors.is_empty() { format!("Nessun arresto anomalo registrato negli ultimi {} giorni.", self.days) } else { "Il registro eventi non è stato letto del tutto: vedi gli errori sotto.".into() };
        }
        let mut parts = Vec::new();
        if !self.bugchecks.is_empty() {
            parts.push(format!("{} {}", self.bugchecks.len(), if self.bugchecks.len() == 1 { "schermata blu" } else { "schermate blu" }));
        }
        if !self.power_losses.is_empty() {
            parts.push(format!("{} {} senza schermata blu", self.power_losses.len(), if self.power_losses.len() == 1 { "riavvio improvviso" } else { "riavvii improvvisi" }));
        }
        if !self.display_resets.is_empty() {
            parts.push(format!("{} {} del driver video", self.display_resets.len(), if self.display_resets.len() == 1 { "ripristino" } else { "ripristini" }));
        }
        let mut s = format!("Negli ultimi {} giorni: {}.", self.days, parts.join(", "));
        if let Some((code, n)) = self.top_code() {
            let name = explain(u32::from_str_radix(code.trim_start_matches("0x"), 16).unwrap_or(0)).map(|e| e.0).unwrap_or("");
            s.push_str(&format!(" Codice più frequente: {code}{} ({n} volte).", if name.is_empty() { String::new() } else { format!(" {name}") }));
        }
        s
    }

    fn top_code(&self) -> Option<(String, usize)> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for b in &self.bugchecks {
            match counts.iter_mut().find(|(c, _)| *c == b.code) {
                Some(x) => x.1 += 1,
                None => counts.push((b.code.clone(), 1)),
            }
        }
        counts.into_iter().max_by_key(|(_, n)| *n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_codes_from_event_text() {
        let (c, p) = parse_code("0x00000133 (0x0000000000000001, 0x0000000000001e00, 0x0000000000000000, 0x0000000000000000)");
        assert_eq!(c, Some(0x133));
        assert_eq!(p.len(), 4);
        assert_eq!(parse_code("Il controllo dei bug era: 0x0000000a.").0, Some(0x0A));
        assert_eq!(parse_code("nessun codice").0, None);
    }

    #[test]
    fn builds_report_with_meaning_counts_and_honest_note() {
        let v = json!({
            "days": 90,
            "bugchecks": [
                {"ms": 1000, "code": "0x00000116 (0x1, 0x2, 0x3, 0x4)", "dump": "C:\\Windows\\MEMORY.DMP"},
                {"ms": 3000, "code": "0x00000116 (0x1, 0x2, 0x3, 0x4)"},
                {"ms": 2000, "code": "0x00000999 (0x0)"}
            ],
            "kernel_power": [{"ms": 10, "bugcheck": 0}, {"ms": 20, "bugcheck": 278}],
            "display_resets": [{"ms": 5}],
            "minidumps": [{"name": "122026-1.dmp", "size": 123456, "ms": 77}],
            "errors": {"minidump": "Accesso negato"}
        });
        let r = CrashReport::from_json(&v, 1);
        assert_eq!(r.bugchecks.len(), 3);
        assert_eq!(r.bugchecks[0].ms, Some(3000), "dal più recente");
        assert_eq!(r.bugchecks[0].name, "VIDEO_TDR_FAILURE");
        assert!(r.bugchecks[0].area.contains("scheda video"));
        assert_eq!(r.bugchecks[1].name, "", "codice sconosciuto: nessun nome inventato");
        assert!(r.bugchecks[1].meaning.contains("non presente"));
        assert_eq!(r.power_losses, vec![10], "con codice ≠ 0 è già una schermata blu");
        assert!(r.summary.contains("3 schermate blu") && r.summary.contains("VIDEO_TDR_FAILURE") && r.summary.contains("2 volte"));
        assert!(r.note.contains("non il componente colpevole"));
        assert_eq!(r.errors.len(), 1);
        let empty = CrashReport::from_json(&json!({"days": 30}), 1);
        assert!(empty.summary.contains("Nessun arresto anomalo"));
    }
}
