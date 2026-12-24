//! «Cosa fare»: soluzioni concrete, anche fuori dal software (pulizia, componenti da sostituire).
//!
//! Ogni soluzione nasce da una prova che il PC ha già dato (un controllo di salute, la diagnosi
//! dell'ultima partita o un dato dichiarato dall'hardware). Regole:
//! - nessuna soluzione senza prova: dati mancanti o sensori assenti non producono consigli;
//! - tre tipi: **Subito** (pochi minuti, nessun costo), **Manutenzione** (pulizia e controlli
//!   fisici), **Hardware** (componente da sostituire o aggiungere);
//! - niente prezzi, niente marche o negozi, nessuna promessa di «+X FPS»;
//! - `real` è `true` solo se la prova è una misura o uno stato dichiarato da Windows; altrimenti
//!   la soluzione è presentata come «da verificare».

use crate::diagnose::Diagnosis;
use crate::health::{Check, CheckClass, CheckStatus, HealthReport};
use crate::model::Inventory;
use serde::{Deserialize, Serialize};

const GIB: f64 = 1_073_741_824.0;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Solution {
    pub id: String,
    /// "subito" | "manutenzione" | "hardware"
    #[cfg_attr(test, ts(type = "\"subito\" | \"manutenzione\" | \"hardware\""))]
    pub kind: String,
    pub title: String,
    /// Una sola frase: perché si propone.
    pub why: String,
    /// Le prove e i dettagli, mostrati solo su richiesta.
    pub details: Vec<String>,
    /// Pagina dell'app che aiuta a farlo (`#/…`), se esiste.
    pub route: Option<String>,
    pub route_label: Option<String>,
    /// "critical" | "warning" | "info"
    #[cfg_attr(test, ts(type = "\"critical\" | \"warning\" | \"info\""))]
    pub severity: String,
    /// `true`: prova misurata o dichiarata da Windows. `false`: indizio da verificare.
    pub real: bool,
    /// Id dei controlli di salute su cui si basa (per non ripetere lo stesso avviso altrove).
    pub basis: Vec<String>,
}

fn rank(sev: &str) -> u8 {
    match sev {
        "critical" => 0,
        "warning" => 1,
        _ => 2,
    }
}

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "subito" => 0,
        "manutenzione" => 1,
        _ => 2,
    }
}

fn find<'a>(h: &'a HealthReport, id: &str) -> Option<&'a Check> {
    h.categories.iter().flat_map(|c| c.checks.iter()).find(|c| c.id == id)
}

/// Il controllo, se segnala un avviso o un problema.
fn flagged<'a>(h: &'a HealthReport, id: &str) -> Option<&'a Check> {
    find(h, id).filter(|c| matches!(c.status, CheckStatus::Warning | CheckStatus::Critical))
}

fn sev_of(c: &Check) -> &'static str {
    match c.status {
        CheckStatus::Critical => "critical",
        CheckStatus::Warning => "warning",
        _ => "info",
    }
}

fn lines(c: &Check) -> Vec<String> {
    let mut v = vec![c.summary.clone()];
    v.extend(c.evidence.iter().cloned());
    v
}

struct Out(Vec<Solution>);

impl Out {
    /// Aggiunge una soluzione; se l'id esiste già unisce prove e tiene la gravità maggiore.
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, id: &str, kind: &str, title: &str, why: &str, details: Vec<String>, route: Option<(&str, &str)>, severity: &str, real: bool, basis: &[&str]) {
        if let Some(s) = self.0.iter_mut().find(|s| s.id == id) {
            for d in details {
                if !s.details.contains(&d) {
                    s.details.push(d);
                }
            }
            if rank(severity) < rank(&s.severity) {
                s.severity = severity.into();
            }
            s.real |= real;
            for b in basis {
                if !s.basis.iter().any(|x| x == b) {
                    s.basis.push((*b).into());
                }
            }
            return;
        }
        self.0.push(Solution {
            id: id.into(),
            kind: kind.into(),
            title: title.into(),
            why: why.into(),
            details,
            route: route.map(|r| r.0.into()),
            route_label: route.map(|r| r.1.into()),
            severity: severity.into(),
            real,
            basis: basis.iter().map(|b| (*b).into()).collect(),
        });
    }
}

/// Dati sulla RAM utili per scegliere cosa comprare: tipo, velocità, slot liberi, massimo dichiarato.
pub fn ram_details(inv: &Inventory) -> Vec<String> {
    let m = &inv.memory;
    let mut v = Vec::new();
    if m.total_bytes > 0 {
        let n = m.modules.len();
        let mut s = format!("RAM installata: {:.0} GB", m.total_bytes as f64 / GIB);
        if n > 0 {
            s.push_str(&format!(" in {n} {}", if n == 1 { "modulo" } else { "moduli" }));
        }
        if let Some(first) = m.modules.first() {
            let t = first.type_label();
            if t != "n/d" {
                s.push_str(&format!(", {t}"));
            }
            if let Some(mhz) = first.configured.or(first.speed).filter(|x| *x > 0) {
                s.push_str(&format!(" a {mhz} MHz"));
            }
        }
        v.push(s);
    }
    if let (Some(slots), n) = (m.slots.filter(|s| *s > 0), m.modules.len()) {
        if n > 0 {
            let free = (slots as usize).saturating_sub(n);
            v.push(format!("Slot per la RAM: {slots} in tutto, {free} {}", if free == 1 { "libero" } else { "liberi" }));
            if free == 0 {
                v.push("Nessuno slot libero: per avere più RAM si sostituiscono i moduli (in alcuni portatili la RAM è saldata e non si cambia).".into());
            }
        }
    }
    if let Some(kb) = m.max_kb.filter(|k| *k > 0) {
        v.push(format!("Massimo dichiarato dalla scheda madre: {:.0} GB", kb as f64 / 1_048_576.0));
    }
    if m.modules.len() == 1 && inv.os.is_laptop != Some(true) {
        v.push("Con un solo modulo la RAM lavora a canale singolo: due moduli uguali in coppia sono di solito più veloci.".into());
    }
    v.push("Prima di comprare, controlla il modello esatto sul sito del produttore: tipo di RAM e velocità devono essere compatibili.".into());
    v
}

pub fn build(health: &HealthReport, inv: &Inventory, session: Option<&Diagnosis>) -> Vec<Solution> {
    let mut o = Out(Vec::new());
    let hyp = |id: &str| session.and_then(|d| d.hypotheses.iter().find(|h| h.id == id && h.status == "supported"));
    let real = |c: &Check| c.class == CheckClass::Real;

    // ── Dischi che si stanno rovinando ──
    let wear: Vec<&Check> = ["hw_disk_health", "hw_smart_predict", "hw_ssd_wear", "hw_disk_errors"].iter().filter_map(|id| flagged(health, id)).collect();
    if !wear.is_empty() {
        let sev = wear.iter().map(|c| sev_of(c)).min_by_key(|s| rank(s)).unwrap_or("warning");
        let d: Vec<String> = wear.iter().flat_map(|c| lines(c)).collect();
        let basis: Vec<&str> = wear.iter().map(|c| c.id.as_str()).collect();
        o.add(
            "backup",
            "subito",
            "Fai subito un backup",
            "Un disco mostra segni di guasto o usura: i dati importanti vanno copiati prima.",
            d.clone(),
            None,
            sev,
            wear.iter().any(|c| real(c)),
            &basis,
        );
        let replace: Vec<&Check> = wear.iter().copied().filter(|c| c.id != "hw_disk_errors").collect();
        if !replace.is_empty() {
            let b: Vec<&str> = replace.iter().map(|c| c.id.as_str()).collect();
            o.add(
                "replace_disk",
                "hardware",
                "Sostituisci il disco segnalato",
                "Un disco che si usura o si guasta non si ripara: va sostituito con uno nuovo.",
                d,
                None,
                sev,
                replace.iter().any(|c| real(c)),
                &b,
            );
        }
    }

    // ── Riavvii improvvisi, schermate blu, errori hardware ──
    if let Some(c) = flagged(health, "hw_crashes") {
        let ev = c.evidence.join(" | ");
        if ev.contains("Kernel-Power") {
            o.add(
                "check_psu",
                "hardware",
                "Fai controllare l'alimentatore",
                "Il PC si è spento senza chiudere Windows: può dipendere dall'alimentatore o da un cavo, ma anche da temperature e driver.",
                lines(c),
                None,
                sev_of(c),
                real(c),
                &["hw_crashes"],
            );
        }
        if ev.contains("reset del driver video") {
            o.add(
                "gpu_driver",
                "subito",
                "Aggiorna il driver video",
                "Windows ha dovuto reimpostare il driver della scheda video.",
                lines(c),
                Some(("#/updates", "Apri Aggiornamenti")),
                sev_of(c),
                real(c),
                &["hw_crashes"],
            );
        }
        if ev.contains("schermate blu") {
            o.add(
                "updates_check",
                "subito",
                "Controlla driver e BIOS",
                "Un driver o un BIOS non aggiornato può causare schermate blu.",
                lines(c),
                Some(("#/updates", "Apri Aggiornamenti")),
                sev_of(c),
                real(c),
                &["hw_crashes"],
            );
        }
    }
    if let Some(c) = flagged(health, "hw_whea") {
        o.add(
            "stock_settings",
            "subito",
            "Togli overclock e profilo XMP",
            "Windows ha registrato errori hardware: un overclock o un profilo RAM instabile è una causa possibile.",
            lines(c),
            None,
            sev_of(c),
            real(c),
            &["hw_whea"],
        );
    }

    // ── Temperature alte ──
    let temp_checks: Vec<&Check> = ["temp_cpu", "temp_gpu", "temp_throttle", "temp_disk"].iter().filter_map(|id| flagged(health, id)).collect();
    let hot_game = hyp("temperatures");
    if !temp_checks.is_empty() || hot_game.is_some() {
        let mut d: Vec<String> = temp_checks.iter().flat_map(|c| lines(c)).collect();
        if let Some(h) = hot_game {
            d.extend(h.evidence.iter().cloned());
        }
        let sev = temp_checks.iter().map(|c| sev_of(c)).min_by_key(|s| rank(s)).unwrap_or("warning");
        let basis: Vec<&str> = temp_checks.iter().map(|c| c.id.as_str()).collect();
        let is_real = hot_game.is_some() || temp_checks.iter().any(|c| real(c));
        o.add(
            "clean_dust",
            "manutenzione",
            "Pulisci polvere e ventole",
            "Le temperature sono alte: la polvere nei dissipatori è una causa frequente e si toglie in pochi minuti.",
            d.clone(),
            Some(("#/maintenance", "Segna quando l'hai fatto")),
            sev,
            is_real,
            &basis,
        );
        let cpu_hot =
            temp_checks.iter().any(|c| c.id == "temp_cpu") || hot_game.map(|h| h.evidence.iter().any(|e| e.to_lowercase().contains("cpu") || e.to_lowercase().contains("processore"))).unwrap_or(false);
        if cpu_hot {
            o.add(
                "repaste",
                "manutenzione",
                "Se resta alta, rifai la pasta termica",
                "Dopo la pulizia, se il processore scalda ancora, la pasta termica può essersi seccata.",
                d,
                Some(("#/maintenance", "Segna quando l'hai fatto")),
                "info",
                false,
                &["temp_cpu"],
            );
        }
    }

    // ── RAM ──
    let ram_full = flagged(health, "perf_ram");
    let ram_game = hyp("ram");
    if ram_full.is_some() || ram_game.is_some() {
        let mut d: Vec<String> = ram_full.map(lines).unwrap_or_default();
        if let Some(h) = ram_game {
            d.extend(h.evidence.iter().cloned());
        }
        let sev = ram_full.map(sev_of).unwrap_or("warning");
        o.add(
            "close_apps",
            "subito",
            "Chiudi i programmi in background",
            "La RAM è quasi piena: chiudere ciò che non usi libera memoria subito.",
            d.clone(),
            Some(("#/optimizer", "Apri Ottimizzazione")),
            sev,
            true,
            &["perf_ram"],
        );
        let mut hd = d;
        hd.extend(ram_details(inv));
        o.add("add_ram", "hardware", "Aggiungi RAM", "La RAM si riempie: con più memoria Windows non deve usare il disco.", hd, None, sev, true, &["perf_ram"]);
    } else if inv.memory.total_bytes > 0 && inv.memory.total_bytes <= 8_800_000_000 {
        o.add("add_ram", "hardware", "Valuta più RAM", "Con 8 GB o meno molti giochi recenti vanno stretti: è un indizio, non una misura.", ram_details(inv), None, "info", false, &[]);
    }

    // ── Disco di sistema ──
    if let Some(c) = find(health, "stor_media").filter(|c| c.status == CheckStatus::Info && c.class == CheckClass::Real) {
        o.add("ssd", "hardware", "Passa a un SSD", "Windows è su un disco meccanico: con un SSD avvio e caricamenti sono molto più veloci.", lines(c), None, "warning", true, &["stor_media"]);
    }
    if let Some(c) = flagged(health, "stor_system") {
        o.add(
            "free_space",
            "subito",
            "Libera spazio sul disco di sistema",
            "Il disco di Windows sta finendo lo spazio: rallenta tutto.",
            lines(c),
            Some(("#/storage", "Apri Archiviazione")),
            sev_of(c),
            real(c),
            &["stor_system"],
        );
    }

    // ── Software ──
    if let Some(c) = flagged(health, "perf_power") {
        o.add(
            "power_plan",
            "subito",
            "Passa a «Bilanciato»",
            "Il piano «Risparmio energia» limita il processore su un PC fisso.",
            lines(c),
            Some(("#/optimizer", "Apri Ottimizzazione")),
            sev_of(c),
            real(c),
            &["perf_power"],
        );
    }
    if let Some(c) = flagged(health, "sw_gpu_driver") {
        let (t, w) = if c.status == CheckStatus::Critical {
            ("Installa il driver video ufficiale", "Windows usa il driver video generico: la grafica va molto più piano.")
        } else {
            ("Controlla il driver video", "Il driver video ha più di un anno e mezzo: potrebbe esisterne uno più recente.")
        };
        o.add("gpu_driver", "subito", t, w, lines(c), Some(("#/updates", "Apri Aggiornamenti")), sev_of(c), real(c), &["sw_gpu_driver"]);
    }
    if let Some(c) = flagged(health, "sw_problem_devices") {
        o.add(
            "device_errors",
            "subito",
            "Sistema i dispositivi con errore",
            "Gestione dispositivi segnala errori: un driver mancante o difettoso.",
            lines(c),
            Some(("#/updates", "Apri Aggiornamenti")),
            sev_of(c),
            real(c),
            &["sw_problem_devices"],
        );
    }
    if let Some(c) = flagged(health, "sw_windows_update") {
        o.add(
            "windows_update",
            "subito",
            "Installa gli aggiornamenti di Windows",
            "Windows non si aggiorna da tempo: mancano correzioni di sicurezza.",
            lines(c),
            Some(("#/updates", "Apri Aggiornamenti")),
            sev_of(c),
            real(c),
            &["sw_windows_update"],
        );
    }
    let reboot = find(health, "sw_reboot").filter(|c| c.status == CheckStatus::Info);
    let uptime = find(health, "perf_uptime").filter(|c| c.status == CheckStatus::Info);
    if reboot.is_some() || uptime.is_some() {
        let d: Vec<String> = reboot.iter().chain(uptime.iter()).flat_map(|c| lines(c)).collect();
        let basis: Vec<&str> = reboot.iter().chain(uptime.iter()).map(|c| c.id.as_str()).collect();
        o.add("reboot", "subito", "Riavvia il PC", "Un riavvio completa gli aggiornamenti e libera memoria.", d, None, "info", reboot.is_some(), &basis);
    }

    // ── Limite della potenza (solo se una partita registrata lo ha misurato) ──
    if let Some(h) = hyp("gpu_limit") {
        o.add(
            "lower_settings",
            "subito",
            "Abbassa le impostazioni del gioco",
            "Nella partita registrata la scheda video era al limite: meno dettagli, più FPS.",
            h.evidence.clone(),
            Some(("#/games", "Apri Giochi")),
            "warning",
            true,
            &[],
        );
        o.add(
            "better_gpu",
            "hardware",
            "Scheda video più potente",
            "Nella partita registrata la scheda video era al limite: per più FPS a dettagli alti serve una scheda di fascia superiore.",
            h.evidence.clone(),
            None,
            "info",
            true,
            &[],
        );
    }
    if let Some(h) = hyp("cpu_limit") {
        o.add(
            "close_apps",
            "subito",
            "Chiudi i programmi in background",
            "Nella partita registrata il processore era al limite: meno programmi aperti lasciano più potenza al gioco.",
            h.evidence.clone(),
            Some(("#/optimizer", "Apri Ottimizzazione")),
            "warning",
            true,
            &[],
        );
        o.add(
            "better_cpu",
            "hardware",
            "Processore più potente",
            "Nella partita registrata il processore era al limite: per più FPS serve un processore migliore (a volte anche una nuova scheda madre).",
            h.evidence.clone(),
            None,
            "info",
            true,
            &[],
        );
    }
    let real_gpus: Vec<_> = inv.gpus.iter().filter(|g| !g.name.to_lowercase().contains("basic display") && !g.name.trim().is_empty()).collect();
    if !real_gpus.is_empty() && real_gpus.iter().all(|g| g.is_integrated == Some(true)) {
        let mut d: Vec<String> = real_gpus.iter().map(|g| g.name.clone()).collect();
        if inv.os.is_laptop == Some(true) {
            d.push("Nei portatili la scheda video di solito non si cambia: la strada è un altro portatile.".into());
        }
        o.add(
            "dedicated_gpu",
            "hardware",
            "Valuta una scheda video dedicata",
            "Il PC usa solo la grafica integrata nel processore: nei giochi 3D recenti di solito è il limite.",
            d,
            None,
            "info",
            false,
            &[],
        );
    }

    let mut v = o.0;
    v.sort_by_key(|s| (rank(&s.severity), kind_rank(&s.kind)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnose::Hypothesis;
    use crate::health::{CategoryScore, HealthConfig};
    use crate::model::{GpuInfo, MemoryInfo, RamModule};

    fn chk(id: &str, status: CheckStatus, class: CheckClass, ev: &[&str]) -> Check {
        Check {
            id: id.into(),
            category: "x".into(),
            title: format!("T-{id}"),
            status,
            class,
            summary: format!("S-{id}"),
            evidence: ev.iter().map(|s| s.to_string()).collect(),
            penalty: 0.0,
            learn_id: None,
            fix_hint: None,
        }
    }
    fn report(checks: Vec<Check>) -> HealthReport {
        HealthReport {
            generated_ms: 0,
            total: Some(80),
            label: "Buono".into(),
            coverage_pct: 100,
            categories: vec![CategoryScore { id: "x".into(), name: "X".into(), weight: 1.0, score: Some(80), checks_available: checks.len(), checks_total: checks.len(), note: None, checks }],
            factors: vec![],
            config: HealthConfig::default(),
            method: String::new(),
        }
    }
    fn ids(v: &[Solution]) -> Vec<&str> {
        v.iter().map(|s| s.id.as_str()).collect()
    }
    fn hyp(id: &str, st: &str, ev: &str) -> Hypothesis {
        Hypothesis { id: id.into(), label: id.into(), status: st.into(), evidence: vec![ev.into()], what_to_do: vec![] }
    }
    fn diag(h: Vec<Hypothesis>) -> Diagnosis {
        Diagnosis { hypotheses: h, verdict: String::new() }
    }
    fn big_inv() -> Inventory {
        Inventory { memory: MemoryInfo { total_bytes: 32 * 1_073_741_824, ..Default::default() }, ..Default::default() }
    }

    #[test]
    fn nothing_without_proof() {
        let h = report(vec![chk("temp_cpu", CheckStatus::Unavailable, CheckClass::Unavailable, &[]), chk("hw_whea", CheckStatus::Ok, CheckClass::Real, &[])]);
        assert!(build(&h, &big_inv(), None).is_empty());
    }

    #[test]
    fn hot_cpu_gives_cleaning_then_paste() {
        let h = report(vec![chk("temp_cpu", CheckStatus::Warning, CheckClass::Real, &["CPU 92 °C"])]);
        let v = build(&h, &big_inv(), None);
        assert_eq!(ids(&v), vec!["clean_dust", "repaste"]);
        assert!(v[0].real && !v[1].real);
        assert_eq!(v[0].kind, "manutenzione");
        assert!(v[0].details.iter().any(|d| d.contains("92")));
    }

    #[test]
    fn hot_gpu_only_does_not_suggest_cpu_paste() {
        let h = report(vec![chk("temp_gpu", CheckStatus::Warning, CheckClass::Real, &["GPU 88 °C"])]);
        assert_eq!(ids(&build(&h, &big_inv(), None)), vec!["clean_dust"]);
    }

    #[test]
    fn failing_disk_gives_backup_first_and_replacement() {
        let h = report(vec![chk("hw_smart_predict", CheckStatus::Critical, CheckClass::Real, &["Disco 0"]), chk("temp_cpu", CheckStatus::Warning, CheckClass::Real, &[])]);
        let v = build(&h, &big_inv(), None);
        assert_eq!(v[0].id, "backup");
        assert_eq!(v[0].severity, "critical");
        assert!(ids(&v).contains(&"replace_disk"));
        // le soluzioni critiche vengono prima di quelle con avviso
        let pos = |id: &str| ids(&v).iter().position(|x| *x == id).unwrap();
        assert!(pos("replace_disk") < pos("clean_dust"));
    }

    #[test]
    fn disk_errors_alone_ask_backup_but_not_replacement() {
        let h = report(vec![chk("hw_disk_errors", CheckStatus::Warning, CheckClass::Possible, &["errori"])]);
        let v = build(&h, &big_inv(), None);
        assert_eq!(ids(&v), vec!["backup"]);
        assert!(!v[0].real);
    }

    #[test]
    fn kernel_power_suggests_psu_check_as_possible() {
        let h = report(vec![chk("hw_crashes", CheckStatus::Warning, CheckClass::Possible, &["3 riavvii imprevisti / perdite di alimentazione (Kernel-Power 41)"])]);
        let v = build(&h, &big_inv(), None);
        assert_eq!(ids(&v), vec!["check_psu"]);
        assert!(!v[0].real);
        assert_eq!(v[0].kind, "hardware");
    }

    #[test]
    fn display_resets_point_to_gpu_driver_not_psu() {
        let h = report(vec![chk("hw_crashes", CheckStatus::Warning, CheckClass::Possible, &["2 reset del driver video (TDR)"])]);
        assert_eq!(ids(&build(&h, &big_inv(), None)), vec!["gpu_driver"]);
    }

    #[test]
    fn full_ram_adds_slots_and_type() {
        let h = report(vec![chk("perf_ram", CheckStatus::Critical, CheckClass::Real, &["RAM 95%"])]);
        let m = |slot: &str| RamModule { slot: slot.into(), capacity: Some(8 * 1_073_741_824), speed: Some(2666), configured: Some(2666), smbios_type: Some(26), ..Default::default() };
        let inv = Inventory { memory: MemoryInfo { total_bytes: 8 * 1_073_741_824, modules: vec![m("A")], slots: Some(2), max_kb: Some(64 * 1_048_576) }, ..Default::default() };
        let v = build(&h, &inv, None);
        assert_eq!(ids(&v), vec!["close_apps", "add_ram"]);
        let d = v.iter().find(|s| s.id == "add_ram").unwrap().details.join("\n");
        assert!(d.contains("DDR4"), "{d}");
        assert!(d.contains("2 in tutto, 1 libero"), "{d}");
        assert!(d.contains("64 GB"), "{d}");
        assert!(d.contains("canale singolo"), "{d}");
    }

    #[test]
    fn no_free_slot_is_stated() {
        let m = RamModule { capacity: Some(4 * 1_073_741_824), smbios_type: Some(24), ..Default::default() };
        let inv = Inventory { memory: MemoryInfo { total_bytes: 8 * 1_073_741_824, modules: vec![m.clone(), m], slots: Some(2), max_kb: None }, ..Default::default() };
        let d = ram_details(&inv).join("\n");
        assert!(d.contains("0 liberi"), "{d}");
        assert!(d.contains("Nessuno slot libero"), "{d}");
        assert!(!d.contains("canale singolo"));
    }

    #[test]
    fn eight_gb_alone_is_only_a_hint() {
        let inv = Inventory { memory: MemoryInfo { total_bytes: 8 * 1_073_741_824, ..Default::default() }, ..Default::default() };
        let v = build(&report(vec![]), &inv, None);
        assert_eq!(ids(&v), vec!["add_ram"]);
        assert!(!v[0].real);
        assert_eq!(v[0].severity, "info");
    }

    #[test]
    fn hdd_system_disk_suggests_ssd() {
        let h = report(vec![chk("stor_media", CheckStatus::Info, CheckClass::Real, &[])]);
        let v = build(&h, &big_inv(), None);
        assert_eq!(ids(&v), vec!["ssd"]);
        assert!(v[0].real);
    }

    #[test]
    fn session_limits_need_a_supported_hypothesis() {
        let h = report(vec![]);
        let d = diag(vec![hyp("gpu_limit", "supported", "GPU 99%"), hyp("cpu_limit", "not_supported", "CPU 40%")]);
        let v = build(&h, &big_inv(), Some(&d));
        assert_eq!(ids(&v), vec!["lower_settings", "better_gpu"]);
        let unknown = diag(vec![hyp("gpu_limit", "unknown", "?")]);
        assert!(build(&h, &big_inv(), Some(&unknown)).is_empty());
    }

    #[test]
    fn hot_game_session_without_sensor_checks_still_proposes_cleaning() {
        let d = diag(vec![hyp("temperatures", "supported", "GPU 91 °C durante la partita")]);
        let v = build(&report(vec![]), &big_inv(), Some(&d));
        assert_eq!(ids(&v), vec!["clean_dust"]);
        assert!(v[0].real);
    }

    #[test]
    fn integrated_only_gpu_is_a_hint_with_laptop_note() {
        let mut inv = big_inv();
        inv.gpus = vec![GpuInfo { name: "Intel UHD Graphics 630".into(), is_integrated: Some(true), ..Default::default() }];
        inv.os.is_laptop = Some(true);
        let v = build(&report(vec![]), &inv, None);
        assert_eq!(ids(&v), vec!["dedicated_gpu"]);
        assert!(!v[0].real);
        assert!(v[0].details.iter().any(|d| d.contains("portatili")));
    }

    #[test]
    fn same_solution_from_two_sources_is_merged() {
        let h = report(vec![
            chk("hw_crashes", CheckStatus::Warning, CheckClass::Possible, &["1 reset del driver video (TDR)"]),
            chk("sw_gpu_driver", CheckStatus::Warning, CheckClass::Possible, &["driver 2023"]),
        ]);
        let v = build(&h, &big_inv(), None);
        assert_eq!(ids(&v), vec!["gpu_driver"]);
        assert_eq!(v[0].basis.len(), 2);
    }

    #[test]
    fn basis_lists_the_checks_used() {
        let h = report(vec![chk("temp_cpu", CheckStatus::Warning, CheckClass::Real, &[]), chk("temp_disk", CheckStatus::Warning, CheckClass::Real, &[])]);
        let v = build(&h, &big_inv(), None);
        let dust = v.iter().find(|s| s.id == "clean_dust").unwrap();
        assert!(dust.basis.contains(&"temp_cpu".to_string()) && dust.basis.contains(&"temp_disk".to_string()));
    }

    #[test]
    fn no_prices_brands_or_fps_promises() {
        let h = report(vec![
            chk("temp_cpu", CheckStatus::Critical, CheckClass::Real, &[]),
            chk("perf_ram", CheckStatus::Critical, CheckClass::Real, &[]),
            chk("stor_media", CheckStatus::Info, CheckClass::Real, &[]),
            chk("hw_smart_predict", CheckStatus::Critical, CheckClass::Real, &[]),
            chk("hw_crashes", CheckStatus::Warning, CheckClass::Possible, &["Kernel-Power 41"]),
        ]);
        let d = diag(vec![hyp("gpu_limit", "supported", "x"), hyp("cpu_limit", "supported", "x")]);
        let v = build(&h, &big_inv(), Some(&d));
        let text = v.iter().map(|s| format!("{} {} {}", s.title, s.why, s.details.join(" "))).collect::<Vec<_>>().join(" ").to_lowercase();
        for bad in ["€", "$", "euro", "dollar", "nvidia", "amd ", "intel", "samsung", "amazon", "+", "fps in più"] {
            assert!(!text.contains(bad), "testo con «{bad}»: {text}");
        }
    }
}
