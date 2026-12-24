//! Dettaglio degli arresti anomali: schermate blu (con codice e significato), riavvii senza spegnimento,
//! reset del driver video e file di dump presenti.
//!
//! Onestà: il codice di arresto indica la CATEGORIA del problema, non il componente colpevole. Per indicare un
//! driver preciso servirebbe analizzare il file di dump (es. con WinDbg), cosa che Cobalto non fa.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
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
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DumpFile {
    pub name: String,
    pub size: u64,
    pub ms: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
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
    /// Passi per risolvere, nell'ordine in cui conviene farli (calcolati dai dati sopra).
    #[serde(default)]
    pub plan: Option<FixPlan>,
}

/// Cosa il pulsante di un passo fa davvero: apre una pagina di Cobalto, una finestra di Windows o riavvia Cobalto da amministratore.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FixAction {
    /// "route" (pagina di Cobalto, `#/…`) | "setting" (strumento di Windows, id di `open_windows_setting`) | "elevate" (riavvio come amministratore)
    /// | "winupdate" · "sfc" · "power_plan" (interventi che Cobalto esegue da sé dalla guida, ognuno con conferma)
    #[cfg_attr(test, ts(type = "\"route\" | \"setting\" | \"elevate\" | \"winupdate\" | \"sfc\" | \"power_plan\""))]
    pub kind: String,
    pub target: String,
    pub label: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FixStep {
    pub id: String,
    /// "subito" | "manutenzione" | "hardware"
    #[cfg_attr(test, ts(type = "\"subito\" | \"manutenzione\" | \"hardware\""))]
    pub kind: String,
    pub title: String,
    /// Perché è nell'elenco, con i numeri dei tuoi dati.
    pub why: String,
    pub how: Vec<String>,
    pub caution: Option<String>,
    pub action: Option<FixAction>,
}

/// Quante segnalazioni puntano a un'area. Un codice può indicare più aree: sono indizi, non una diagnosi.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Suspect {
    pub area: String,
    pub count: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FixPlan {
    pub steps: Vec<FixStep>,
    pub suspects: Vec<Suspect>,
    pub caveat: String,
}

/// Gli id dei passi che l'utente può segnare come «fatti» (servono a validare l'impostazione salvata).
pub const STEP_IDS: &[&str] = &["admin", "updates", "gpu_clean", "memory", "files", "disk", "heat", "power", "plan", "oc", "dump", "last"];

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
    let (name, meaning, area) = num
        .and_then(explain)
        .map(|(n, m, a)| (n.to_string(), m.to_string(), a.to_string()))
        .unwrap_or_else(|| (String::new(), "Codice non presente nella tabella interna di Cobalto: cerca «codice di arresto» sul sito di supporto Microsoft.".into(), String::new()));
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
        let minidumps: Vec<DumpFile> =
            arr("minidumps").iter().map(|d| DumpFile { name: d["name"].as_str().unwrap_or("").into(), size: d["size"].as_u64().unwrap_or(0), ms: d["ms"].as_i64() }).collect();
        let mut errors = Vec::new();
        if let Some(Value::Object(m)) = v.get("errors") {
            for (k, e) in m {
                errors.push((k.clone(), e.as_str().unwrap_or("errore").to_string()));
            }
        }
        let days = v.get("days").and_then(|d| d.as_u64()).unwrap_or(90);
        let mut r = CrashReport {
            scanned_ms: now_ms,
            days,
            bugchecks,
            power_losses,
            display_resets,
            minidumps,
            summary: String::new(),
            note: "Il codice indica la categoria del problema, non il componente colpevole: per il driver preciso serve analizzare il file di dump (per esempio con WinDbg). Cobalto non lo fa.".into(),
            errors,
            plan: None,
        };
        r.summary = r.make_summary();
        r
    }

    fn make_summary(&self) -> String {
        if self.bugchecks.is_empty() && self.power_losses.is_empty() && self.display_resets.is_empty() {
            return if self.errors.is_empty() {
                format!("Nessun arresto anomalo registrato negli ultimi {} giorni.", self.days)
            } else {
                "Il registro eventi non è stato letto del tutto: vedi gli errori sotto.".into()
            };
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

const A_VIDEO: &str = "Scheda video";
const A_DRIVER: &str = "Driver";
const A_RAM: &str = "Memoria (RAM)";
const A_DISK: &str = "Disco";
const A_HW: &str = "Alimentazione e hardware";
const A_BIOS: &str = "BIOS";

/// Le aree a cui punta il testo «area probabile» di un codice (può essere più d'una).
fn areas_of(area: &str) -> Vec<&'static str> {
    let mut v = Vec::new();
    if area.contains("scheda video") || area.contains("driver video") {
        v.push(A_VIDEO);
    }
    if area.replace("driver video", "").contains("driver") {
        v.push(A_DRIVER);
    }
    if area.contains("RAM") {
        v.push(A_RAM);
    }
    if area.contains("disco") || area.contains("SSD") || area.contains("archiviazione") {
        v.push(A_DISK);
    }
    if area.contains("alimentazione") || area.contains("overclock") || area.contains("hardware") || area.contains("CPU") || area.contains("scheda madre") {
        v.push(A_HW);
    }
    if area.contains("BIOS") {
        v.push(A_BIOS);
    }
    v
}

/// Cosa sa Cobalto del PC al momento di costruire il piano.
#[derive(Clone, Copy, Debug, Default)]
pub struct FixContext {
    pub is_admin: bool,
    /// Il piano «Prestazioni elevate» esiste, non è già attivo e l'Ottimizzazione lo proporrebbe (PC fisso).
    pub high_perf_offered: bool,
}

/// Il piano per risolvere: passi dal più semplice e sicuro al più impegnativo. Cobalto non sa QUALE componente è colpevole:
/// i passi sono scelti e ordinati dagli indizi dei dati (codici, riavvii improvvisi, reset del driver video), non da una diagnosi.
pub fn fix_plan(r: &CrashReport, ctx: &FixContext) -> FixPlan {
    let is_admin = ctx.is_admin;
    let mut counts: Vec<(&'static str, usize)> = Vec::new();
    let mut bump = |a: &'static str, n: usize| match counts.iter_mut().find(|(x, _)| *x == a) {
        Some(c) => c.1 += n,
        None => counts.push((a, n)),
    };
    for b in &r.bugchecks {
        for a in areas_of(&b.area) {
            bump(a, 1);
        }
    }
    bump(A_VIDEO, r.display_resets.len());
    bump(A_HW, r.power_losses.len());
    let n = |a: &str| counts.iter().find(|(x, _)| *x == a).map(|c| c.1).unwrap_or(0);
    let (video, driver, ram, disk, hw, bios) = (n(A_VIDEO), n(A_DRIVER), n(A_RAM), n(A_DISK), n(A_HW), n(A_BIOS));
    let (bsod, power, tdr) = (r.bugchecks.len(), r.power_losses.len(), r.display_resets.len());
    let mut suspects: Vec<Suspect> = counts.iter().filter(|(_, c)| *c > 0).map(|(a, c)| Suspect { area: (*a).to_string(), count: *c }).collect();
    suspects.sort_by(|a, b| b.count.cmp(&a.count).then(a.area.cmp(&b.area)));
    suspects.truncate(5);

    let caveat = "Cobalto non può dire quale componente è il colpevole: i passi vanno dal più semplice e sicuro al più impegnativo, ordinati dagli indizi dei tuoi dati. Cambia una cosa alla volta e usa il PC qualche giorno tra un passo e l'altro: se ne cambi molte insieme, non saprai cosa ha funzionato.".to_string();
    if bsod + power + tdr == 0 {
        return FixPlan { steps: vec![], suspects, caveat: "Non ci sono arresti anomali da risolvere negli ultimi giorni letti.".into() };
    }
    let step = |id: &str, kind: &str, title: &str, why: String, how: &[&str], caution: Option<&str>, action: Option<FixAction>| FixStep {
        id: id.into(),
        kind: kind.into(),
        title: title.into(),
        why,
        how: how.iter().map(|x| x.to_string()).collect(),
        caution: caution.map(String::from),
        action,
    };
    let route = |t: &str, l: &str| Some(FixAction { kind: "route".into(), target: t.into(), label: l.into() });
    let plural = |n: usize, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };

    // Prima i passi che valgono sempre (e costano poco); poi quelli specifici, ordinati dagli indizi; in fondo quelli per chi vuole andare a fondo.
    let mut first: Vec<FixStep> = Vec::new();
    if !is_admin {
        first.push(step(
            "admin",
            "subito",
            "Riavvia Cobalto come amministratore",
            "Senza i permessi di amministratore Windows non lascia leggere i contatori dei dischi e alcuni errori hardware: il quadro resta incompleto.".into(),
            &["Premi il pulsante: Windows chiede conferma.", "Poi riapri questa guida: le letture mancanti compaiono da sole."],
            None,
            Some(FixAction { kind: "elevate".into(), target: String::new(), label: "Riavvia come amministratore".into() }),
        ));
    }
    first.push(step(
        "updates",
        "subito",
        "Aggiorna Windows e i driver",
        format!(
            "Tra gli arresti letti ci sono {}: un aggiornamento è il primo tentativo, gratuito e di solito sicuro.",
            [
                (bsod > 0).then(|| plural(bsod, "schermata blu", "schermate blu")),
                (power > 0).then(|| plural(power, "riavvio improvviso", "riavvii improvvisi")),
                (tdr > 0).then(|| plural(tdr, "ripristino del driver video", "ripristini del driver video"))
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ")
        ),
        &[
            "Cobalto cerca su Windows Update (Microsoft), ti mostra l'elenco e installa solo quelli che scegli tu. Non riavvia il PC.",
            "Gli aggiornamenti dei driver sono facoltativi: spuntali tu se vuoi provarli.",
            "Scheda video, chipset e rete: se Windows Update non ha l'ultima versione, scaricala solo dal sito ufficiale del produttore (Cobalto non scarica driver da altri siti).",
            "BIOS e firmware: Cobalto non li installa mai; solo se il produttore indica una correzione per il tuo problema, a mano e con le precauzioni della pagina Aggiornamenti.",
        ],
        None,
        Some(FixAction { kind: "winupdate".into(), target: String::new(), label: "Cerca e installa gli aggiornamenti".into() }),
    ));

    // (fit, ordine di base, passo): più indizi = prima; a parità, il più semplice prima.
    let mut mid: Vec<(usize, usize, FixStep)> = Vec::new();
    if video > 0 {
        mid.push((
            video,
            0,
            step(
                "gpu_clean",
                "subito",
                "Reinstalla il driver video da zero",
                format!("{} puntano alla scheda video o al suo driver.", plural(video, "segnalazione", "segnalazioni")),
                &[
                    "Scarica l'ultima versione dal sito del produttore (NVIDIA, AMD o Intel).",
                    "Durante l'installazione scegli quella «pulita» (NVIDIA: «Esegui un'installazione pulita»; AMD: «Ripristino impostazioni di fabbrica»).",
                    "Riavvia e usa il PC come al solito per qualche giorno.",
                    "Se i problemi sono cominciati dopo un aggiornamento del driver, prova la versione precedente.",
                ],
                None,
                route("#/updates", "Apri Aggiornamenti"),
            ),
        ));
    }
    if ram > 0 || bsod >= 2 {
        mid.push((
            ram,
            1,
            step(
                "memory",
                "subito",
                "Prova la memoria con lo strumento di Windows",
                if ram > 0 {
                    format!("{} indicano la memoria (RAM) tra le cause possibili.", plural(ram, "schermata blu", "schermate blu"))
                } else {
                    format!("Con {bsod} schermate blu e cause non chiare, una RAM difettosa è possibile e la prova è gratuita.")
                },
                &[
                    "Salva il lavoro: il PC si riavvia per fare la prova.",
                    "Nella finestra scegli «Riavvia ora e verifica la presenza di problemi».",
                    "Dura circa 10-20 minuti; l'esito compare dopo l'accesso a Windows, in una notifica.",
                    "Se nel BIOS hai attivato XMP o EXPO, prova anche a disattivarlo per qualche giorno: è una causa frequente di instabilità.",
                ],
                Some("Un esito «nessun problema» non esclude del tutto la RAM: la prova rapida di Windows non trova tutto."),
                Some(FixAction { kind: "setting".into(), target: "memory_diagnostic".into(), label: "Avvia la prova della memoria".into() }),
            ),
        ));
    }
    if bsod >= 1 {
        mid.push((
            bsod.min(driver + disk),
            2,
            step(
                "files",
                "subito",
                "Controlla i file di sistema",
                format!("Con {} i file di Windows danneggiati sono una causa possibile; il controllo è in sola lettura.", plural(bsod, "schermata blu", "schermate blu")),
                &[
                    "Cobalto fa controllare i file di sistema a Windows (SFC): dura da 5 a 20 minuti e non cambia nulla.",
                    "Se Windows trova qualcosa da riparare, puoi chiedergli di ripararlo, con conferma e, se vuoi, un punto di ripristino.",
                ],
                None,
                Some(FixAction { kind: "sfc".into(), target: String::new(), label: "Controlla i file di sistema".into() }),
            ),
        ));
    }
    if disk > 0 {
        mid.push((
            disk,
            3,
            step(
                "disk",
                "subito",
                "Controlla il disco e fai una copia dei dati",
                format!("{} puntano al disco o al suo controller.", plural(disk, "segnalazione", "segnalazioni")),
                &[
                    "Fai prima una copia dei file importanti.",
                    "Guarda lo stato dei dischi in Archiviazione: con Cobalto come amministratore compaiono usura ed errori.",
                    "Se è un PC fisso, a PC spento e scollegato controlla che cavi e connettori del disco siano ben inseriti.",
                ],
                None,
                route("#/storage", "Apri Archiviazione"),
            ),
        ));
    }
    if power + tdr + hw > 0 {
        mid.push((
            power + tdr + hw,
            4,
            step(
                "heat",
                "manutenzione",
                "Controlla le temperature sotto sforzo",
                "Un PC che si surriscalda si spegne o si blocca di colpo per proteggersi.".to_string(),
                &[
                    "Apri il Monitor e fai partire un gioco o un lavoro pesante: guarda la temperatura di processore e scheda video.",
                    "Se sono alte, pulisci dalla polvere ventole e filtri e controlla che le ventole girino.",
                ],
                None,
                route("#/monitor", "Apri Monitor"),
            ),
        ));
    }
    if power > 0 {
        mid.push((power, 5, step("power", "hardware", "Controlla alimentazione e cavi", format!("{} senza schermata blu: il PC si è spento di colpo, e spesso dipende da alimentazione, calore o un blocco totale più che da un driver.", plural(power, "riavvio improvviso", "riavvii improvvisi")),
            &["Per qualche giorno collega il PC direttamente alla presa a muro, senza ciabatta o prolunga di dubbia qualità.", "A PC spento e scollegato, controlla che i cavi di alimentazione della scheda madre e della scheda video siano ben inseriti.", "Prova a disattivare l'avvio rapido: Pannello di controllo → Opzioni risparmio energia → «Specifica cosa fare quando si preme il pulsante di alimentazione» → togli la spunta a «Attiva avvio rapido».", "Se hai un altro alimentatore di potenza adeguata, provarlo è la prova più chiara: se gli spegnimenti spariscono, l'alimentatore era con ogni probabilità la causa."],
            Some("Non aprire l'alimentatore: dentro ci sono tensioni pericolose anche a PC spento. Cobalto non può sapere se l'avvio rapido c'entri: è una prova."), None)));
    }
    if ctx.high_perf_offered && (power > 0 || hw > 0 || bsod > 0) {
        mid.push((
            power.max(1),
            5,
            step(
                "plan",
                "subito",
                "Prova il piano di alimentazione «Prestazioni elevate»",
                "I risparmi energetici di Windows (CPU che scende di frequenza, periferiche che si spengono) a volte causano instabilità: è una prova facile da fare e da disfare.".to_string(),
                &[
                    "Cobalto imposta il piano già presente in Windows e ricorda quello di prima: non crea né modifica piani.",
                    "Usa il PC qualche giorno: se gli arresti spariscono, il piano era una causa e puoi lasciarlo così.",
                    "Se non cambia nulla, torna al piano di prima con il pulsante qui sotto o da Ottimizzazione → Backup.",
                ],
                Some("Consumi e calore a riposo sono un po' più alti. È una prova, non una cura sicura."),
                Some(FixAction { kind: "power_plan".into(), target: crate::optimizer::HIGH_PERF.into(), label: "Usa «Prestazioni elevate»".into() }),
            ),
        ));
    }
    if hw > 0 || bios > 0 {
        mid.push((
            hw.saturating_sub(power) + bios + power / 2,
            6,
            step(
                "oc",
                "subito",
                "Togli overclock, undervolt e profili di memoria per una prova",
                format!("{} (arresti improvvisi e codici hardware) sono compatibili con hardware o impostazioni spinte oltre i valori standard.", plural(hw + bios, "segnalazione", "segnalazioni")),
                &[
                    "Entra nel BIOS (di solito Canc o F2 all'avvio).",
                    "Scegli «Load Optimized Defaults» (o simile) e salva.",
                    "Disattiva XMP/EXPO e ogni undervolt, anche quelli fatti con programmi in Windows.",
                    "Usa il PC qualche giorno: se gli arresti spariscono, riattiva una cosa alla volta.",
                ],
                Some("Il nome delle voci cambia da scheda madre a scheda madre: se non sei sicuro, cerca il modello sul sito del produttore."),
                None,
            ),
        ));
    }
    mid.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));

    let mut last: Vec<FixStep> = Vec::new();
    if !r.minidumps.is_empty() {
        last.push(step(
            "dump",
            "subito",
            "Fai leggere il file di dump (per chi se la sente)",
            format!("Windows ha salvato {} nel momento delle schermate blu: può indicare il driver colpevole, ma Cobalto non lo analizza.", plural(r.minidumps.len(), "file di dump", "file di dump")),
            &[
                "I file sono in C:\\Windows\\Minidump (servono i permessi di amministratore per aprirli).",
                "WinDbg, lo strumento gratuito di Microsoft (Microsoft Store), apre il file; il comando «!analyze -v» indica il modulo probabile.",
                "Oppure mandalo a un tecnico o a un forum di assistenza di cui ti fidi.",
            ],
            Some("Un dump è piccolo e contiene soprattutto dati tecnici, ma può includere frammenti della memoria: condividilo solo con persone di cui ti fidi."),
            None,
        ));
    }
    last.push(step(
        "last",
        "hardware",
        "Se dopo tutto continua",
        "Se gli arresti proseguono dopo i passi sopra, l'ipotesi hardware diventa più probabile.".to_string(),
        &[
            "Se hai più moduli di RAM, prova con uno alla volta.",
            "Prova un altro alimentatore o fai controllare il PC da un tecnico.",
            "Come ultima prova software, una reinstallazione pulita di Windows (dopo un backup) separa i problemi di software da quelli di hardware.",
        ],
        None,
        None,
    ));

    let steps: Vec<FixStep> = first.into_iter().chain(mid.into_iter().map(|m| m.2)).chain(last).collect();
    FixPlan { steps, suspects, caveat }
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

    fn report(codes: &[&str], power: usize, tdr: usize, dumps: usize) -> CrashReport {
        let v = json!({
            "days": 90,
            "bugchecks": codes.iter().enumerate().map(|(i, c)| json!({"ms": 1000 + i as i64, "code": c})).collect::<Vec<_>>(),
            "kernel_power": (0..power).map(|i| json!({"ms": 10 + i as i64, "bugcheck": 0})).collect::<Vec<_>>(),
            "display_resets": (0..tdr).map(|i| json!({"ms": 5 + i as i64})).collect::<Vec<_>>(),
            "minidumps": (0..dumps).map(|i| json!({"name": format!("d{i}.dmp"), "size": 1, "ms": 1})).collect::<Vec<_>>()
        });
        CrashReport::from_json(&v, 1)
    }

    fn ctx(is_admin: bool, high_perf_offered: bool) -> FixContext {
        FixContext { is_admin, high_perf_offered }
    }

    fn ids(p: &FixPlan) -> Vec<&str> {
        p.steps.iter().map(|s| s.id.as_str()).collect()
    }

    #[test]
    fn no_events_means_no_steps_and_no_invented_problem() {
        let p = fix_plan(&report(&[], 0, 0, 0), &ctx(true, true));
        assert!(p.steps.is_empty());
        assert!(p.caveat.contains("Non ci sono arresti"));
    }

    #[test]
    fn many_sudden_restarts_lead_with_power_heat_and_defaults_not_with_drivers() {
        // Il caso reale: 3 schermate blu e 20 riavvii improvvisi senza schermata blu.
        let p = fix_plan(&report(&["0x0000001A", "0x00000124", "0x0000003B"], 20, 0, 3), &ctx(false, true));
        let order = ids(&p);
        assert_eq!(&order[..2], &["admin", "updates"], "prima i passi che valgono sempre");
        let pos = |id: &str| order.iter().position(|x| *x == id).unwrap();
        assert!(pos("heat") < pos("memory") && pos("power") < pos("memory"), "con 20 riavvii improvvisi alimentazione e calore vengono prima della RAM: {order:?}");
        assert!(pos("power") < pos("oc"), "i controlli semplici (presa, cavi) prima di entrare nel BIOS: {order:?}");
        assert!(order.contains(&"oc") && order.contains(&"dump") && *order.last().unwrap() == "last");
        assert!(!order.contains(&"gpu_clean") && !order.contains(&"disk"), "nessun indizio sulla scheda video o sul disco: nessun passo inventato");
        assert!(p.steps.iter().all(|s| STEP_IDS.contains(&s.id.as_str())), "ogni id è tra quelli salvabili");
    }

    #[test]
    fn video_resets_put_the_clean_driver_install_first_among_the_specific_steps() {
        let p = fix_plan(&report(&["0x00000116"], 0, 4, 0), &ctx(true, true));
        let order = ids(&p);
        assert_eq!(order[0], "updates", "amministratore: nessun passo «admin»");
        assert_eq!(order[1], "gpu_clean");
        assert!(!order.contains(&"power"), "nessun riavvio improvviso: niente guida sull'alimentatore");
        assert!(!order.contains(&"dump"), "nessun dump trovato: niente passo sul dump");
    }

    #[test]
    fn disk_codes_add_the_backup_step() {
        let p = fix_plan(&report(&["0x0000007A", "0x0000007A"], 0, 0, 0), &ctx(true, true));
        let d = p.steps.iter().find(|s| s.id == "disk").expect("passo sul disco");
        assert!(d.how[0].contains("copia"), "prima di tutto la copia dei dati");
    }

    #[test]
    fn suspects_count_each_area_a_code_points_to_and_are_sorted() {
        let p = fix_plan(&report(&["0x00000116", "0x00000116", "0x0000001E"], 0, 1, 0), &ctx(true, true));
        let top = &p.suspects[0];
        assert_eq!(top.area, "Scheda video");
        assert_eq!(top.count, 3, "due codici video + un ripristino del driver");
        assert!(p.suspects.windows(2).all(|w| w[0].count >= w[1].count));
        assert!(p.caveat.contains("non può dire quale componente"));
    }

    #[test]
    fn actions_only_point_to_things_that_exist() {
        let p = fix_plan(&report(&["0x0000007A", "0x00000116", "0x0000001A"], 2, 2, 1), &ctx(false, true));
        for s in &p.steps {
            if let Some(a) = &s.action {
                match a.kind.as_str() {
                    "route" => assert!(["#/updates", "#/integrity", "#/storage", "#/monitor"].contains(&a.target.as_str()), "pagina sconosciuta: {}", a.target),
                    "setting" => assert_eq!(a.target, "memory_diagnostic"),
                    "elevate" => assert_eq!(s.id, "admin"),
                    "winupdate" => assert_eq!(s.id, "updates"),
                    "sfc" => assert_eq!(s.id, "files"),
                    "power_plan" => assert_eq!((s.id.as_str(), a.target.as_str()), ("plan", crate::optimizer::HIGH_PERF)),
                    k => panic!("azione sconosciuta {k}"),
                }
                assert!(!a.label.is_empty());
            }
            assert!(!s.how.is_empty(), "ogni passo dice come si fa");
        }
    }

    #[test]
    fn power_plan_step_only_when_the_optimizer_would_really_offer_it() {
        let r = report(&["0x00000124"], 20, 0, 1);
        let with = fix_plan(&r, &ctx(true, true));
        let step = with.steps.iter().find(|s| s.id == "plan").expect("passo del piano di alimentazione");
        assert!(step.caution.as_deref().unwrap().contains("prova"), "presentato come prova");
        assert!(ids(&with).iter().position(|i| *i == "power") < ids(&with).iter().position(|i| *i == "oc"));
        let without = fix_plan(&r, &ctx(true, false));
        assert!(!ids(&without).contains(&"plan"), "portatile, piano già attivo o assente: nessun pulsante che non servirebbe");
        // Solo reset del driver video: il piano di alimentazione non è un indizio.
        assert!(!ids(&fix_plan(&report(&[], 0, 3, 0), &ctx(true, true))).contains(&"plan"));
    }

    #[test]
    fn interventions_are_declared_as_confirmed_actions_not_silent_fixes() {
        let p = fix_plan(&report(&["0x0000001A"], 2, 0, 0), &ctx(true, true));
        for id in ["updates", "files", "plan"] {
            let s = p.steps.iter().find(|s| s.id == id).unwrap();
            assert!(s.action.is_some(), "{id}: ha un pulsante");
        }
        let upd = p.steps.iter().find(|s| s.id == "updates").unwrap();
        assert!(upd.how.iter().any(|h| h.contains("solo quelli che scegli tu")) && upd.how.iter().any(|h| h.contains("Non riavvia")));
    }
}
