//! Impostazioni consigliate per un gioco, calcolate sul PC analizzato e scritte nei file del gioco.
//!
//! Principi (nessuno è negoziabile):
//! * le regole sono poche, prudenti e mostrate all'utente con il loro «perché»; nessuna promessa di FPS e nessuna
//!   tabella di punteggi per modello di scheda: la fascia di qualità si stima dalla memoria video, dal numero di
//!   thread della CPU e dalla risoluzione dello schermo, e lo si dice;
//! * si scrivono SOLO file di formato riconosciuto (Unreal `GameUserSettings.ini`, League of Legends `game.cfg`,
//!   Counter-Strike 2 `cs2_video.txt`) e SOLO chiavi che esistono già nel file: non si inventano chiavi;
//! * per qualunque altro gioco si produce una scheda di valori da impostare a mano, senza toccare nulla;
//! * prima di scrivere si salva il contenuto originale (backup), si scrive in modo atomico, si rilegge il file e si
//!   controlla che siano cambiate esclusivamente le righe previste; se qualcosa non torna si rimette l'originale;
//! * mai con il gioco in esecuzione (lo controlla chi chiama), mai su file di sola lettura, mai su collegamenti.

use crate::deepclean::GameProfile;
use crate::model::Inventory;
use crate::tuning::DisplayInfo;
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Component, Path, PathBuf};

// ───────────────────────────── Obiettivo e profilo del PC ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    /// Più fluidità e meno ritardo: qualità grafica più bassa dove pesa di più.
    Fluidity,
    Balanced,
    /// Più qualità: usa tutta la fascia stimata.
    Quality,
}

impl Goal {
    pub fn parse(s: &str) -> Option<Goal> {
        match s {
            "fluidity" => Some(Goal::Fluidity),
            "balanced" => Some(Goal::Balanced),
            "quality" => Some(Goal::Quality),
            _ => None,
        }
    }
}

/// Caratteristiche del PC che servono alle regole. Tutto ciò che non è stato letto resta `None`/0 e le regole
/// scelgono il lato prudente dichiarandolo.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TunePc"))]
pub struct Pc {
    pub gpu_name: String,
    pub gpu_vendor: String,
    pub vram_gb: Option<f64>,
    pub integrated: bool,
    pub gpu_count: usize,
    pub cpu_threads: Option<u64>,
    pub ram_gb: Option<f64>,
    pub laptop: Option<bool>,
    pub width: u32,
    pub height: u32,
    /// Frequenza massima supportata alla risoluzione corrente (se nota), altrimenti quella attuale.
    pub hz: u32,
    pub hz_current: u32,
    pub display_name: String,
    pub display_device: String,
}

/// Sceglie la scheda video principale (la dedicata con più memoria) e lo schermo indicato (o il primo).
pub fn pc_from(inv: &Inventory, displays: &[DisplayInfo], display_device: Option<&str>) -> Pc {
    let mut pc = Pc { gpu_count: inv.gpus.len(), cpu_threads: inv.cpu.threads, laptop: inv.os.is_laptop, ..Default::default() };
    let best = inv.gpus.iter().max_by_key(|g| (g.is_integrated != Some(true), g.vram_bytes.unwrap_or(0))).or_else(|| inv.gpus.first());
    if let Some(g) = best {
        pc.gpu_name = g.name.clone();
        pc.gpu_vendor = g.vendor.clone();
        pc.integrated = g.is_integrated == Some(true);
        pc.vram_gb = g.vram_bytes.filter(|b| *b > 0).map(|b| b as f64 / 1_073_741_824.0);
        pc.width = g.h_res.unwrap_or(0) as u32;
        pc.height = g.v_res.unwrap_or(0) as u32;
        pc.hz_current = g.refresh_hz.unwrap_or(0) as u32;
        pc.hz = pc.hz_current;
    }
    if inv.memory.total_bytes > 0 {
        pc.ram_gb = Some(inv.memory.total_bytes as f64 / 1_073_741_824.0);
    }
    let d = display_device.and_then(|dev| displays.iter().find(|d| d.device == dev)).or_else(|| displays.first());
    if let Some(d) = d {
        pc.width = d.w;
        pc.height = d.h;
        pc.hz_current = d.hz;
        pc.hz = d.rates.iter().copied().max().unwrap_or(d.hz).max(d.hz);
        pc.display_name = d.name.clone();
        pc.display_device = d.device.clone();
    }
    pc
}

pub fn level_name(l: u8) -> &'static str {
    match l {
        0 => "Basso",
        1 => "Medio",
        2 => "Alto",
        _ => "Molto alto",
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Reason {
    pub topic: String,
    pub text: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Targets {
    pub width: u32,
    pub height: u32,
    pub fps_cap: u32,
    pub vsync: bool,
    /// Livelli 0 = basso … 3 = molto alto.
    pub gpu_level: u8,
    pub cpu_level: u8,
    pub tex_level: u8,
    pub reasons: Vec<Reason>,
}

/// Le regole. Volutamente semplici, leggibili e senza numeri magici nascosti.
pub fn recommend(pc: &Pc, goal: Goal) -> Targets {
    let mut reasons = Vec::new();
    let mut why = |topic: &str, text: String| reasons.push(Reason { topic: topic.into(), text });

    // Fascia di partenza dalla memoria video (stima grezza: la memoria non misura la potenza della scheda).
    let (vram_lvl, vram_txt) = if pc.integrated {
        (0u8, "Scheda video integrata: fascia più bassa.".to_string())
    } else {
        match pc.vram_gb {
            None => (1, "Memoria video non rilevata: parto dalla fascia media.".to_string()),
            Some(v) if v < 3.5 => (0, format!("{v:.0} GB di memoria video: fascia bassa.")),
            Some(v) if v < 5.5 => (1, format!("{v:.0} GB di memoria video: fascia media.")),
            Some(v) if v < 10.0 => (2, format!("{v:.0} GB di memoria video: fascia alta.")),
            Some(v) => (3, format!("{v:.0} GB di memoria video: fascia molto alta.")),
        }
    };
    let px = pc.width as u64 * pc.height as u64;
    let res_pen = u8::from(px > 6_000_000);
    let base = vram_lvl.saturating_sub(res_pen);
    let mut gpu_txt = format!("{vram_txt} È una stima prudente, non una misura delle prestazioni reali della scheda.");
    if res_pen == 1 {
        gpu_txt.push_str(" A 4K o più abbasso di un livello gli effetti che pesano sulla GPU.");
    }
    let gpu_level = match goal {
        Goal::Fluidity => base.min(2).saturating_sub(1),
        Goal::Balanced => base.min(2),
        Goal::Quality => base,
    };
    why(
        "Qualità grafica",
        format!(
            "{gpu_txt} Obiettivo «{}»: ombre, effetti e post-elaborazione a «{}».",
            match goal {
                Goal::Fluidity => "più fluidità",
                Goal::Balanced => "bilanciato",
                Goal::Quality => "più qualità",
            },
            level_name(gpu_level)
        ),
    );

    // Le texture pesano sulla memoria video, non sugli FPS: seguono la memoria, non l'obiettivo.
    let tex_level = vram_lvl;
    why("Texture", format!("Le texture occupano memoria video più che potenza di calcolo: seguono la fascia della memoria («{}»), indipendentemente dall'obiettivo.", level_name(tex_level)));

    let (cpu_cap, cpu_txt) = match pc.cpu_threads {
        None => (2u8, "Thread della CPU non rilevati: limito a «Alto».".to_string()),
        Some(t) if t < 6 => (1, format!("La CPU ha {t} thread: distanza di visuale, vegetazione e simulazioni al massimo «Medio».")),
        Some(t) if t < 8 => (2, format!("La CPU ha {t} thread: distanza di visuale e vegetazione al massimo «Alto».")),
        Some(t) => (3, format!("La CPU ha {t} thread: nessun limite aggiuntivo per le voci che pesano sulla CPU.")),
    };
    let cpu_level = gpu_level.min(cpu_cap);
    why("Voci che pesano sulla CPU", format!("{cpu_txt} Livello scelto: «{}».", level_name(cpu_level)));

    if pc.width > 0 && pc.height > 0 {
        why(
            "Risoluzione",
            format!("Risoluzione nativa dello schermo ({}×{}): una risoluzione diversa da quella del pannello costringe a un ridimensionamento che sfoca l'immagine.", pc.width, pc.height),
        );
    }
    let fps_cap = pc.hz;
    if fps_cap > 0 {
        let mut t = format!("Limite di FPS pari alla frequenza dello schermo ({} Hz): oltre quel valore lo schermo non può mostrare più immagini e la scheda scalda inutilmente.", fps_cap);
        if pc.hz > pc.hz_current && pc.hz_current > 0 {
            t.push_str(&format!(" Attenzione: Windows usa ora {} Hz ma lo schermo supporta {} Hz; per sfruttarli va impostato in Impostazioni di Windows.", pc.hz_current, pc.hz));
        }
        why("Limite FPS", t);
    }
    let vsync = goal == Goal::Quality;
    why(
        "VSync",
        if vsync {
            "Attivata per evitare gli strappi dell'immagine; aggiunge un po' di ritardo ai comandi.".to_string()
        } else {
            "Disattivata per ridurre il ritardo ai comandi; con il limite di FPS al valore dello schermo gli strappi sono limitati ma possibili. Se li noti, attivala.".to_string()
        },
    );
    why("Modalità finestra", "Finestra senza bordi: risoluzione nativa, passaggio rapido tra applicazioni, nessun cambio di modalità video.".to_string());
    Targets { width: pc.width, height: pc.height, fps_cap, vsync, gpu_level, cpu_level, tex_level, reasons }
}

// ───────────────────────────── Modello del piano ─────────────────────────────

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TuneChange"))]
pub struct Change {
    pub id: String,
    pub key: String,
    pub label: String,
    pub current: Option<String>,
    pub recommended: String,
    pub reason: String,
    pub selected: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TuneFile"))]
pub struct FilePlan {
    pub id: String,
    /// "unreal" | "lol" | "cs2"
    pub adapter: String,
    pub adapter_label: String,
    pub path: String,
    pub changes: Vec<Change>,
    /// Voci già al valore consigliato.
    pub unchanged: usize,
    pub notes: Vec<String>,
    /// Se non si può scrivere, il motivo (il file resta solo in lettura).
    pub blocked: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TuneManual"))]
pub struct ManualItem {
    pub label: String,
    pub value: String,
    pub why: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct GamePlan {
    pub files: Vec<FilePlan>,
    pub manual: Vec<ManualItem>,
    pub notes: Vec<String>,
}

/// Dove cercare i file di configurazione personali dell'utente.
#[derive(Clone, Debug, Default)]
pub struct Locations {
    pub local_app_data: Option<PathBuf>,
    /// Cartelle che contengono `steamapps` (la principale contiene anche `userdata`).
    pub steam_roots: Vec<PathBuf>,
}

// ───────────────────────────── Codifica del testo ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enc {
    Utf8,
    Utf8Bom,
    Utf16LeBom,
}

impl Enc {
    pub fn as_str(self) -> &'static str {
        match self {
            Enc::Utf8 => "utf8",
            Enc::Utf8Bom => "utf8bom",
            Enc::Utf16LeBom => "utf16le",
        }
    }
    pub fn parse(s: &str) -> Option<Enc> {
        match s {
            "utf8" => Some(Enc::Utf8),
            "utf8bom" => Some(Enc::Utf8Bom),
            "utf16le" => Some(Enc::Utf16LeBom),
            _ => None,
        }
    }
}

pub fn decode(bytes: &[u8]) -> Result<(String, Enc)> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return Ok((String::from_utf8(rest.to_vec()).map_err(|_| anyhow!("Il file non è testo UTF-8 valido."))?, Enc::Utf8Bom));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        if rest.len() % 2 != 0 {
            bail!("Il file UTF-16 è troncato.");
        }
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return Ok((String::from_utf16(&units).map_err(|_| anyhow!("Il file UTF-16 non è valido."))?, Enc::Utf16LeBom));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        bail!("Codifica UTF-16 big-endian non supportata: il file non viene toccato.");
    }
    Ok((String::from_utf8(bytes.to_vec()).map_err(|_| anyhow!("Il file non è testo UTF-8 valido."))?, Enc::Utf8))
}

pub fn encode(text: &str, enc: Enc) -> Vec<u8> {
    match enc {
        Enc::Utf8 => text.as_bytes().to_vec(),
        Enc::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
        Enc::Utf16LeBom => {
            let mut v = vec![0xFF, 0xFE];
            for u in text.encode_utf16() {
                v.extend_from_slice(&u.to_le_bytes());
            }
            v
        }
    }
}

// ───────────────────────────── Modifica di righe INI e KeyValues ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// `Chiave=Valore` sotto `[Sezione]`.
    Ini,
    /// `"chiave"  "valore"` (formato KeyValues di Valve).
    KeyValues,
}

fn split_lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

fn body(line: &str) -> &str {
    line.trim_end_matches(['\r', '\n'])
}

/// `Some(nome)` se la riga è un'intestazione di sezione `[nome]`.
fn section_of(line: &str) -> Option<&str> {
    let t = body(line).trim();
    t.strip_prefix('[').and_then(|r| r.strip_suffix(']'))
}

/// Posizione (indice di riga, valore corrente) di una chiave INI. `section = None` cerca in qualunque sezione.
fn ini_find(lines: &[&str], section: Option<&str>, key: &str) -> Option<(usize, String)> {
    let mut cur: Option<&str> = None;
    for (i, l) in lines.iter().enumerate() {
        if let Some(s) = section_of(l) {
            cur = Some(s);
            continue;
        }
        if let Some(want) = section {
            if !cur.map(|c| c.eq_ignore_ascii_case(want)).unwrap_or(false) {
                continue;
            }
        }
        let b = body(l);
        let t = b.trim_start();
        if t.starts_with(';') || t.starts_with('#') || t.starts_with("//") {
            continue;
        }
        if let Some(eq) = b.find('=') {
            if b[..eq].trim().eq_ignore_ascii_case(key) {
                return Some((i, b[eq + 1..].trim().to_string()));
            }
        }
    }
    None
}

/// Per una riga KeyValues restituisce (inizio, fine) del contenuto del valore tra virgolette.
fn kv_value_span(b: &str, key: &str) -> Option<(usize, usize, String)> {
    let first = b.find('"')?;
    let kend = first + 1 + b[first + 1..].find('"')?;
    if !b[first + 1..kend].eq_ignore_ascii_case(key) {
        return None;
    }
    let rest = &b[kend + 1..];
    let vs = kend + 1 + rest.find('"')?;
    let ve = vs + 1 + b[vs + 1..].find('"')?;
    Some((vs + 1, ve, b[vs + 1..ve].to_string()))
}

fn kv_find(lines: &[&str], key: &str) -> Option<(usize, String)> {
    for (i, l) in lines.iter().enumerate() {
        let b = body(l);
        if b.trim_start().starts_with("//") {
            continue;
        }
        if let Some((_, _, v)) = kv_value_span(b, key) {
            return Some((i, v));
        }
    }
    None
}

/// Valore corrente di una chiave (se esiste).
pub fn get_value(text: &str, style: Style, section: Option<&str>, key: &str) -> Option<String> {
    let lines = split_lines(text);
    match style {
        Style::Ini => ini_find(&lines, section, key).map(|x| x.1),
        Style::KeyValues => kv_find(&lines, key).map(|x| x.1),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub section: Option<String>,
    pub key: String,
    pub value: String,
}

/// Applica le modifiche cambiando soltanto il valore della riga di ogni chiave (spazi, commenti, ordine e
/// terminatori di riga restano identici). Una chiave che non esiste è un errore: non si inventano righe.
pub fn apply_edits(text: &str, style: Style, edits: &[Edit]) -> Result<String> {
    let mut owned: Vec<String> = split_lines(text).iter().map(|s| s.to_string()).collect();
    for e in edits {
        let refs: Vec<&str> = owned.iter().map(|s| s.as_str()).collect();
        let (idx, _) = match style {
            Style::Ini => ini_find(&refs, e.section.as_deref(), &e.key),
            Style::KeyValues => kv_find(&refs, &e.key),
        }
        .ok_or_else(|| anyhow!("La chiave «{}» non è nel file.", e.key))?;
        let line = owned[idx].clone();
        let ending = &line[body(&line).len()..];
        let b = body(&line);
        let new_body = match style {
            Style::Ini => {
                let eq = b.find('=').unwrap_or(0);
                let after = &b[eq + 1..];
                let lead = &after[..after.len() - after.trim_start().len()];
                format!("{}{}{}", &b[..eq + 1], lead, e.value)
            }
            Style::KeyValues => {
                let (s, en, _) = kv_value_span(b, &e.key).ok_or_else(|| anyhow!("Riga non valida per «{}».", e.key))?;
                format!("{}{}{}", &b[..s], e.value, &b[en..])
            }
        };
        owned[idx] = format!("{new_body}{ending}");
    }
    Ok(owned.concat())
}

/// Controlla che tra `before` e `after` differiscano esattamente le righe previste e nient'altro.
pub fn only_expected_lines_changed(before: &str, after: &str, style: Style, edits: &[Edit]) -> Result<()> {
    let a = split_lines(before);
    let b = split_lines(after);
    if a.len() != b.len() {
        bail!("Il numero di righe è cambiato.");
    }
    let mut expected_idx = Vec::new();
    for e in edits {
        let idx = match style {
            Style::Ini => ini_find(&a, e.section.as_deref(), &e.key),
            Style::KeyValues => kv_find(&a, &e.key),
        }
        .ok_or_else(|| anyhow!("La chiave «{}» non era nel file.", e.key))?
        .0;
        expected_idx.push((idx, e));
    }
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        if x != y && !expected_idx.iter().any(|(j, _)| *j == i) {
            bail!("È cambiata una riga non prevista (riga {}).", i + 1);
        }
    }
    for (idx, e) in expected_idx {
        let now = match style {
            Style::Ini => ini_find(&b, e.section.as_deref(), &e.key),
            Style::KeyValues => kv_find(&b, &e.key),
        };
        if now.map(|n| n.1) != Some(e.value.clone()) {
            bail!("Il valore di «{}» (riga {}) non è quello atteso.", e.key, idx + 1);
        }
    }
    Ok(())
}

// ───────────────────────────── Riconoscimento dei giochi e dei file ─────────────────────────────

fn alnum(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// Nome «ripulito» per confrontare cartelle e giochi: senza i suffissi tipici dei file Unreal.
fn core_name(s: &str) -> String {
    let mut a = alnum(s.trim_end_matches(".exe").trim_end_matches(".EXE"));
    for junk in ["win64", "shipping", "client", "game", "launcher"] {
        a = a.replace(junk, "");
    }
    a
}

fn game_tokens(g: &GameProfile) -> Vec<String> {
    let mut t = vec![core_name(&g.name)];
    if let Some(n) = g.install_dir.file_name() {
        t.push(core_name(&n.to_string_lossy()));
    }
    for p in &g.process_names {
        t.push(core_name(p));
    }
    t.retain(|x| x.chars().count() >= 4);
    t.sort();
    t.dedup();
    t
}

fn short_hash(s: &str) -> String {
    let d = Sha256::digest(s.to_lowercase().as_bytes());
    d.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

fn is_plain_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).map(|m| m.is_dir() && !m.file_type().is_symlink()).unwrap_or(false)
}

fn is_plain_file(p: &Path) -> bool {
    fs::symlink_metadata(p).map(|m| m.is_file() && !m.file_type().is_symlink()).unwrap_or(false)
}

fn find_files_named(root: &Path, name: &str, max_depth: usize, cap: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let Ok(m) = fs::symlink_metadata(&p) else { continue };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                if depth + 1 < max_depth {
                    stack.push((p, depth + 1));
                }
            } else if m.is_file() && e.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
                out.push(p);
                if out.len() >= cap {
                    return out;
                }
            }
        }
    }
    out.sort();
    out
}

const UE_HEADER: &str = "[/Script/Engine.GameUserSettings]";

/// File `GameUserSettings.ini` di un gioco basato su Unreal Engine, sotto `%LOCALAPPDATA%\<Gioco>\Saved\Config`.
/// Il confronto tra nome del gioco e cartella è per uguaglianza: nel dubbio non si sceglie nulla.
pub fn unreal_files(loc: &Locations, g: &GameProfile) -> Vec<PathBuf> {
    let Some(local) = &loc.local_app_data else { return vec![] };
    let tokens = game_tokens(g);
    let Ok(rd) = fs::read_dir(local) else { return vec![] };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if !is_plain_dir(&p) {
            continue;
        }
        let name = core_name(&e.file_name().to_string_lossy());
        if name.chars().count() < 4 || !tokens.contains(&name) {
            continue;
        }
        let cfg = p.join("Saved").join("Config");
        if !is_plain_dir(&cfg) {
            continue;
        }
        for f in find_files_named(&cfg, "GameUserSettings.ini", 3, 6) {
            let ok = fs::read(&f).ok().and_then(|b| decode(&b).ok()).map(|(t, _)| t.to_lowercase().contains(&UE_HEADER.to_lowercase())).unwrap_or(false);
            if ok {
                out.push(f);
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn lol_file(g: &GameProfile) -> Option<PathBuf> {
    if g.launcher != "riot" || !g.name.eq_ignore_ascii_case("League of Legends") {
        return None;
    }
    let f = g.install_dir.join("Config").join("game.cfg");
    is_plain_file(&f).then_some(f)
}

pub fn cs2_files(loc: &Locations, g: &GameProfile) -> Vec<PathBuf> {
    if g.app_id.as_deref() != Some("730") {
        return vec![];
    }
    let mut out = Vec::new();
    for root in &loc.steam_roots {
        let ud = root.join("userdata");
        let Ok(rd) = fs::read_dir(&ud) else { continue };
        let mut accounts: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| is_plain_dir(p)).collect();
        accounts.sort();
        for a in accounts {
            let f = a.join("730").join("local").join("cfg").join("cs2_video.txt");
            if is_plain_file(&f) {
                out.push(f);
            }
        }
    }
    out.truncate(4);
    out
}

// ───────────────────────────── Costruzione del piano ─────────────────────────────

struct Want {
    section: Option<&'static str>,
    key: String,
    label: String,
    value: String,
    reason: String,
}

fn want(section: Option<&'static str>, key: &str, label: &str, value: String, reason: &str) -> Want {
    Want { section, key: key.into(), label: label.into(), value, reason: reason.into() }
}

fn same_bool_case(current: &str, on: bool) -> String {
    match current {
        c if c.eq_ignore_ascii_case("true") || c.eq_ignore_ascii_case("false") => {
            let upper = c.chars().next().map(|x| x.is_uppercase()).unwrap_or(true);
            match (on, upper) {
                (true, true) => "True".into(),
                (true, false) => "true".into(),
                (false, true) => "False".into(),
                (false, false) => "false".into(),
            }
        }
        _ => (if on { "1" } else { "0" }).into(),
    }
}

fn num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok()
}

fn same_value(a: &str, b: &str) -> bool {
    match (num(a), num(b)) {
        (Some(x), Some(y)) => (x - y).abs() < 0.0005,
        _ => a.eq_ignore_ascii_case(b),
    }
}

fn unreal_wants(t: &Targets, text: &str) -> Vec<Want> {
    let s = Some("/Script/Engine.GameUserSettings");
    let mut v = Vec::new();
    if t.width > 0 && t.height > 0 {
        let r = "Risoluzione nativa dello schermo.";
        for (k, val) in [("ResolutionSizeX", t.width), ("LastUserConfirmedResolutionSizeX", t.width)] {
            v.push(want(s, k, "Larghezza", val.to_string(), r));
        }
        for (k, val) in [("ResolutionSizeY", t.height), ("LastUserConfirmedResolutionSizeY", t.height)] {
            v.push(want(s, k, "Altezza", val.to_string(), r));
        }
    }
    let m = "Finestra senza bordi (1 = schermo intero in finestra).";
    for k in ["FullscreenMode", "LastConfirmedFullscreenMode", "PreferredFullscreenMode"] {
        v.push(want(s, k, "Modalità finestra", "1".into(), m));
    }
    let cur_vs = get_value(text, Style::Ini, s, "bUseVSync").unwrap_or_default();
    v.push(want(s, "bUseVSync", "VSync", same_bool_case(&cur_vs, t.vsync), if t.vsync { "Evita gli strappi dell'immagine." } else { "Meno ritardo ai comandi." }));
    if t.fps_cap > 0 {
        v.push(want(s, "FrameRateLimit", "Limite FPS", format!("{}.000000", t.fps_cap), "Pari alla frequenza dello schermo."));
    }
    let g = "Dipende dalla memoria video e dall'obiettivo scelto.";
    let c = "Dipende dai thread della CPU e dall'obiettivo scelto.";
    let x = "Dipende dalla memoria video (le texture occupano memoria, non potenza).";
    let sg = Some("ScalabilityGroups");
    for (k, label, lvl, why) in [
        ("sg.ShadowQuality", "Ombre", t.gpu_level, g),
        ("sg.EffectsQuality", "Effetti", t.gpu_level, g),
        ("sg.PostProcessQuality", "Post-elaborazione", t.gpu_level, g),
        ("sg.AntiAliasingQuality", "Anti-aliasing", t.gpu_level, g),
        ("sg.ShadingQuality", "Ombreggiatura", t.gpu_level, g),
        ("sg.GlobalIlluminationQuality", "Illuminazione globale", t.gpu_level, g),
        ("sg.ReflectionQuality", "Riflessi", t.gpu_level, g),
        ("sg.ViewDistanceQuality", "Distanza di visuale", t.cpu_level, c),
        ("sg.FoliageQuality", "Vegetazione", t.cpu_level, c),
        ("sg.LandscapeQuality", "Paesaggio", t.cpu_level, c),
        ("sg.TextureQuality", "Texture", t.tex_level, x),
    ] {
        v.push(want(sg, k, label, lvl.to_string(), why));
    }
    v
}

fn lol_wants(t: &Targets, text: &str) -> Vec<Want> {
    let mut v = Vec::new();
    if t.width > 0 && t.height > 0 {
        v.push(want(None, "Width", "Larghezza", t.width.to_string(), "Risoluzione nativa dello schermo."));
        v.push(want(None, "Height", "Altezza", t.height.to_string(), "Risoluzione nativa dello schermo."));
    }
    v.push(want(None, "WindowMode", "Modalità finestra", "2".into(), "Finestra senza bordi (2)."));
    let cur = get_value(text, Style::Ini, None, "VSync").unwrap_or_default();
    v.push(want(None, "VSync", "VSync", same_bool_case(&cur, t.vsync), if t.vsync { "Evita gli strappi dell'immagine." } else { "Meno ritardo ai comandi." }));
    v
}

fn cs2_wants(t: &Targets, text: &str) -> Vec<Want> {
    let mut v = Vec::new();
    if t.width > 0 && t.height > 0 {
        v.push(want(None, "setting.defaultres", "Larghezza", t.width.to_string(), "Risoluzione nativa dello schermo."));
        v.push(want(None, "setting.defaultresheight", "Altezza", t.height.to_string(), "Risoluzione nativa dello schermo."));
    }
    // La frequenza si cambia solo se quella salvata è chiaramente più bassa: il gioco la confronta con le modalità dello schermo.
    if t.fps_cap > 0 {
        let num_ = get_value(text, Style::KeyValues, None, "setting.refreshrate_numerator").and_then(|s| num(&s));
        let den = get_value(text, Style::KeyValues, None, "setting.refreshrate_denominator").and_then(|s| num(&s)).filter(|d| *d > 0.0);
        if let (Some(n), Some(d)) = (num_, den) {
            if n / d + 1.0 < t.fps_cap as f64 {
                v.push(want(
                    None,
                    "setting.refreshrate_numerator",
                    "Frequenza (numeratore)",
                    (t.fps_cap as u64 * 1000).to_string(),
                    "Frequenza dello schermo (il gioco la fa corrispondere a una modalità supportata).",
                ));
                v.push(want(None, "setting.refreshrate_denominator", "Frequenza (denominatore)", "1000".into(), "Frequenza dello schermo."));
            }
        }
    }
    v.push(want(None, "setting.mat_vsync", "VSync", (if t.vsync { "1" } else { "0" }).into(), if t.vsync { "Evita gli strappi dell'immagine." } else { "Meno ritardo ai comandi." }));
    v
}

fn build_file_plan(adapter: &str, label: &str, path: &Path, style: Style, wants: impl Fn(&str) -> Vec<Want>, notes: Vec<String>) -> FilePlan {
    let pid = short_hash(&path.to_string_lossy());
    let mut fp = FilePlan { id: pid.clone(), adapter: adapter.into(), adapter_label: label.into(), path: path.to_string_lossy().to_string(), changes: vec![], unchanged: 0, notes, blocked: None };
    let read = fs::metadata(path)
        .map_err(|e| e.to_string())
        .and_then(|m| if m.permissions().readonly() { Err("il file è di sola lettura: Cobalto non cambia gli attributi dei file".to_string()) } else { Ok(m) })
        .and_then(|m| if m.len() > 1_000_000 { Err("il file è troppo grande per essere un file di impostazioni".to_string()) } else { Ok(()) })
        .and_then(|_| fs::read(path).map_err(|e| e.to_string()))
        .and_then(|b| decode(&b).map_err(|e| e.to_string()));
    let text = match read {
        Ok((t, _)) => t,
        Err(e) => {
            fp.blocked = Some(format!("Non posso modificarlo: {e}."));
            return fp;
        }
    };
    let mut missing = 0usize;
    for w in wants(&text) {
        match get_value(&text, style, w.section, &w.key) {
            None => missing += 1,
            Some(cur) if same_value(&cur, &w.value) => fp.unchanged += 1,
            Some(cur) => fp.changes.push(Change { id: format!("{pid}:{}", w.key), key: w.key.clone(), label: w.label, current: Some(cur), recommended: w.value, reason: w.reason, selected: true }),
        }
    }
    if missing > 0 {
        fp.notes.push(format!("{missing} impostazioni previste non sono presenti in questo file e non vengono create: il gioco le usa solo se le trova già scritte."));
    }
    fp
}

/// Valori da impostare a mano, per tutti i giochi (anche quelli di cui Cobalto scrive i file).
pub fn manual_sheet(pc: &Pc, t: &Targets) -> Vec<ManualItem> {
    let mut v = Vec::new();
    let it = |l: &str, val: String, why: &str| ManualItem { label: l.into(), value: val, why: why.into() };
    if t.width > 0 {
        v.push(it("Risoluzione", format!("{}×{}", t.width, t.height), "Quella nativa dello schermo."));
    }
    v.push(it("Modalità finestra", "Finestra senza bordi".into(), "Passaggio rapido tra applicazioni, nessun cambio di modalità video."));
    if t.fps_cap > 0 {
        v.push(it("Limite FPS", format!("{} FPS", t.fps_cap), "Pari alla frequenza dello schermo."));
    }
    v.push(it("VSync", if t.vsync { "Attivata" } else { "Disattivata" }.into(), if t.vsync { "Evita gli strappi dell'immagine." } else { "Meno ritardo ai comandi; se vedi strappi, attivala." }));
    v.push(it("Qualità delle texture", level_name(t.tex_level).into(), "Segue la memoria video."));
    v.push(it("Ombre, effetti, post-elaborazione, anti-aliasing", level_name(t.gpu_level).into(), "Sono le voci che pesano di più sulla scheda video."));
    v.push(it("Distanza di visuale, vegetazione, densità della folla", level_name(t.cpu_level).into(), "Sono le voci che pesano di più sulla CPU."));
    if !pc.integrated && pc.gpu_count > 0 {
        v.push(it(
            "Ridimensionamento intelligente (DLSS, FSR, XeSS)",
            "Prova se il gioco lo offre".into(),
            "Dipende dal gioco e dalla scheda: non è una regola, è un'opzione da provare e valutare a occhio.",
        ));
    }
    v
}

pub fn plan(g: &GameProfile, loc: &Locations, pc: &Pc, t: &Targets) -> GamePlan {
    let mut p = GamePlan::default();
    let riot_note = "Riot può ripristinare alcune impostazioni dal proprio server all'accesso: se al prossimo avvio tornano com'erano, è normale e va cambiato dentro il gioco.".to_string();
    for f in unreal_files(loc, g) {
        let mut notes = vec!["Il gioco può riscrivere questo file quando lo chiudi: modifica da gioco chiuso (Cobalto lo controlla).".to_string()];
        if g.launcher == "riot" {
            notes.push(riot_note.clone());
        }
        p.files.push(build_file_plan("unreal", "Unreal Engine · GameUserSettings.ini", &f, Style::Ini, |txt| unreal_wants(t, txt), notes));
    }
    if let Some(f) = lol_file(g) {
        let mut notes = vec![riot_note.clone()];
        if g.install_dir.join("Config").join("PersistedSettings.json").exists() {
            notes.push("Esiste anche PersistedSettings.json, che il client può riapplicare all'avvio: se i valori tornano come prima, cambiali dalle opzioni del gioco. Cobalto non modifica quel file perché il suo formato non è stato verificato.".into());
        }
        p.files.push(build_file_plan("lol", "League of Legends · game.cfg", &f, Style::Ini, |txt| lol_wants(t, txt), notes));
    }
    for f in cs2_files(loc, g) {
        let notes =
            vec!["Steam Cloud può sovrascrivere questo file con la copia online: se le modifiche spariscono, disattiva la sincronizzazione cloud del gioco o cambia le opzioni dentro il gioco."
                .to_string()];
        p.files.push(build_file_plan("cs2", "Counter-Strike 2 · cs2_video.txt", &f, Style::KeyValues, |txt| cs2_wants(t, txt), notes));
    }
    if p.files.is_empty() {
        p.notes.push(
            "Di questo gioco Cobalto non riconosce il file delle impostazioni, quindi non scrive nulla nei suoi file: qui sotto trovi i valori da impostare a mano nelle opzioni video del gioco."
                .into(),
        );
    } else {
        p.notes.push("Cobalto scrive solo le chiavi già presenti nei file riconosciuti. Per le altre voci usa la scheda dei valori da impostare a mano.".into());
    }
    p.manual = manual_sheet(pc, t);
    p
}

// ───────────────────────────── Applicazione, verifica e ripristino ─────────────────────────────

/// File che Cobalto è disposto a scrivere (per nome) e cartelle in cui possono stare.
const ALLOWED_NAMES: &[&str] = &["gameusersettings.ini", "game.cfg", "cs2_video.txt"];

#[derive(Clone, Debug)]
pub struct AllowedRoots {
    pub roots: Vec<PathBuf>,
}

impl AllowedRoots {
    pub fn new(loc: &Locations, g: &GameProfile) -> AllowedRoots {
        let mut roots = vec![g.install_dir.clone()];
        roots.extend(loc.local_app_data.clone());
        roots.extend(loc.steam_roots.iter().map(|r| r.join("userdata")));
        AllowedRoots { roots }
    }

    pub fn permits(&self, p: &Path) -> bool {
        if !p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir)) {
            return false;
        }
        let name_ok = p.file_name().map(|n| ALLOWED_NAMES.contains(&n.to_string_lossy().to_lowercase().as_str())).unwrap_or(false);
        let lower = |x: &Path| x.to_string_lossy().to_lowercase().replace('/', "\\");
        let pl = lower(p);
        name_ok && self.roots.iter().any(|r| !r.as_os_str().is_empty() && pl.starts_with(&format!("{}\\", lower(r).trim_end_matches('\\'))))
    }
}

#[derive(Clone, Debug)]
pub struct Prepared {
    pub path: PathBuf,
    pub adapter: String,
    pub enc: Enc,
    pub original: String,
    pub updated: String,
    pub style: Style,
    pub edits: Vec<Edit>,
    pub keys: Vec<String>,
}

fn adapter_style(a: &str) -> Style {
    if a == "cs2" {
        Style::KeyValues
    } else {
        Style::Ini
    }
}

fn section_for(adapter: &str, key: &str) -> Option<String> {
    match adapter {
        "unreal" if key.starts_with("sg.") => Some("ScalabilityGroups".into()),
        "unreal" => Some("/Script/Engine.GameUserSettings".into()),
        _ => None,
    }
}

/// Rilegge i file, calcola il testo nuovo per le sole modifiche scelte e verifica che differiscano solo le righe previste.
/// Non scrive nulla.
pub fn prepare(files: &[FilePlan], selected: &[String], allowed: &AllowedRoots) -> Result<Vec<Prepared>> {
    let mut out = Vec::new();
    for f in files {
        let chosen: Vec<&Change> = f.changes.iter().filter(|c| selected.contains(&c.id)).collect();
        if chosen.is_empty() {
            continue;
        }
        if let Some(b) = &f.blocked {
            bail!("{}: {b}", f.path);
        }
        let path = PathBuf::from(&f.path);
        if !allowed.permits(&path) {
            bail!("Il percorso {} non è tra quelli che Cobalto può modificare.", f.path);
        }
        if !is_plain_file(&path) {
            bail!("{} non è un file normale (o è un collegamento).", f.path);
        }
        if fs::metadata(&path)?.permissions().readonly() {
            bail!("{} è di sola lettura: non lo modifico.", f.path);
        }
        let (original, enc) = decode(&fs::read(&path)?)?;
        let style = adapter_style(&f.adapter);
        let edits: Vec<Edit> = chosen.iter().map(|c| Edit { section: section_for(&f.adapter, &c.key), key: c.key.clone(), value: c.recommended.clone() }).collect();
        let updated = apply_edits(&original, style, &edits)?;
        only_expected_lines_changed(&original, &updated, style, &edits)?;
        out.push(Prepared { path, adapter: f.adapter.clone(), enc, original, updated, style, edits, keys: chosen.iter().map(|c| c.key.clone()).collect() });
    }
    Ok(out)
}

fn write_atomic(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".cobalto-tmp");
    let tmp = target.with_file_name(name);
    let res = fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, target));
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Scrive il file e lo rilegge: se il contenuto non è esattamente quello atteso, rimette l'originale e fallisce.
pub fn write_verified(p: &Prepared) -> Result<()> {
    write_atomic(&p.path, &encode(&p.updated, p.enc)).map_err(|e| anyhow!("Scrittura di {} non riuscita: {e}", p.path.display()))?;
    let back = fs::read(&p.path).map_err(|e| anyhow!("Rilettura di {} non riuscita: {e}", p.path.display())).and_then(|b| decode(&b));
    let ok = back.as_ref().map(|(t, _)| t == &p.updated).unwrap_or(false) && only_expected_lines_changed(&p.original, &p.updated, p.style, &p.edits).is_ok();
    if !ok {
        let _ = write_atomic(&p.path, &encode(&p.original, p.enc));
        bail!("Dopo la scrittura il contenuto di {} non è quello atteso: ho rimesso il file com'era.", p.path.display());
    }
    Ok(())
}

/// Riporta un file allo stato salvato. Restituisce `true` se, dopo Cobalto, il file era stato cambiato da altri (gioco o utente).
pub fn restore_file(path: &Path, enc: Enc, original: &str, written: &str, allowed: &AllowedRoots) -> Result<bool> {
    if !allowed.permits(path) {
        bail!("Il percorso {} non è tra quelli che Cobalto può modificare.", path.display());
    }
    let modified_since = match fs::read(path) {
        Ok(b) => decode(&b).map(|(t, _)| t != written).unwrap_or(true),
        Err(_) => true,
    };
    if path.exists() && !is_plain_file(path) {
        bail!("{} non è un file normale (o è un collegamento).", path.display());
    }
    write_atomic(path, &encode(original, enc)).map_err(|e| anyhow!("Ripristino di {} non riuscito: {e}", path.display()))?;
    let ok = fs::read(path).ok().and_then(|b| decode(&b).ok()).map(|(t, _)| t == original).unwrap_or(false);
    if !ok {
        bail!("Dopo il ripristino {} non coincide con l'originale salvato.", path.display());
    }
    Ok(modified_since)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{GpuInfo, Inventory};

    fn gp(name: &str, install: &Path, launcher: &str, app: Option<&str>, procs: &[&str]) -> GameProfile {
        GameProfile {
            id: format!("t:{name}"),
            name: name.into(),
            install_dir: install.to_path_buf(),
            launcher: launcher.into(),
            app_id: app.map(String::from),
            process_names: procs.iter().map(|s| s.to_string()).collect(),
            custom: false,
        }
    }

    fn pc(vram: f64, threads: u64, w: u32, h: u32, hz: u32) -> Pc {
        Pc {
            gpu_name: "Scheda di prova".into(),
            gpu_vendor: "NVIDIA".into(),
            vram_gb: Some(vram),
            gpu_count: 1,
            cpu_threads: Some(threads),
            width: w,
            height: h,
            hz,
            hz_current: hz,
            ..Default::default()
        }
    }

    const UE: &str = "[/Script/Engine.GameUserSettings]\r\nbUseVSync=True\r\nResolutionSizeX=1280\r\nResolutionSizeY=720\r\nLastUserConfirmedResolutionSizeX=1280\r\nLastUserConfirmedResolutionSizeY=720\r\nFullscreenMode=0\r\nLastConfirmedFullscreenMode=0\r\nFrameRateLimit=60.000000\r\nVersion=5\r\n\r\n[ScalabilityGroups]\r\nsg.ResolutionQuality=100.000000\r\nsg.ShadowQuality=3\r\nsg.TextureQuality=3\r\nsg.ViewDistanceQuality=3\r\n; commento\r\n";

    #[test]
    fn utf8_bom_and_utf16_roundtrip_exactly_and_big_endian_is_refused() {
        for (text, enc) in [("a=1\r\nè=2\r\n", Enc::Utf8), ("a=1\n", Enc::Utf8Bom), ("a=1\r\nè=2 😀\r\n", Enc::Utf16LeBom)] {
            let b = encode(text, enc);
            let (t, e) = decode(&b).unwrap();
            assert_eq!((t.as_str(), e), (text, enc));
            assert_eq!(encode(&t, e), b);
        }
        assert!(decode(&[0xFE, 0xFF, 0, 65]).is_err());
        assert!(decode(&[0xFF, 0xFE, 65]).is_err());
        assert!(decode(&[0xC3, 0x28]).is_err());
    }

    #[test]
    fn ini_edits_change_only_the_value_and_keep_everything_else() {
        let edits = vec![
            Edit { section: Some("/Script/Engine.GameUserSettings".into()), key: "ResolutionSizeX".into(), value: "2560".into() },
            Edit { section: Some("ScalabilityGroups".into()), key: "sg.ShadowQuality".into(), value: "1".into() },
        ];
        let out = apply_edits(UE, Style::Ini, &edits).unwrap();
        assert!(out.contains("ResolutionSizeX=2560\r\n"));
        assert!(out.contains("sg.ShadowQuality=1\r\n"));
        assert!(out.contains("; commento\r\n"));
        assert_eq!(out.lines().count(), UE.lines().count());
        only_expected_lines_changed(UE, &out, Style::Ini, &edits).unwrap();
        // Una riga cambiata di nascosto viene scoperta.
        let tampered = out.replace("Version=5", "Version=6");
        assert!(only_expected_lines_changed(UE, &tampered, Style::Ini, &edits).is_err());
    }

    #[test]
    fn same_key_in_another_section_is_not_touched_and_missing_keys_are_never_created() {
        let t = "[A]\nSize=1\n[B]\nSize=2\n";
        let out = apply_edits(t, Style::Ini, &[Edit { section: Some("B".into()), key: "size".into(), value: "9".into() }]).unwrap();
        assert_eq!(out, "[A]\nSize=1\n[B]\nSize=9\n");
        assert!(apply_edits(t, Style::Ini, &[Edit { section: Some("A".into()), key: "Nuova".into(), value: "1".into() }]).is_err());
        assert!(apply_edits("; Size=5\n[A]\n", Style::Ini, &[Edit { section: None, key: "Size".into(), value: "1".into() }]).is_err(), "le righe di commento non contano");
    }

    #[test]
    fn keyvalues_edit_preserves_tabs_and_structure() {
        let kv = "\"video.cfg\"\n{\n\t\"Version\"\t\t\"15\"\n\t\"setting.defaultres\"\t\t\"1280\"\n\t\"setting.mat_vsync\"\t\t\"1\"\n}\n";
        let edits = vec![Edit { section: None, key: "setting.defaultres".into(), value: "2560".into() }, Edit { section: None, key: "setting.mat_vsync".into(), value: "0".into() }];
        let out = apply_edits(kv, Style::KeyValues, &edits).unwrap();
        assert_eq!(out, "\"video.cfg\"\n{\n\t\"Version\"\t\t\"15\"\n\t\"setting.defaultres\"\t\t\"2560\"\n\t\"setting.mat_vsync\"\t\t\"0\"\n}\n");
        only_expected_lines_changed(kv, &out, Style::KeyValues, &edits).unwrap();
        assert_eq!(get_value(kv, Style::KeyValues, None, "SETTING.DEFAULTRES").as_deref(), Some("1280"));
    }

    #[test]
    fn rules_scale_with_memory_cpu_resolution_and_goal() {
        let t = recommend(&pc(12.0, 16, 2560, 1440, 165), Goal::Quality);
        assert_eq!((t.gpu_level, t.cpu_level, t.tex_level, t.fps_cap, t.vsync), (3, 3, 3, 165, true));
        let t = recommend(&pc(12.0, 16, 2560, 1440, 165), Goal::Balanced);
        assert_eq!((t.gpu_level, t.tex_level, t.vsync), (2, 3, false));
        let t = recommend(&pc(12.0, 16, 2560, 1440, 165), Goal::Fluidity);
        assert_eq!((t.gpu_level, t.tex_level), (1, 3), "le texture non scendono per avere più fluidità");
        // 4K: un livello in meno sulle voci che pesano sulla GPU.
        assert_eq!(recommend(&pc(12.0, 16, 3840, 2160, 60), Goal::Quality).gpu_level, 2);
        // CPU con pochi thread: le voci che pesano sulla CPU restano limitate.
        assert_eq!(recommend(&pc(12.0, 4, 1920, 1080, 60), Goal::Quality).cpu_level, 1);
        // Scheda integrata: tutto al minimo, texture comprese.
        let mut p = pc(0.5, 8, 1920, 1080, 60);
        p.integrated = true;
        let t = recommend(&p, Goal::Quality);
        assert_eq!((t.gpu_level, t.tex_level), (0, 0));
        // Memoria non rilevata: fascia media dichiarata.
        let mut p = pc(0.0, 8, 1920, 1080, 60);
        p.vram_gb = None;
        let t = recommend(&p, Goal::Balanced);
        assert_eq!(t.tex_level, 1);
        assert!(t.reasons.iter().any(|r| r.text.contains("non rilevata")));
    }

    #[test]
    fn every_reason_is_present_and_no_fps_promise_is_made() {
        let t = recommend(&pc(8.0, 12, 1920, 1080, 144), Goal::Balanced);
        assert!(t.reasons.len() >= 6);
        for r in &t.reasons {
            let low = r.text.to_lowercase();
            assert!(!low.contains("+") && !low.contains("guadagn") && !low.contains("migliora gli fps"), "{}", r.text);
        }
    }

    #[test]
    fn pc_from_picks_dedicated_gpu_and_the_requested_display() {
        let mut inv = Inventory::default();
        inv.gpus = vec![
            GpuInfo { name: "Integrata".into(), is_integrated: Some(true), vram_bytes: Some(512 << 20), ..Default::default() },
            GpuInfo { name: "Dedicata".into(), vendor: "NVIDIA".into(), is_integrated: Some(false), vram_bytes: Some(8 << 30), ..Default::default() },
        ];
        inv.cpu.threads = Some(12);
        let d = vec![
            DisplayInfo { device: "\\\\.\\DISPLAY1".into(), name: "A".into(), w: 1920, h: 1080, hz: 60, rates: vec![60, 144], max_any: 144 },
            DisplayInfo { device: "\\\\.\\DISPLAY2".into(), name: "B".into(), w: 2560, h: 1440, hz: 120, rates: vec![60, 120], max_any: 120 },
        ];
        let p = pc_from(&inv, &d, None);
        assert_eq!((p.gpu_name.as_str(), p.integrated, p.width, p.hz, p.hz_current), ("Dedicata", false, 1920, 144, 60));
        let p2 = pc_from(&inv, &d, Some("\\\\.\\DISPLAY2"));
        assert_eq!((p2.width, p2.height, p2.hz), (2560, 1440, 120));
        assert_eq!(p2.vram_gb, Some(8.0));
        let r = recommend(&p, Goal::Balanced);
        assert!(r.reasons.iter().any(|x| x.text.contains("Windows usa ora 60 Hz")));
    }

    #[test]
    fn unreal_plan_lists_only_existing_keys_with_current_and_recommended() {
        let d = tempfile::tempdir().unwrap();
        let cfg = d.path().join("Local").join("ExampleGame").join("Saved").join("Config").join("WindowsClient");
        fs::create_dir_all(&cfg).unwrap();
        fs::write(cfg.join("GameUserSettings.ini"), UE).unwrap();
        let g = gp("Example Game", &d.path().join("Giochi").join("Example"), "epic", None, &["ExampleGame-Win64-Shipping.exe"]);
        let loc = Locations { local_app_data: Some(d.path().join("Local")), steam_roots: vec![] };
        let p = pc(8.0, 12, 2560, 1440, 144);
        let t = recommend(&p, Goal::Balanced);
        let plan = plan(&g, &loc, &p, &t);
        assert_eq!(plan.files.len(), 1);
        let f = &plan.files[0];
        assert_eq!(f.adapter, "unreal");
        let by = |k: &str| f.changes.iter().find(|c| c.key == k);
        assert_eq!(by("ResolutionSizeX").unwrap().current.as_deref(), Some("1280"));
        assert_eq!(by("ResolutionSizeX").unwrap().recommended, "2560");
        assert_eq!(by("bUseVSync").unwrap().recommended, "False", "mantiene la forma «True/False» del file");
        assert_eq!(by("FrameRateLimit").unwrap().recommended, "144.000000");
        assert_eq!(by("sg.TextureQuality").unwrap().recommended, "2");
        assert!(by("sg.GlobalIlluminationQuality").is_none(), "una chiave assente non si inventa");
        assert!(by("sg.ResolutionQuality").is_none(), "la percentuale di risoluzione non si tocca");
        assert!(f.notes.iter().any(|n| n.contains("non sono presenti")));
        assert!(!plan.manual.is_empty());
    }

    #[test]
    fn game_matching_is_by_equality_so_unrelated_folders_are_never_picked() {
        let d = tempfile::tempdir().unwrap();
        let local = d.path().join("Local");
        for name in ["FortniteGame", "Fortnite Mods", "Altro"] {
            let c = local.join(name).join("Saved").join("Config").join("WindowsClient");
            fs::create_dir_all(&c).unwrap();
            fs::write(c.join("GameUserSettings.ini"), UE).unwrap();
        }
        let loc = Locations { local_app_data: Some(local), steam_roots: vec![] };
        let fort = gp("Fortnite", &d.path().join("F"), "epic", None, &["FortniteClient-Win64-Shipping.exe"]);
        let found = unreal_files(&loc, &fort);
        assert_eq!(found.len(), 1);
        assert!(found[0].to_string_lossy().contains("FortniteGame"));
        let other = gp("Gioco Sconosciuto", &d.path().join("X"), "steam", None, &["x.exe"]);
        assert!(unreal_files(&loc, &other).is_empty());
        // Un file senza l'intestazione di Unreal non è riconosciuto.
        fs::write(loc.local_app_data.as_ref().unwrap().join("FortniteGame/Saved/Config/WindowsClient/GameUserSettings.ini"), "[Altro]\nA=1\n").unwrap();
        assert!(unreal_files(&loc, &fort).is_empty());
    }

    #[test]
    fn unknown_game_gets_a_manual_sheet_and_no_files() {
        let d = tempfile::tempdir().unwrap();
        let g = gp("Gioco Strano", d.path(), "steam", Some("999"), &["strano.exe"]);
        let p = pc(6.0, 8, 1920, 1080, 60);
        let t = recommend(&p, Goal::Fluidity);
        let plan = plan(&g, &Locations::default(), &p, &t);
        assert!(plan.files.is_empty());
        assert!(plan.notes[0].contains("non riconosce"));
        assert!(plan.manual.iter().any(|m| m.label == "Risoluzione" && m.value == "1920×1080"));
        assert!(plan.manual.iter().any(|m| m.label == "Limite FPS" && m.value == "60 FPS"));
    }

    #[test]
    fn lol_and_cs2_adapters_edit_only_known_keys() {
        let d = tempfile::tempdir().unwrap();
        let lol_dir = d.path().join("Riot Games").join("League of Legends");
        fs::create_dir_all(lol_dir.join("Config")).unwrap();
        fs::write(lol_dir.join("Config").join("game.cfg"), "[General]\nWidth=1280\nHeight=720\nWindowMode=1\nVSync=1\nAltro=5\n").unwrap();
        let lol = gp("League of Legends", &lol_dir, "riot", None, &["League of Legends.exe"]);
        let p = pc(8.0, 12, 1920, 1080, 144);
        let t = recommend(&p, Goal::Balanced);
        let pl = plan(&lol, &Locations::default(), &p, &t);
        let f = &pl.files[0];
        assert_eq!(f.adapter, "lol");
        let keys: Vec<&str> = f.changes.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, vec!["Width", "Height", "WindowMode", "VSync"]);
        assert!(f.changes.iter().find(|c| c.key == "VSync").unwrap().recommended == "0");
        assert!(f.notes.iter().any(|n| n.contains("Riot")));

        let steam = d.path().join("Steam");
        let cfg = steam.join("userdata").join("12345").join("730").join("local").join("cfg");
        fs::create_dir_all(&cfg).unwrap();
        fs::write(cfg.join("cs2_video.txt"), "\"video.cfg\"\n{\n\t\"setting.defaultres\"\t\"1280\"\n\t\"setting.defaultresheight\"\t\"720\"\n\t\"setting.refreshrate_numerator\"\t\"60000\"\n\t\"setting.refreshrate_denominator\"\t\"1000\"\n\t\"setting.mat_vsync\"\t\"1\"\n}\n").unwrap();
        let cs = gp("Counter-Strike 2", &steam.join("steamapps/common/CS2"), "steam", Some("730"), &["cs2.exe"]);
        let loc = Locations { local_app_data: None, steam_roots: vec![steam] };
        let pl = plan(&cs, &loc, &p, &t);
        let f = &pl.files[0];
        assert_eq!(f.adapter, "cs2");
        let ks: Vec<&str> = f.changes.iter().map(|c| c.key.as_str()).collect();
        assert!(ks.contains(&"setting.refreshrate_numerator") && ks.contains(&"setting.mat_vsync") && ks.contains(&"setting.defaultres"));
        // Con la frequenza già giusta, quella chiave non compare.
        fs::write(cfg_of(&loc), "\"video.cfg\"\n{\n\t\"setting.refreshrate_numerator\"\t\"144001\"\n\t\"setting.refreshrate_denominator\"\t\"1000\"\n}\n").unwrap();
        let pl = plan(&cs, &loc, &p, &t);
        assert!(pl.files[0].changes.iter().all(|c| !c.key.starts_with("setting.refreshrate")));
    }

    fn cfg_of(loc: &Locations) -> PathBuf {
        loc.steam_roots[0].join("userdata/12345/730/local/cfg/cs2_video.txt")
    }

    fn setup_unreal() -> (tempfile::TempDir, GameProfile, Locations, Pc, Targets, GamePlan) {
        let d = tempfile::tempdir().unwrap();
        let cfg = d.path().join("Local").join("ExampleGame").join("Saved").join("Config").join("WindowsClient");
        fs::create_dir_all(&cfg).unwrap();
        fs::write(cfg.join("GameUserSettings.ini"), UE).unwrap();
        let g = gp("Example Game", &d.path().join("Giochi").join("Example"), "epic", None, &["ExampleGame-Win64-Shipping.exe"]);
        let loc = Locations { local_app_data: Some(d.path().join("Local")), steam_roots: vec![] };
        let p = pc(8.0, 12, 2560, 1440, 144);
        let t = recommend(&p, Goal::Balanced);
        let pl = plan(&g, &loc, &p, &t);
        (d, g, loc, p, t, pl)
    }

    #[test]
    fn apply_writes_only_selected_changes_verifies_and_restore_returns_the_original_bytes() {
        let (_d, g, loc, _p, _t, pl) = setup_unreal();
        let allowed = AllowedRoots::new(&loc, &g);
        let f = &pl.files[0];
        let path = PathBuf::from(&f.path);
        let before = fs::read(&path).unwrap();
        // Scelgo solo risoluzione e ombre.
        let sel: Vec<String> = f.changes.iter().filter(|c| c.key == "ResolutionSizeX" || c.key == "sg.ShadowQuality").map(|c| c.id.clone()).collect();
        assert_eq!(sel.len(), 2);
        let prepared = prepare(&pl.files, &sel, &allowed).unwrap();
        assert_eq!(prepared.len(), 1);
        write_verified(&prepared[0]).unwrap();
        let (now, _) = decode(&fs::read(&path).unwrap()).unwrap();
        assert!(now.contains("ResolutionSizeX=2560") && now.contains("sg.ShadowQuality=2"));
        assert!(now.contains("ResolutionSizeY=720"), "le voci non scelte restano come erano");
        assert!(!path.with_file_name("GameUserSettings.ini.cobalto-tmp").exists());
        // Ripristino: byte per byte uguale all'originale.
        let p0 = &prepared[0];
        let modified = restore_file(&p0.path, p0.enc, &p0.original, &p0.updated, &allowed).unwrap();
        assert!(!modified);
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn restore_reports_when_the_file_was_changed_after_cobalto() {
        let (_d, g, loc, _p, _t, pl) = setup_unreal();
        let allowed = AllowedRoots::new(&loc, &g);
        let sel: Vec<String> = pl.files[0].changes.iter().map(|c| c.id.clone()).collect();
        let prepared = prepare(&pl.files, &sel, &allowed).unwrap();
        write_verified(&prepared[0]).unwrap();
        let path = &prepared[0].path;
        let mut cur = fs::read_to_string(path).unwrap();
        cur.push_str("; il gioco ha riscritto il file\r\n");
        fs::write(path, cur).unwrap();
        let modified = restore_file(path, prepared[0].enc, &prepared[0].original, &prepared[0].updated, &allowed).unwrap();
        assert!(modified);
        assert_eq!(fs::read_to_string(path).unwrap(), UE);
    }

    #[test]
    fn utf16_files_keep_their_encoding_after_a_change() {
        let d = tempfile::tempdir().unwrap();
        let cfg = d.path().join("Local").join("ExampleGame").join("Saved").join("Config").join("WindowsClient");
        fs::create_dir_all(&cfg).unwrap();
        let f = cfg.join("GameUserSettings.ini");
        fs::write(&f, encode(UE, Enc::Utf16LeBom)).unwrap();
        let g = gp("Example Game", &d.path().join("G"), "epic", None, &[]);
        let loc = Locations { local_app_data: Some(d.path().join("Local")), steam_roots: vec![] };
        let p = pc(8.0, 12, 2560, 1440, 144);
        let pl = plan(&g, &loc, &p, &recommend(&p, Goal::Balanced));
        let sel: Vec<String> = pl.files[0].changes.iter().map(|c| c.id.clone()).collect();
        let allowed = AllowedRoots::new(&loc, &g);
        let prep = prepare(&pl.files, &sel, &allowed).unwrap();
        write_verified(&prep[0]).unwrap();
        let bytes = fs::read(&f).unwrap();
        assert_eq!(&bytes[..2], &[0xFF, 0xFE]);
        assert!(decode(&bytes).unwrap().0.contains("ResolutionSizeX=2560"));
    }

    #[test]
    fn paths_outside_allowed_roots_or_with_wrong_names_or_links_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let g = gp("X Game", &d.path().join("G"), "epic", None, &[]);
        let loc = Locations { local_app_data: Some(d.path().join("Local")), steam_roots: vec![d.path().join("Steam")] };
        let a = AllowedRoots::new(&loc, &g);
        assert!(a.permits(&d.path().join("Local/X/Saved/Config/GameUserSettings.ini")));
        assert!(a.permits(&d.path().join("Steam/userdata/1/730/local/cfg/cs2_video.txt")));
        assert!(!a.permits(&d.path().join("Local/X/Saved/Config/Engine.ini")), "nome non consentito");
        assert!(!a.permits(&d.path().join("Altrove/GameUserSettings.ini")), "fuori dalle cartelle consentite");
        assert!(!a.permits(&d.path().join("Local/../Altrove/GameUserSettings.ini")));
        assert!(!a.permits(Path::new("relativo/GameUserSettings.ini")));
        assert!(!a.permits(&d.path().join("Steam/steamapps/cs2_video.txt")), "solo userdata di Steam");
        // Un percorso inventato dal client non passa dal piano: prepare() lavora solo su file del piano.
        let forged = FilePlan {
            id: "ffffffff".into(),
            adapter: "unreal".into(),
            adapter_label: "x".into(),
            path: d.path().join("Altrove/GameUserSettings.ini").to_string_lossy().to_string(),
            changes: vec![Change {
                id: "ffffffff:ResolutionSizeX".into(),
                key: "ResolutionSizeX".into(),
                label: "x".into(),
                current: None,
                recommended: "1".into(),
                reason: "".into(),
                selected: true,
            }],
            unchanged: 0,
            notes: vec![],
            blocked: None,
        };
        assert!(prepare(&[forged], &["ffffffff:ResolutionSizeX".into()], &a).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_and_readonly_files_are_not_written() {
        let (d, g, loc, _p, _t, pl) = setup_unreal();
        let allowed = AllowedRoots::new(&loc, &g);
        let path = PathBuf::from(&pl.files[0].path);
        let sel: Vec<String> = pl.files[0].changes.iter().map(|c| c.id.clone()).collect();
        // Sola lettura.
        let mut perm = fs::metadata(&path).unwrap().permissions();
        perm.set_readonly(true);
        fs::set_permissions(&path, perm.clone()).unwrap();
        assert!(prepare(&pl.files, &sel, &allowed).is_err());
        #[allow(clippy::permissions_set_readonly_false)] // cartella temporanea del test: serve solo a poterla cancellare
        perm.set_readonly(false);
        fs::set_permissions(&path, perm).unwrap();
        // Collegamento simbolico al posto del file.
        let real = d.path().join("vero.ini");
        fs::write(&real, UE).unwrap();
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&real, &path).unwrap();
        assert!(prepare(&pl.files, &sel, &allowed).is_err());
        let p2 = plan(&g, &loc, &pc(8.0, 12, 2560, 1440, 144), &recommend(&pc(8.0, 12, 2560, 1440, 144), Goal::Balanced));
        assert!(p2.files.is_empty(), "un collegamento non è riconosciuto come file di impostazioni");
    }

    #[test]
    fn plan_marks_unreadable_or_oversized_files_as_blocked() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("game.cfg");
        fs::write(&f, [0xC3u8, 0x28]).unwrap();
        let fp = build_file_plan("lol", "x", &f, Style::Ini, |_| vec![], vec![]);
        assert!(fp.blocked.is_some());
        let missing = build_file_plan("lol", "x", &d.path().join("non-esiste.cfg"), Style::Ini, |_| vec![], vec![]);
        assert!(missing.blocked.is_some());
    }
}
