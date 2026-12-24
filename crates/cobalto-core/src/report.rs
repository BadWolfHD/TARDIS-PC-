//! Rapporto di salute del PC in HTML (pensato per essere salvato come PDF dal browser/WebView:
//! ha un foglio di stile di stampa). Linguaggio per non tecnici; ogni dato mancante è dichiarato.

use crate::drivers::{DriverScan, UpdateScan};
use crate::health::{CheckClass, CheckStatus, HealthReport};
use crate::model::{Device, Inventory};
use crate::stability::StabilityReport;
use serde_json::Value;

pub struct ReportData<'a> {
    pub device: &'a Device,
    pub generated_ms: i64,
    pub tz_offset_min: i64,
    pub inventory: Option<&'a Inventory>,
    pub health: Option<&'a HealthReport>,
    pub stability: Option<&'a StabilityReport>,
    pub drivers: Option<&'a DriverScan>,
    pub updates: Option<&'a UpdateScan>,
    pub optimizations: &'a [Value],
    pub app_version: &'a str,
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// `aaaa-mm-gg hh:mm` dall'epoch in millisecondi, con scarto orario in minuti (come `-getTimezoneOffset()` in JS).
pub fn fmt_ts(ms: i64, offset_min: i64) -> String {
    let secs = ms.div_euclid(1000) + offset_min * 60;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rem / 3600, (rem % 3600) / 60)
}

/// Come `fmt_ts` ma con i secondi: `aaaa-mm-gg hh:mm:ss`.
pub fn fmt_ts_secs(ms: i64, offset_min: i64) -> String {
    let secs = ms.div_euclid(1000) + offset_min * 60;
    format!("{}:{:02}", fmt_ts(ms, offset_min), secs.rem_euclid(60))
}

fn gb(b: u64) -> String {
    format!("{:.1} GB", b as f64 / 1_073_741_824.0)
}

fn badge(st: CheckStatus, class: CheckClass) -> (&'static str, &'static str) {
    match (st, class) {
        (CheckStatus::Unavailable, _) => ("n/d", "na"),
        (CheckStatus::Ok, _) => ("OK", "ok"),
        (CheckStatus::Info, _) => ("Info", "info"),
        (CheckStatus::Warning, CheckClass::Possible) => ("Possibile anomalia", "warn"),
        (CheckStatus::Warning, _) => ("Attenzione", "warn"),
        (CheckStatus::Critical, CheckClass::Possible) => ("Possibile anomalia grave", "crit"),
        (CheckStatus::Critical, _) => ("Problema", "crit"),
    }
}

pub fn build_html(d: &ReportData) -> String {
    let tz = d.tz_offset_min;
    let mut h = String::new();
    h.push_str("<!doctype html><html lang=\"it\"><head><meta charset=\"utf-8\"><title>Rapporto di salute del PC</title><style>");
    h.push_str(STYLE);
    h.push_str("</style></head><body><main>");
    h.push_str(&format!(
        "<header><div class=\"brand\">Cobalto</div><h1>Rapporto di salute del PC</h1><p class=\"meta\">{} · generato il {} · Cobalto {}</p></header>",
        esc(&d.device.name),
        fmt_ts(d.generated_ms, tz),
        esc(d.app_version)
    ));

    // Riepilogo
    h.push_str("<section><h2>In sintesi</h2>");
    match d.health {
        Some(r) => {
            let total = r.total.map(|t| t.to_string()).unwrap_or_else(|| "—".into());
            h.push_str(&format!(
                "<div class=\"score\"><div class=\"num\">{}</div><div><strong>{}</strong><br><span class=\"dim\">su 100 · dati disponibili per il {}% dei criteri</span></div></div>",
                esc(&total),
                esc(&r.label),
                r.coverage_pct
            ));
            if r.factors.is_empty() {
                h.push_str("<p>Nessun fattore ha abbassato il punteggio.</p>");
            } else {
                h.push_str("<p>Che cosa ha influito sul punteggio, dal più pesante:</p><ol>");
                for f in r.factors.iter().take(6) {
                    let (lab, _) = badge(f.status, f.class);
                    h.push_str(&format!("<li><strong>{}</strong> ({}) — {} <span class=\"dim\">−{:.1} punti</span></li>", esc(&f.title), lab, esc(&f.summary), f.points_lost));
                }
                h.push_str("</ol>");
            }
            h.push_str(&format!("<p class=\"dim\">{}</p>", esc(&r.method)));
        }
        None => h.push_str("<p>Il punteggio non è disponibile: non ci sono ancora dati sufficienti.</p>"),
    }
    h.push_str("</section>");

    // Categorie
    if let Some(r) = d.health {
        h.push_str("<section><h2>Dettaglio per categoria</h2>");
        for c in &r.categories {
            h.push_str(&format!("<div class=\"cat\"><h3>{} <span class=\"pill\">{}</span></h3>", esc(&c.name), c.score.map(|s| format!("{s}/100")).unwrap_or_else(|| "nessun dato".into())));
            if let Some(n) = &c.note {
                h.push_str(&format!("<p class=\"dim\">{}</p>", esc(n)));
            }
            h.push_str("<table><tbody>");
            for k in &c.checks {
                let (lab, cls) = badge(k.status, k.class);
                h.push_str(&format!("<tr><td class=\"st {cls}\">{lab}</td><td><strong>{}</strong><br>{}", esc(&k.title), esc(&k.summary)));
                for e in &k.evidence {
                    h.push_str(&format!("<br><span class=\"dim\">• {}</span>", esc(e)));
                }
                if matches!(k.status, CheckStatus::Warning | CheckStatus::Critical) {
                    if let Some(f) = &k.fix_hint {
                        h.push_str(&format!("<br><em>Cosa puoi fare: {}</em>", esc(f)));
                    }
                }
                h.push_str("</td></tr>");
            }
            h.push_str("</tbody></table></div>");
        }
        h.push_str("<p class=\"dim\">«n/d» significa che il dato non è disponibile su questo PC o in questo momento: non è un problema e non ha tolto punti.</p></section>");
    }

    // Hardware
    if let Some(i) = d.inventory {
        h.push_str("<section><h2>Il tuo computer</h2><table class=\"kv\"><tbody>");
        let mut row = |k: &str, v: String| {
            if !v.trim().is_empty() {
                h.push_str(&format!("<tr><th>{}</th><td>{}</td></tr>", esc(k), esc(&v)));
            }
        };
        row("Sistema operativo", format!("{} {} (build {})", i.os.caption, i.os.version, i.os.build));
        row("Processore", format!("{} — {} core, {} thread", i.cpu.name, i.cpu.cores.map(|c| c.to_string()).unwrap_or("?".into()), i.cpu.threads.map(|c| c.to_string()).unwrap_or("?".into())));
        for g in &i.gpus {
            row("Scheda video", format!("{} — driver {}", g.name, g.driver_version));
        }
        row("Memoria RAM", gb(i.memory.total_bytes));
        for dk in &i.disks {
            row("Disco", format!("{} ({}), stato: {}", dk.name, dk.media, if dk.health.is_empty() { "non riportato" } else { &dk.health }));
        }
        row("Scheda madre", format!("{} {}", i.board.manufacturer, i.board.product));
        row("BIOS", format!("{} {}", i.board.bios_vendor, i.board.bios_version));
        row(
            "Alimentatore",
            if d.device.psu_model.is_empty() && d.device.psu_watts.is_none() {
                "Non rilevabile via software (non inserito)".into()
            } else {
                format!("{} {}", d.device.psu_model, d.device.psu_watts.map(|w| format!("{w} W")).unwrap_or_default())
            },
        );
        h.push_str("</tbody></table>");
        if !i.volumes.is_empty() {
            h.push_str("<h3>Spazio sui dischi</h3><table><thead><tr><th>Unità</th><th>Totale</th><th>Libero</th></tr></thead><tbody>");
            for v in i.volumes.iter().filter(|v| v.total_bytes > 0) {
                h.push_str(&format!("<tr><td>{}</td><td>{}</td><td>{} ({:.0}%)</td></tr>", esc(&v.mount), gb(v.total_bytes), gb(v.free_bytes), v.free_pct()));
            }
            h.push_str("</tbody></table>");
        }
        if !i.notes.is_empty() {
            h.push_str("<h3>Dati non raccolti</h3><ul>");
            for n in &i.notes {
                h.push_str(&format!("<li>{}: {}</li>", esc(&n.section), esc(&n.message)));
            }
            h.push_str("</ul>");
        }
        h.push_str("</section>");
    }

    // Stabilità
    if let Some(s) = d.stability {
        h.push_str(&format!("<section><h2>Stabilità (ultimi {} giorni)</h2><ul>", s.days));
        for (label, e) in [
            ("Errori hardware segnalati da Windows", &s.whea),
            ("Schermate blu", &s.bugcheck),
            ("Riavvii imprevisti", &s.kernel_power),
            ("Reset del driver video", &s.display_tdr),
            ("Errori disco", &s.disk),
        ] {
            match e.as_ref().and_then(|x| x.count) {
                Some(n) => h.push_str(&format!("<li>{}: <strong>{n}</strong></li>", esc(label))),
                None => h.push_str(&format!("<li>{}: <span class=\"dim\">non leggibile</span></li>", esc(label))),
            }
        }
        h.push_str("</ul></section>");
    }

    // Driver
    if let Some(dr) = d.drivers {
        h.push_str("<section><h2>Driver</h2>");
        h.push_str(&format!("<p>{} driver installati. Dispositivi con errore reale: {}.</p>", dr.total_drivers, dr.problems.iter().filter(|p| p.is_real_problem).count()));
        for p in dr.problems.iter().filter(|p| p.is_real_problem) {
            h.push_str(&format!("<p>• <strong>{}</strong>: {}</p>", esc(&p.name), esc(&p.explanation)));
        }
        if !dr.sources.is_empty() {
            h.push_str("<p>Dove scaricare i driver in sicurezza (solo siti ufficiali):</p><ul>");
            for s in &dr.sources {
                h.push_str(&format!("<li>{} — {}</li>", esc(&s.label), esc(&s.url)));
            }
            h.push_str("</ul>");
        }
        h.push_str("</section>");
    }
    if let Some(u) = d.updates {
        h.push_str("<section><h2>Aggiornamenti di Windows</h2>");
        match &u.error {
            Some(e) => h.push_str(&format!("<p>Ricerca non riuscita: {}</p>", esc(e))),
            None => h.push_str(&format!("<p>{} aggiornamenti disponibili (verificati da {}).</p>", u.items.len(), esc(&u.verified_by))),
        }
        h.push_str("</section>");
    }

    // Modifiche
    if !d.optimizations.is_empty() {
        h.push_str("<section><h2>Modifiche effettuate da Cobalto</h2><table><thead><tr><th>Quando</th><th>Che cosa</th><th>Esito</th></tr></thead><tbody>");
        for o in d.optimizations.iter().take(30) {
            h.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
                fmt_ts(o["ts"].as_i64().unwrap_or(0), tz),
                esc(o["title"].as_str().unwrap_or("")),
                esc(o["status"].as_str().unwrap_or(""))
            ));
        }
        h.push_str("</tbody></table></section>");
    }

    h.push_str("<section><h2>Come leggere questo rapporto</h2><ul><li>Il punteggio è una sintesi: contano di più i singoli problemi indicati.</li><li>Le temperature sono confrontate con soglie specifiche del modello quando note; altrimenti con valori prudenti dichiarati come tali.</li><li>Un sensore che non c'è non è un problema del PC: viene segnalato come «n/d».</li><li>Cobalto non invia questi dati a nessuno: il rapporto resta su questo computer.</li></ul></section>");
    h.push_str("</main></body></html>");
    h
}

const STYLE: &str = "@page{size:A4;margin:16mm}*{box-sizing:border-box}body{font:13px/1.45 'Segoe UI',system-ui,sans-serif;color:#0c1a3d;background:#fff;margin:0}main{max-width:820px;margin:0 auto;padding:24px}header{border-bottom:3px solid #1d5bff;margin-bottom:16px;padding-bottom:8px}.brand{font-weight:700;letter-spacing:.12em;color:#1d5bff;font-size:12px}h1{margin:2px 0;font-size:24px}h2{margin:22px 0 8px;font-size:17px;color:#0b2a8a;border-bottom:1px solid #d6e0ff;padding-bottom:3px}h3{margin:12px 0 6px;font-size:14px}.meta,.dim{color:#5a6a98}.score{display:flex;gap:16px;align-items:center;margin:8px 0}.num{font-size:44px;font-weight:700;color:#1d5bff;min-width:84px;text-align:center;border:3px solid #1d5bff;border-radius:50%;width:84px;height:84px;line-height:78px}table{border-collapse:collapse;width:100%;margin:6px 0}td,th{border-bottom:1px solid #e3e9ff;padding:5px 8px;text-align:left;vertical-align:top}.kv th{width:30%;color:#3d5088;font-weight:600}.st{white-space:nowrap;font-weight:600;width:1%}.ok{color:#047857}.info{color:#1d4ed8}.warn{color:#b45309}.crit{color:#b91c1c}.na{color:#6c7ba8}.pill{font-size:11px;background:#eaf0ff;border-radius:99px;padding:2px 8px;color:#1d5bff;margin-left:6px}.cat{break-inside:avoid}section{break-inside:avoid-page}";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::{compute, HealthConfig, HealthInputs};
    use crate::monitor::LiveStats;

    #[test]
    fn timestamps_format_with_offset() {
        assert_eq!(fmt_ts(0, 0), "1970-01-01 00:00");
        assert_eq!(fmt_ts(1_766_167_800_000, 60), "2025-12-19 19:10");
        assert_eq!(fmt_ts(951_782_400_000, 0), "2000-02-29 00:00");
    }

    #[test]
    fn report_escapes_html_and_declares_missing_data() {
        let dev = Device { id: "1".into(), name: "<script>alert(1)</script>".into(), ..Default::default() };
        let inv = Inventory { is_windows: true, ..Default::default() };
        let stats = LiveStats::default();
        let hr = compute(&HealthInputs { inv: &inv, stats: &stats, latest: None, stability: None, drivers: None, updates: None, disk_temps: &[], now_ms: 1_000_000_000_000 }, &HealthConfig::default());
        let html = build_html(&ReportData {
            device: &dev,
            generated_ms: 1_000_000_000_000,
            tz_offset_min: 0,
            inventory: Some(&inv),
            health: Some(&hr),
            stability: None,
            drivers: None,
            updates: None,
            optimizations: &[],
            app_version: "0.1.0",
        });
        assert!(!html.contains("<script>alert"), "il nome del PC non deve poter iniettare HTML");
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("n/d"));
        assert!(html.contains("non è un problema"));
        assert!(html.contains("Non rilevabile via software"), "l'alimentatore non inserito è dichiarato, non inventato");
    }
}
