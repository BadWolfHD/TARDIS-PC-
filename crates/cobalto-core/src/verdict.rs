//! Verdetto «perché il PC laggia?»: guasto o usura, limite della potenza dell'hardware,
//! oppure qualcosa che si può sistemare.
//!
//! Non misura nulla di nuovo: mette in ordine i controlli di salute (dischi, errori hardware,
//! temperature, driver…) e l'ultima partita registrata. Regole:
//! - una causa è «supportata» solo se almeno una prova reale (misura o stato dichiarato da
//!   Windows/driver) la sostiene; una prova «possibile» dà solo «da verificare»;
//! - «non supportata» solo se tutti i controlli rilevanti erano disponibili ed erano a posto;
//! - se un dato manca, la causa resta «sconosciuta» e si dice che cosa manca;
//! - la durata residua di un componente non si prevede: si mostrano i segni di usura di oggi.

use crate::diagnose::Diagnosis;
use crate::health::{Check, CheckClass, CheckStatus, HealthReport};
use crate::model::Inventory;
use crate::session::SessionSummary;
use crate::solutions::{self, Solution};
use crate::thermal::ryzen_model;
use serde::{Deserialize, Serialize};

/// Sotto questa durata una partita registrata è troppo breve per concludere qualcosa.
pub const MIN_SESSION_S: u32 = 120;
/// Da quanti anni in poi l'età di CPU o scheda video viene segnalata come indizio.
const OLD_YEARS: u32 = 8;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "VerdictFinding"))]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub summary: String,
    /// "critical" | "warning" | "info"
    #[cfg_attr(test, ts(type = "\"critical\" | \"warning\" | \"info\""))]
    pub severity: String,
    /// `true`: misura diretta o stato dichiarato da Windows; `false`: indizio o inferenza.
    pub real: bool,
    pub evidence: Vec<String>,
    pub todo: Vec<String>,
    /// "salute" | "partita" | "hardware"
    #[cfg_attr(test, ts(type = "\"salute\" | \"partita\" | \"hardware\""))]
    pub source: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "VerdictCause"))]
pub struct Cause {
    /// "wear" | "limit" | "fixable"
    #[cfg_attr(test, ts(type = "\"wear\" | \"limit\" | \"fixable\""))]
    pub id: String,
    pub label: String,
    pub question: String,
    /// "supported" | "possible" | "not_supported" | "unknown"
    #[cfg_attr(test, ts(type = "\"supported\" | \"possible\" | \"not_supported\" | \"unknown\""))]
    pub status: String,
    pub summary: String,
    pub findings: Vec<Finding>,
    /// Controlli fatti e risultati a posto.
    pub ok: Vec<String>,
    /// Che cosa non si è potuto misurare e perché.
    pub missing: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "VerdictComponent"))]
pub struct Component {
    /// "cpu" | "gpu" | "ram" | "disk" | "board"
    #[cfg_attr(test, ts(type = "\"cpu\" | \"gpu\" | \"ram\" | \"disk\" | \"board\""))]
    pub kind: String,
    pub name: String,
    pub details: Vec<String>,
    pub age_label: Option<String>,
    pub year: Option<u32>,
    pub years_old: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "VerdictSession"))]
pub struct SessionRef {
    pub id: String,
    pub game: String,
    pub ended_ms: i64,
    pub duration_s: u32,
    pub avg_fps: Option<f64>,
    pub fps_available: bool,
    /// `false` se la partita è troppo breve per essere usata nel verdetto.
    pub used: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Verdict {
    /// "fault" | "mixed" | "limit" | "fixable" | "check" | "fine" | "unknown"
    #[cfg_attr(test, ts(type = "\"fault\" | \"mixed\" | \"limit\" | \"fixable\" | \"check\" | \"fine\" | \"unknown\""))]
    pub kind: String,
    pub headline: String,
    pub detail: String,
    pub causes: Vec<Cause>,
    pub components: Vec<Component>,
    pub session: Option<SessionRef>,
    pub notes: Vec<String>,
    /// Passi che l'utente può fare subito per avere un verdetto più completo:
    /// "stability_scan" (leggere il registro eventi di Windows) e "record_session" (registrare una partita).
    #[cfg_attr(test, ts(type = "(\"stability_scan\" | \"record_session\")[]"))]
    pub actions: Vec<String>,
    /// «Cosa fare»: soluzioni concrete (subito, manutenzione, hardware) legate alle prove.
    pub solutions: Vec<Solution>,
    pub generated_ms: i64,
}

pub struct SessionInput<'a> {
    pub id: &'a str,
    pub game: &'a str,
    pub ended_ms: i64,
    pub summary: &'a SessionSummary,
    pub diagnosis: &'a Diagnosis,
}

pub struct VerdictInput<'a> {
    pub health: &'a HealthReport,
    pub inv: &'a Inventory,
    pub session: Option<SessionInput<'a>>,
    pub now_ms: i64,
}

const WEAR_IDS: [&str; 6] = ["hw_disk_health", "hw_smart_predict", "hw_ssd_wear", "hw_disk_errors", "hw_whea", "hw_crashes"];
const FIX_IDS: [&str; 12] =
    ["temp_cpu", "temp_gpu", "temp_throttle", "temp_disk", "perf_power", "perf_ram", "perf_cpu", "stor_system", "stor_other", "stor_media", "sw_gpu_driver", "sw_problem_devices"];
const TEMP_IDS: [&str; 3] = ["temp_cpu", "temp_gpu", "temp_throttle"];

// ───────────────────────────── età dei componenti ─────────────────────────────

pub struct Gen {
    pub label: String,
    pub year: u32,
}

/// Anno civile (UTC) di un istante in millisecondi.
pub fn year_of(ms: i64) -> i32 {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if month <= 2 { 1 } else { 0 }) as i32
}

/// Generazione di una CPU Intel Core (i3/i5/i7/i9) o AMD Ryzen dal nome del modello, con l'anno
/// indicativo di presentazione. `None` se il nome non è riconosciuto con certezza.
pub fn cpu_generation(name: &str) -> Option<Gen> {
    let n = name.to_lowercase();
    if n.contains("intel") && n.contains("core") && !n.contains("ultra") {
        const YEARS: [u32; 14] = [2009, 2011, 2012, 2013, 2015, 2015, 2017, 2017, 2018, 2019, 2021, 2021, 2022, 2023];
        for tok in n.split_whitespace() {
            let t = tok.trim_matches(|c| c == '(' || c == ')');
            let Some(rest) = ["i3-", "i5-", "i7-", "i9-"].iter().find_map(|p| t.strip_prefix(p)) else { continue };
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let generation: usize = match digits.len() {
                3 => 1,
                4 if digits.starts_with('1') => digits[..2].parse().ok()?,
                4 => digits[..1].parse().ok()?,
                5 => digits[..2].parse().ok()?,
                _ => return None,
            };
            let year = *YEARS.get(generation.checked_sub(1)?)?;
            return Some(Gen { label: format!("Intel Core di {generation}ª generazione"), year });
        }
        return None;
    }
    if n.contains("ryzen") {
        let (series, _) = ryzen_model(&n)?;
        let year = match series / 1000 {
            1 => 2017,
            2 => 2018,
            3 => 2019,
            4 | 5 => 2020,
            6 | 7 => 2022,
            8 | 9 => 2024,
            _ => return None,
        };
        return Some(Gen { label: format!("AMD Ryzen serie {}000", series / 1000), year });
    }
    None
}

/// Serie di una scheda video NVIDIA GeForce (GT/GTX/RTX) o AMD Radeon RX dal nome, con l'anno
/// indicativo di presentazione della serie. `None` per grafiche integrate o nomi non riconosciuti.
pub fn gpu_generation(name: &str) -> Option<Gen> {
    let n = name.to_lowercase();
    let toks: Vec<&str> = n.split_whitespace().collect();
    let digits_after = |kw: &[&str]| -> Option<String> {
        let i = toks.iter().position(|t| kw.contains(t))?;
        let d: String = toks.get(i + 1)?.chars().take_while(|c| c.is_ascii_digit()).collect();
        (d.len() == 3 || d.len() == 4).then_some(d)
    };
    if n.contains("geforce") || n.contains("nvidia") {
        let d = digits_after(&["gtx", "rtx", "gt"])?;
        let (series, year) = if d.len() == 4 {
            let year = match &d[..2] {
                "10" => 2016,
                "16" => 2019,
                "20" => 2018,
                "30" => 2020,
                "40" => 2022,
                "50" => 2025,
                _ => return None,
            };
            (format!("serie {}", &d[..2]), year)
        } else {
            let year = match &d[..1] {
                "4" => 2010,
                "5" => 2011,
                "6" => 2012,
                "7" => 2013,
                "8" | "9" => 2014,
                _ => return None,
            };
            (format!("serie {}00", &d[..1]), year)
        };
        return Some(Gen { label: format!("NVIDIA GeForce {series}"), year });
    }
    if n.contains("radeon") {
        let d = digits_after(&["rx"])?;
        let (series, year) = if d.len() == 3 {
            match &d[..1] {
                "4" => ("serie 400", 2016),
                "5" => ("serie 500", 2017),
                _ => return None,
            }
        } else {
            match &d[..1] {
                "5" => ("serie 5000", 2019),
                "6" => ("serie 6000", 2020),
                "7" => ("serie 7000", 2022),
                "9" => ("serie 9000", 2025),
                _ => return None,
            }
        };
        return Some(Gen { label: format!("AMD Radeon RX {series}"), year });
    }
    None
}

fn components(inv: &Inventory, now_ms: i64) -> Vec<Component> {
    let this_year = year_of(now_ms).max(0) as u32;
    let aged = |g: Option<Gen>| -> (Option<String>, Option<u32>, Option<u32>) {
        match g {
            Some(g) => (Some(g.label), Some(g.year), Some(this_year.saturating_sub(g.year))),
            None => (None, None, None),
        }
    };
    let mut out = Vec::new();
    if !inv.cpu.name.trim().is_empty() {
        let mut details = Vec::new();
        if let (Some(c), Some(t)) = (inv.cpu.cores, inv.cpu.threads) {
            details.push(format!("{c} core, {t} thread"));
        }
        if let Some(m) = inv.cpu.max_mhz {
            details.push(format!("fino a {:.1} GHz dichiarati", m as f64 / 1000.0));
        }
        let (age_label, year, years_old) = aged(cpu_generation(&inv.cpu.name));
        out.push(Component { kind: "cpu".into(), name: inv.cpu.name.trim().into(), details, age_label, year, years_old });
    }
    for g in inv.gpus.iter().filter(|g| !g.name.trim().is_empty()) {
        let mut details = Vec::new();
        if let Some(v) = g.vram_bytes.or(g.adapter_ram).filter(|v| *v > 0) {
            details.push(format!("{:.0} GB di memoria video", v as f64 / 1_073_741_824.0));
        }
        if g.is_integrated == Some(true) {
            details.push("grafica integrata nel processore".into());
        }
        let (age_label, year, years_old) = aged(gpu_generation(&g.name));
        out.push(Component { kind: "gpu".into(), name: g.name.trim().into(), details, age_label, year, years_old });
    }
    if inv.memory.total_bytes > 0 {
        let mut details = Vec::new();
        if !inv.memory.modules.is_empty() {
            details.push(format!("{} moduli", inv.memory.modules.len()));
        }
        out.push(Component { kind: "ram".into(), name: format!("{:.0} GB di RAM", inv.memory.total_bytes as f64 / 1_073_741_824.0), details, ..Default::default() });
    }
    for d in &inv.disks {
        let mut details = Vec::new();
        if !d.media.is_empty() {
            details.push(d.media.clone());
        }
        if let Some(s) = d.size {
            details.push(format!("{:.0} GB", s as f64 / 1e9));
        }
        if !d.health.is_empty() {
            details.push(format!("stato dichiarato da Windows: {}", d.health));
        }
        if let Some(w) = d.wear {
            details.push(format!("usura {w:.0}%"));
        }
        if let Some(h) = d.poh {
            details.push(format!("{h} ore di funzionamento (circa {:.1} anni di uso continuo)", h as f64 / 8766.0));
        }
        out.push(Component { kind: "disk".into(), name: if d.name.is_empty() { format!("Disco {}", d.number) } else { d.name.clone() }, details, ..Default::default() });
    }
    if let Some(ms) = inv.board.bios_date_ms.filter(|m| *m > 0) {
        let name = [inv.board.manufacturer.as_str(), inv.board.product.as_str()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        let year = year_of(ms).max(0) as u32;
        out.push(Component {
            kind: "board".into(),
            name: if name.is_empty() { "Scheda madre".into() } else { name },
            details: vec![format!("BIOS del {year}")],
            age_label: None,
            year: Some(year),
            years_old: Some(this_year.saturating_sub(year)),
        });
    }
    out
}

// ───────────────────────────── costruzione ─────────────────────────────

fn status_of(findings: &[Finding], ok: usize, missing: usize) -> &'static str {
    if findings.iter().any(|f| f.real && f.severity != "info") {
        "supported"
    } else if !findings.is_empty() {
        "possible"
    } else if ok > 0 && missing == 0 {
        "not_supported"
    } else {
        "unknown"
    }
}

fn from_check(c: &Check) -> Finding {
    Finding {
        id: c.id.clone(),
        title: c.title.clone(),
        summary: c.summary.clone(),
        severity: match c.status {
            CheckStatus::Critical => "critical",
            CheckStatus::Warning => "warning",
            _ => "info",
        }
        .into(),
        real: c.class == CheckClass::Real,
        evidence: c.evidence.clone(),
        todo: c.fix_hint.iter().cloned().collect(),
        source: "salute".into(),
    }
}

/// Smista i controlli di salute con gli id dati in: problemi, controlli a posto, dati mancanti.
fn sort_checks(health: &HealthReport, ids: &[&str], skip: &[&str]) -> (Vec<Finding>, Vec<String>, Vec<String>) {
    let (mut findings, mut ok, mut missing) = (Vec::new(), Vec::new(), Vec::new());
    for c in health.categories.iter().flat_map(|c| c.checks.iter()).filter(|c| ids.contains(&c.id.as_str()) && !skip.contains(&c.id.as_str())) {
        match c.status {
            CheckStatus::Ok => ok.push(c.title.clone()),
            CheckStatus::Unavailable => missing.push(format!("{}: {}", c.title, c.summary)),
            CheckStatus::Info if c.id != "stor_media" => ok.push(c.title.clone()),
            _ => findings.push(from_check(c)),
        }
    }
    (findings, ok, missing)
}

fn from_hypothesis(h: &crate::diagnose::Hypothesis) -> Finding {
    Finding {
        id: h.id.clone(),
        title: h.label.clone(),
        summary: h.evidence.first().cloned().unwrap_or_default(),
        severity: "warning".into(),
        real: true,
        evidence: h.evidence.clone(),
        todo: h.what_to_do.clone(),
        source: "partita".into(),
    }
}

/// Aggiunge ai tre elenchi l'esito delle ipotesi della partita con gli id indicati.
fn take_hypotheses(d: &Diagnosis, ids: &[&str], quiet_unknown: &[&str], findings: &mut Vec<Finding>, ok: &mut Vec<String>, missing: &mut Vec<String>) {
    for h in d.hypotheses.iter().filter(|h| ids.contains(&h.id.as_str())) {
        match h.status.as_str() {
            "supported" => findings.push(from_hypothesis(h)),
            "not_supported" => ok.push(h.label.clone()),
            _ if quiet_unknown.contains(&h.id.as_str()) => {}
            _ => missing.push(format!("{}: {}", h.label, h.evidence.last().cloned().unwrap_or_else(|| "dato non disponibile".into()))),
        }
    }
}

fn hint(id: &str, title: &str, summary: &str, evidence: Vec<String>) -> Finding {
    Finding { id: id.into(), title: title.into(), summary: summary.into(), severity: "info".into(), real: false, evidence, todo: vec![], source: "hardware".into() }
}

/// Indizi sulla potenza, ricavati dai dati dichiarati dal PC (non dalle prestazioni misurate).
fn power_hints(inv: &Inventory, comps: &[Component]) -> Vec<Finding> {
    let mut v = Vec::new();
    let real_gpus: Vec<_> = inv.gpus.iter().filter(|g| !g.name.to_lowercase().contains("basic display")).collect();
    if !real_gpus.is_empty() && real_gpus.iter().all(|g| g.is_integrated == Some(true)) {
        v.push(hint(
            "integrated_gpu",
            "Il PC usa la grafica integrata nel processore",
            "Le grafiche integrate sono pensate per l'uso di tutti i giorni: nei giochi 3D recenti di solito sono il limite.",
            real_gpus.iter().map(|g| g.name.clone()).collect(),
        ));
    }
    for g in real_gpus.iter().filter(|g| g.is_integrated == Some(false)) {
        if let Some(vram) = g.vram_bytes.filter(|v| *v > 0 && *v <= 4 * 1_073_741_824) {
            v.push(hint(
                "low_vram",
                "Poca memoria video",
                "I giochi recenti con texture di alta qualità possono riempirla: in quel caso conviene abbassare le texture.",
                vec![format!("{}: {:.0} GB di memoria video", g.name, vram as f64 / 1_073_741_824.0)],
            ));
        }
    }
    if inv.memory.total_bytes > 0 && inv.memory.total_bytes <= 8_800_000_000 {
        v.push(hint(
            "low_ram",
            "Solo 8 GB di RAM o meno",
            "È il minimo per molti giochi recenti, con il sistema e i programmi aperti.",
            vec![format!("RAM installata: {:.1} GB", inv.memory.total_bytes as f64 / 1_073_741_824.0)],
        ));
    }
    if let Some(t) = inv.cpu.threads.filter(|t| *t > 0 && *t <= 4) {
        v.push(hint("few_threads", "Processore con pochi thread", "Molti giochi recenti sfruttano più di quattro thread.", vec![format!("{}: {t} thread", inv.cpu.name.trim())]));
    }
    for c in comps.iter().filter(|c| (c.kind == "cpu" || c.kind == "gpu") && c.years_old.map(|y| y >= OLD_YEARS).unwrap_or(false)) {
        let id = if c.kind == "cpu" { "old_cpu" } else { "old_gpu" };
        let title = if c.kind == "cpu" { "Processore di molti anni fa" } else { "Scheda video di molti anni fa" };
        v.push(hint(
            id,
            title,
            "L'età non è un guasto: un PC vecchio ma tenuto bene funziona. Ma i giochi nuovi sono pensati per hardware più recente.",
            vec![format!("{}: {}, presentata intorno al {} (circa {} anni fa)", c.name, c.age_label.clone().unwrap_or_default(), c.year.unwrap_or(0), c.years_old.unwrap_or(0))],
        ));
    }
    v
}

fn make_cause(id: &str, label: &str, question: &str, findings: Vec<Finding>, ok: Vec<String>, missing: Vec<String>) -> Cause {
    let status = status_of(&findings, ok.len(), missing.len()).to_string();
    Cause { id: id.into(), label: label.into(), question: question.into(), status, summary: String::new(), findings, ok, missing }
}

fn titles(c: &Cause, only_real: bool) -> String {
    c.findings.iter().filter(|f| !only_real || (f.real && f.severity != "info")).map(|f| f.title.as_str()).take(3).collect::<Vec<_>>().join("; ")
}

pub fn build(i: &VerdictInput) -> Verdict {
    let comps = components(i.inv, i.now_ms);
    let sess = i.session.as_ref().filter(|s| s.summary.duration_s >= MIN_SESSION_S);
    let mut notes =
        vec!["Cobalto non può prevedere quanto durerà un componente: mostra i segni di usura che il PC dichiara adesso (dischi, errori, temperature), non una data di fine vita.".to_string()];

    // 1. Guasto o usura
    let (w_f, w_ok, w_missing) = sort_checks(i.health, &WEAR_IDS, &[]);
    let mut wear = make_cause("wear", "Guasto o usura", "Un componente si sta rovinando?", w_f, w_ok, w_missing);

    // 2. Si può sistemare
    let temps_from_game = sess.map(|s| s.diagnosis.hypotheses.iter().any(|h| h.id == "temperatures" && h.status == "supported")).unwrap_or(false);
    let skip: &[&str] = if temps_from_game { &TEMP_IDS } else { &[] };
    let (mut f_f, mut f_ok, mut f_missing) = sort_checks(i.health, &FIX_IDS, skip);
    if let Some(s) = sess {
        take_hypotheses(s.diagnosis, &["temperatures", "drivers", "background", "storage", "power"], &[], &mut f_f, &mut f_ok, &mut f_missing);
    }
    let mut fixable = make_cause("fixable", "Si può sistemare", "C'è qualcosa da correggere senza cambiare hardware?", f_f, f_ok, f_missing);

    // 3. Limite della potenza
    let (mut l_f, mut l_ok, mut l_missing) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(s) = sess {
        take_hypotheses(s.diagnosis, &["gpu_limit", "cpu_limit", "ram"], &[], &mut l_f, &mut l_ok, &mut l_missing);
        if !s.summary.fps_available {
            l_missing.push("FPS e frame time non misurati in questa partita (serve PresentMon): il confronto tra CPU e scheda video è meno affidabile.".to_string());
        }
    } else if let Some(s) = i.session.as_ref() {
        l_missing.push(format!("L'ultima partita registrata ({}) dura solo {} s: ne servono almeno {MIN_SESSION_S} per concludere qualcosa.", s.game, s.summary.duration_s));
    } else {
        l_missing.push("Nessuna partita registrata: senza misure durante il gioco non si può dire se la potenza basta.".to_string());
    }
    l_f.extend(power_hints(i.inv, &comps));
    let mut limit = make_cause("limit", "Limite della potenza", "L'hardware è troppo debole per questo gioco?", l_f, l_ok, l_missing);

    // Frasi di sintesi per causa
    let game = sess.map(|s| s.game.to_string()).unwrap_or_default();
    wear.summary = match wear.status.as_str() {
        "supported" => format!("Segni reali: {}.", titles(&wear, true)),
        "possible" => format!("Segnali da verificare: {}.", titles(&wear, false)),
        "not_supported" => "Nessun segno di guasto nei controlli fatti.".into(),
        _ if !wear.ok.is_empty() => "Nessun segno di guasto nei controlli possibili, ma alcuni non sono stati eseguiti.".into(),
        _ => "Non ci sono dati per giudicare.".into(),
    };
    fixable.summary = match fixable.status.as_str() {
        "supported" => format!("Da correggere: {}.", titles(&fixable, true)),
        "possible" => format!("Possibili miglioramenti: {}.", titles(&fixable, false)),
        "not_supported" => "Niente da correggere nei controlli fatti.".into(),
        _ => "Non ci sono dati sufficienti per giudicare.".into(),
    };
    limit.summary = match limit.status.as_str() {
        "supported" => format!("Nella partita di {game}: {}.", titles(&limit, true)),
        "possible" => format!("Indizi dai dati del PC: {}. Per averne la prova serve registrare una partita.", titles(&limit, false)),
        "not_supported" => format!("Nella partita di {game} né CPU, né scheda video, né RAM erano al limite."),
        _ => "Per saperlo serve registrare una partita.".into(),
    };

    // Verdetto complessivo
    let (kind, headline, mut detail) = match (wear.status.as_str(), limit.status.as_str(), fixable.status.as_str()) {
        ("supported", _, _) => ("fault", "Ci sono segni di guasto o usura".to_string(), format!("{}. Da controllare per primi.", titles(&wear, true))),
        (_, "supported", "supported") => {
            ("mixed", "L'hardware è al limite, ma qualcosa si può migliorare".to_string(), format!("Al limite: {}. Da sistemare: {}.", titles(&limit, true), titles(&fixable, true)))
        }
        (_, "supported", _) => {
            ("limit", "Il limite è la potenza dell'hardware".to_string(), format!("{}. Non è un guasto: servono impostazioni più basse o hardware più potente.", titles(&limit, true)))
        }
        (_, _, "supported") => ("fixable", "Il PC non è rotto: si può migliorare".to_string(), format!("{}.", titles(&fixable, true))),
        ("possible", _, _) | (_, _, "possible") => {
            let t = [&wear, &fixable].iter().filter(|c| c.status == "possible").map(|c| titles(c, false)).collect::<Vec<_>>().join("; ");
            ("check", "Qualche segnale da verificare".to_string(), format!("{t}. Indizi, non prove."))
        }
        (w, l, _) if (w == "not_supported" || !wear.ok.is_empty()) && sess.is_some() && l == "not_supported" => {
            ("fine", "Il PC sta reggendo bene".to_string(), "Nessun guasto, nessun limite di potenza, niente da correggere.".to_string())
        }
        (w, _, _) if w == "not_supported" || !wear.ok.is_empty() => ("fine", "Nessun segno di guasto".to_string(), "Per sapere se è la potenza, registra una partita.".to_string()),
        _ => ("unknown", "Dati insufficienti".to_string(), "Avvia Cobalto come amministratore: molti controlli lo richiedono.".to_string()),
    };
    if kind == "fine" && !wear.missing.is_empty() {
        detail.push_str(" Controlli non eseguiti: vedi «Guasto o usura».");
    }
    if kind == "fine" && limit.status == "possible" {
        detail.push_str(&format!(" Indizi sulla potenza: {}.", titles(&limit, false)));
    }
    if i.session.is_none() {
        notes.push("Gli FPS reali si misurano solo registrando una partita (Prestazioni di gioco).".into());
    }
    let mut actions = Vec::new();
    let stability_missing = i
        .health
        .categories
        .iter()
        .flat_map(|c| c.checks.iter())
        .any(|c| (c.id == "hw_whea" || c.id == "hw_crashes") && c.status == CheckStatus::Unavailable && c.summary.contains("analisi di stabilità"));
    if stability_missing {
        actions.push("stability_scan".to_string());
    }
    if sess.is_none() {
        actions.push("record_session".to_string());
    }

    let session = i.session.as_ref().map(|s| SessionRef {
        id: s.id.into(),
        game: s.game.into(),
        ended_ms: s.ended_ms,
        duration_s: s.summary.duration_s,
        avg_fps: s.summary.avg_fps,
        fps_available: s.summary.fps_available,
        used: s.summary.duration_s >= MIN_SESSION_S,
    });
    let solutions = solutions::build(i.health, i.inv, sess.map(|s| s.diagnosis));
    Verdict { kind: kind.into(), headline, detail, causes: vec![wear, limit, fixable], components: comps, session, notes, actions, solutions, generated_ms: i.now_ms }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnose::Hypothesis;
    use crate::health::{CategoryScore, HealthConfig};
    use crate::model::{CpuInfo, GpuInfo, MemoryInfo};

    const NOW: i64 = 1_797_638_400_000; // 19-12-2026

    fn chk(id: &str, status: CheckStatus, class: CheckClass) -> Check {
        Check { id: id.into(), category: "x".into(), title: format!("T-{id}"), status, class, summary: format!("S-{id}"), evidence: vec![], penalty: 0.0, learn_id: None, fix_hint: None }
    }
    fn report(checks: Vec<Check>) -> HealthReport {
        HealthReport {
            generated_ms: NOW,
            total: Some(90),
            label: "Ottimo".into(),
            coverage_pct: 100,
            categories: vec![CategoryScore { id: "x".into(), name: "X".into(), weight: 1.0, score: Some(90), checks_available: checks.len(), checks_total: checks.len(), note: None, checks }],
            factors: vec![],
            config: HealthConfig::default(),
            method: String::new(),
        }
    }
    fn all_ok() -> Vec<Check> {
        WEAR_IDS.iter().chain(FIX_IDS.iter()).map(|id| chk(id, CheckStatus::Ok, CheckClass::Real)).collect()
    }
    fn inv() -> Inventory {
        Inventory {
            cpu: CpuInfo { name: "AMD Ryzen 5 5600X 6-Core Processor".into(), cores: Some(6), threads: Some(12), ..Default::default() },
            gpus: vec![GpuInfo { name: "NVIDIA GeForce RTX 3060".into(), vram_bytes: Some(12 * 1_073_741_824), is_integrated: Some(false), ..Default::default() }],
            memory: MemoryInfo { total_bytes: 32 * 1_073_741_824, ..Default::default() },
            ..Default::default()
        }
    }
    fn hyp(id: &str, status: &str) -> Hypothesis {
        Hypothesis { id: id.into(), label: format!("L-{id}"), status: status.into(), evidence: vec![format!("E-{id}")], what_to_do: vec![] }
    }
    fn diag(sup: &[&str]) -> Diagnosis {
        let all = ["temperatures", "cpu_limit", "gpu_limit", "ram", "drivers", "background", "storage", "power"];
        Diagnosis { hypotheses: all.iter().map(|id| hyp(id, if sup.contains(id) { "supported" } else { "not_supported" })).collect(), verdict: String::new() }
    }
    fn summary(secs: u32) -> SessionSummary {
        SessionSummary { duration_s: secs, fps_available: true, avg_fps: Some(60.0), ..Default::default() }
    }
    fn run(h: &HealthReport, inv: &Inventory, s: Option<(&SessionSummary, &Diagnosis)>) -> Verdict {
        build(&VerdictInput { health: h, inv, session: s.map(|(summary, diagnosis)| SessionInput { id: "s1", game: "Fortnite", ended_ms: NOW, summary, diagnosis }), now_ms: NOW })
    }
    fn cause<'a>(v: &'a Verdict, id: &str) -> &'a Cause {
        v.causes.iter().find(|c| c.id == id).unwrap()
    }

    #[test]
    fn healthy_pc_without_session_is_fine_and_asks_for_a_session() {
        let v = run(&report(all_ok()), &inv(), None);
        assert_eq!(v.kind, "fine");
        assert!(!v.actions.contains(&"stability_scan".to_string()));
        assert_eq!(cause(&v, "wear").status, "not_supported");
        assert_eq!(cause(&v, "limit").status, "unknown", "senza partita la potenza non si può giudicare");
        assert!(v.detail.contains("registra una partita"));
        assert!(v.notes.iter().any(|n| n.contains("non può prevedere")));
    }

    #[test]
    fn real_wear_finding_wins_over_everything() {
        let mut c = all_ok();
        c.retain(|x| x.id != "hw_ssd_wear");
        c.push(chk("hw_ssd_wear", CheckStatus::Critical, CheckClass::Real));
        let v = run(&report(c), &inv(), Some((&summary(600), &diag(&["gpu_limit"]))));
        assert_eq!(v.kind, "fault");
        assert_eq!(cause(&v, "wear").status, "supported");
        assert!(v.detail.contains("T-hw_ssd_wear"));
    }

    #[test]
    fn possible_class_is_only_to_verify() {
        let mut c = all_ok();
        c.retain(|x| x.id != "hw_disk_errors");
        c.push(chk("hw_disk_errors", CheckStatus::Warning, CheckClass::Possible));
        let v = run(&report(c), &inv(), None);
        assert_eq!(cause(&v, "wear").status, "possible");
        assert_eq!(v.kind, "check");
        assert!(v.detail.contains("Indizi, non prove"));
    }

    #[test]
    fn missing_stability_scan_is_unknown_not_healthy() {
        let mut c = all_ok();
        c.retain(|x| x.id != "hw_whea" && x.id != "hw_crashes");
        for id in ["hw_whea", "hw_crashes"] {
            let mut x = chk(id, CheckStatus::Unavailable, CheckClass::Unavailable);
            x.summary = "Esegui l'analisi di stabilità per leggere il registro eventi.".into();
            c.push(x);
        }
        let v = run(&report(c), &inv(), None);
        let w = cause(&v, "wear");
        assert_eq!(w.status, "unknown");
        assert_eq!(w.missing.len(), 2);
        assert!(v.detail.contains("Controlli non eseguiti"));
        assert!(v.actions.contains(&"stability_scan".to_string()));
        assert!(v.actions.contains(&"record_session".to_string()));
    }

    #[test]
    fn no_data_at_all_is_unknown() {
        let v = run(&report(vec![]), &Inventory::default(), None);
        assert_eq!(v.kind, "unknown");
    }

    #[test]
    fn gpu_bound_game_is_a_limit_not_a_fault() {
        let v = run(&report(all_ok()), &inv(), Some((&summary(600), &diag(&["gpu_limit"]))));
        assert_eq!(v.kind, "limit");
        assert_eq!(cause(&v, "limit").status, "supported");
        assert_eq!(cause(&v, "wear").status, "not_supported");
        assert!(v.detail.contains("Non è un guasto") && cause(&v, "limit").summary.contains("Fortnite"));
    }

    #[test]
    fn limit_and_fixable_together_are_mixed() {
        let v = run(&report(all_ok()), &inv(), Some((&summary(600), &diag(&["cpu_limit", "background"]))));
        assert_eq!(v.kind, "mixed");
        assert!(v.detail.contains("L-background"));
    }

    #[test]
    fn game_session_with_nothing_found_says_pc_holds_up() {
        let v = run(&report(all_ok()), &inv(), Some((&summary(600), &diag(&[]))));
        assert_eq!(v.kind, "fine");
        assert_eq!(cause(&v, "limit").status, "not_supported");
        assert!(v.headline.contains("reggendo bene"));
    }

    #[test]
    fn short_session_is_not_used() {
        let v = run(&report(all_ok()), &inv(), Some((&summary(60), &diag(&["gpu_limit"]))));
        assert_ne!(v.kind, "limit");
        assert_eq!(cause(&v, "limit").status, "unknown");
        assert!(cause(&v, "limit").missing[0].contains("120"));
        assert!(!v.session.as_ref().unwrap().used);
    }

    #[test]
    fn game_temperature_replaces_idle_temperature_findings() {
        let mut c = all_ok();
        c.retain(|x| x.id != "temp_gpu");
        c.push(chk("temp_gpu", CheckStatus::Warning, CheckClass::Real));
        let v = run(&report(c), &inv(), Some((&summary(600), &diag(&["temperatures"]))));
        let f = cause(&v, "fixable");
        assert_eq!(f.findings.iter().filter(|x| x.source == "partita" && x.id == "temperatures").count(), 1);
        assert!(f.findings.iter().all(|x| x.id != "temp_gpu"), "nessun doppione");
    }

    #[test]
    fn modest_hardware_gives_hints_not_proof() {
        let mut i = inv();
        i.memory.total_bytes = 8 * 1_073_741_824;
        i.cpu = CpuInfo { name: "Intel(R) Core(TM) i5-4460 CPU @ 3.20GHz".into(), threads: Some(4), ..Default::default() };
        i.gpus = vec![GpuInfo { name: "NVIDIA GeForce GTX 750 Ti".into(), vram_bytes: Some(2 * 1_073_741_824), is_integrated: Some(false), ..Default::default() }];
        let v = run(&report(all_ok()), &i, None);
        let l = cause(&v, "limit");
        assert_eq!(l.status, "possible");
        assert!(l.findings.iter().all(|f| !f.real));
        for id in ["low_ram", "few_threads", "low_vram", "old_cpu", "old_gpu"] {
            assert!(l.findings.iter().any(|f| f.id == id), "manca {id}");
        }
        assert_eq!(v.kind, "fine", "gli indizi di potenza non cambiano il verdetto da soli");
        assert!(v.detail.contains("Indizi sulla potenza"));
    }

    #[test]
    fn integrated_only_gpu_is_flagged() {
        let mut i = inv();
        i.gpus = vec![GpuInfo { name: "Intel(R) UHD Graphics 630".into(), is_integrated: Some(true), ..Default::default() }];
        let v = run(&report(all_ok()), &i, None);
        assert!(cause(&v, "limit").findings.iter().any(|f| f.id == "integrated_gpu"));
    }

    #[test]
    fn hdd_is_a_hint_but_other_info_checks_are_not_problems() {
        let mut c = all_ok();
        c.retain(|x| x.id != "stor_media" && x.id != "perf_power");
        c.push(chk("stor_media", CheckStatus::Info, CheckClass::Real));
        c.push(chk("perf_power", CheckStatus::Info, CheckClass::Real));
        let v = run(&report(c), &inv(), None);
        let f = cause(&v, "fixable");
        assert_eq!(f.findings.len(), 1);
        assert_eq!(f.findings[0].id, "stor_media");
        assert!(f.ok.iter().any(|t| t == "T-perf_power"));
        assert_eq!(f.status, "possible");
    }

    #[test]
    fn components_report_real_facts_and_age() {
        let mut i = inv();
        i.disks = vec![crate::model::PhysicalDisk { number: "0".into(), name: "Samsung SSD 970".into(), media: "SSD".into(), wear: Some(12.0), poh: Some(17_532), ..Default::default() }];
        let v = run(&report(all_ok()), &i, None);
        let cpu = v.components.iter().find(|c| c.kind == "cpu").unwrap();
        assert_eq!(cpu.year, Some(2020));
        assert_eq!(cpu.years_old, Some(6));
        let d = v.components.iter().find(|c| c.kind == "disk").unwrap();
        assert!(d.details.iter().any(|x| x.contains("usura 12%")));
        assert!(d.details.iter().any(|x| x.contains("17532 ore") && x.contains("2.0 anni")));
    }

    #[test]
    fn year_of_handles_boundaries() {
        assert_eq!(year_of(0), 1970);
        assert_eq!(year_of(1_735_689_599_999), 2024);
        assert_eq!(year_of(1_735_689_600_000), 2025);
        assert_eq!(year_of(NOW), 2026);
    }

    #[test]
    fn cpu_generations_are_parsed_conservatively() {
        let g = |n: &str| cpu_generation(n).map(|g| g.year);
        assert_eq!(g("Intel(R) Core(TM) i5-4460 CPU @ 3.20GHz"), Some(2013));
        assert_eq!(g("12th Gen Intel(R) Core(TM) i7-12700K"), Some(2021));
        assert_eq!(g("Intel(R) Core(TM) i7-1165G7 @ 2.80GHz"), Some(2021));
        assert_eq!(g("Intel(R) Core(TM) i7-1260P"), Some(2021));
        assert_eq!(g("Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz"), Some(2017));
        assert_eq!(g("Intel(R) Core(TM) i7 CPU 920 @ 2.67GHz"), None, "formato antico: non riconosciuto");
        assert_eq!(g("AMD Ryzen 5 3600 6-Core Processor"), Some(2019));
        assert_eq!(g("AMD Ryzen 7 7800X3D 8-Core Processor"), Some(2022));
        assert_eq!(g("Intel(R) Xeon(R) Processor @ 2.10GHz"), None);
        assert_eq!(g("Intel(R) Core(TM) Ultra 7 155H"), None);
        assert_eq!(g("Intel(R) Pentium(R) CPU G4560"), None);
        assert_eq!(g("Qualcosa di sconosciuto"), None);
    }

    #[test]
    fn gpu_generations_are_parsed_conservatively() {
        let g = |n: &str| gpu_generation(n).map(|g| g.year);
        assert_eq!(g("NVIDIA GeForce GTX 1060 6GB"), Some(2016));
        assert_eq!(g("NVIDIA GeForce RTX 3060"), Some(2020));
        assert_eq!(g("NVIDIA GeForce RTX 4060 Laptop GPU"), Some(2022));
        assert_eq!(g("NVIDIA GeForce GTX 970"), Some(2014));
        assert_eq!(g("NVIDIA GeForce GTX 750 Ti"), Some(2013));
        assert_eq!(g("AMD Radeon RX 580 Series"), Some(2017));
        assert_eq!(g("AMD Radeon RX 6600 XT"), Some(2020));
        assert_eq!(g("Intel(R) UHD Graphics 630"), None);
        assert_eq!(g("AMD Radeon(TM) Graphics"), None);
        assert_eq!(g("Microsoft Basic Display Adapter"), None);
    }
}
