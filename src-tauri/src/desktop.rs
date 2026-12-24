//! Ciò che Cobalto fa fuori dalla sua finestra: icona vicino all'orologio, avvisi di Windows e indicatore sopra il gioco.
//! Cosa dire e quando lo decide il nucleo; qui si mostra soltanto.

use cobalto_core::notices::Notice;
use cobalto_core::winsys;
use cobalto_core::Core;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder, Wry};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const APP_ID: &str = "app.cobalto.desktop";
const HOTKEY: &str = "Ctrl+Shift+O";
const OVERLAY: &str = "overlay";
const OVERLAY_SIZE: (f64, f64) = (280.0, 200.0);
const OVERLAY_MARGIN: f64 = 16.0;

/// I soli comandi che la finestra dell'indicatore può usare: legge, non modifica nulla.
const OVERLAY_COMMANDS: &[&str] = &["app_info", "devices_list", "settings_get", "live_latest", "live_history", "session_status", "overlay_status"];

pub struct Desktop {
    core: Arc<Core>,
    /// Senza lucchetto di proposito: cambiarla da un altro thread aspetta quello dell'interfaccia, che a sua volta la legge.
    tray: OnceLock<(TrayIcon, CheckMenuItem<Wry>)>,
    /// Perché la scorciatoia chiesta non è attiva.
    hotkey_error: Mutex<Option<String>>,
    app_id_registered: AtomicBool,
    /// Accensione e spegnimento dell'indicatore: uno alla volta.
    overlay_gate: Mutex<()>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn allowed(window: &str, cmd: &str) -> bool {
    window == "main" || (window == OVERLAY && OVERLAY_COMMANDS.contains(&cmd))
}

/// Mostra la finestra principale e, se indicata, apre una pagina.
pub fn show_main(app: &AppHandle, hash: Option<&str>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(h) = hash {
            let _ = app.emit_to("main", "cobalto://navigate", json!({ "hash": h }));
        }
    }
}

pub fn setup(app: &AppHandle, core: Arc<Core>) {
    app.manage(Desktop { core: core.clone(), tray: OnceLock::new(), hotkey_error: Mutex::new(None), app_id_registered: AtomicBool::new(false), overlay_gate: Mutex::new(()) });
    match build_tray(app) {
        Ok(t) => {
            let _ = app.state::<Desktop>().tray.set(t);
        }
        Err(e) => core.log.info("sistema", &format!("Icona vicino all'orologio non disponibile: {e}")),
    }
    apply_settings(app);
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        for n in core.background_tick() {
            if let Err(e) = notify(&app, &n) {
                core.log.info("sistema", &format!("Avviso non mostrato («{}»): {e}", n.title));
            }
        }
    });
}

fn build_tray(app: &AppHandle) -> tauri::Result<(TrayIcon, CheckMenuItem<Wry>)> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let overlay = CheckMenuItem::with_id(app, "overlay", "Indicatore in gioco", true, false, None::<&str>)?;
    let sep = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(app, &[&item("open", "Apri Cobalto")?, &item("scan", "Controlla il PC")?, &item("clean", "Pulisci")?, &sep()?, &overlay, &sep()?, &item("quit", "Esci")?])?;
    let mut b = TrayIconBuilder::with_id("cobalto").menu(&menu).show_menu_on_left_click(false).tooltip("Cobalto").on_menu_event(|app, e| match e.id().as_ref() {
        "open" => show_main(app, None),
        "scan" => show_main(app, Some("#/dashboard?scan=1")),
        "clean" => show_main(app, Some("#/storage/clean")),
        "overlay" => toggle_overlay(app),
        "quit" => app.exit(0),
        _ => {}
    });
    b = b.on_tray_icon_event(|tray, e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show_main(tray.app_handle(), None);
        }
    });
    if let Some(i) = app.default_window_icon() {
        b = b.icon(i.clone());
    }
    Ok((b.build(app)?, overlay))
}

/// Rilegge le impostazioni che riguardano il guscio (all'avvio e dopo ogni modifica).
pub fn apply_settings(app: &AppHandle) {
    let d = app.state::<Desktop>();
    if let Some((tray, _)) = d.tray.get() {
        let _ = tray.set_visible(d.core.flag("tray_enabled", true));
    }
    // La scorciatoia vale in tutto Windows e toglie quei tasti agli altri programmi: si prende solo se l'utente la vuole.
    let keys = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyO);
    let gs = app.global_shortcut();
    let want = d.core.flag("overlay_hotkey", false);
    let mut err = lock(&d.hotkey_error);
    *err = None;
    if want && !gs.is_registered(keys) {
        let r = gs.on_shortcut(keys, |app, _, e| {
            if e.state() == ShortcutState::Pressed {
                toggle_overlay(app);
            }
        });
        if let Err(e) = r {
            *err = Some(format!("{HOTKEY} è già usata da un altro programma ({e})."));
        }
    } else if !want && gs.is_registered(keys) {
        let _ = gs.unregister(keys);
    }
    drop(err);
    place_overlay(app);
}

/// Chiudere la finestra la nasconde soltanto? Solo se l'utente lo ha scelto e c'è un'icona da cui riaprirla.
pub fn hides_on_close(app: &AppHandle) -> bool {
    let Some(d) = app.try_state::<Desktop>() else { return false };
    let has_tray = d.tray.get().is_some();
    has_tray && d.core.flag("tray_enabled", true) && d.core.flag("close_to_tray", false)
}

pub fn set_tooltip(app: &AppHandle, s: &cobalto_core::model::LiveSample) {
    let d = app.state::<Desktop>();
    if let Some((tray, _)) = d.tray.get() {
        let temp = s.cpu_temp_c.value.map(|t| format!("{t:.0} °C · ")).unwrap_or_default();
        let _ = tray.set_tooltip(Some(format!("Cobalto · CPU {temp}{:.0}%", s.cpu_pct)));
    }
}

// ───────────────────────────── Avvisi ─────────────────────────────

#[cfg(windows)]
fn notify(app: &AppHandle, n: &Notice) -> Result<(), String> {
    let d = app.state::<Desktop>();
    if !d.app_id_registered.swap(true, Ordering::SeqCst) {
        if let Err(e) = winsys::register_app_id(APP_ID, "Cobalto") {
            d.app_id_registered.store(false, Ordering::SeqCst);
            return Err(e.to_string());
        }
    }
    let (app, hash) = (app.clone(), n.hash);
    tauri_winrt_notification::Toast::new(APP_ID)
        .title(&n.title)
        .text1(&n.body)
        .on_activated(move |_| {
            show_main(&app, Some(hash));
            Ok(())
        })
        .show()
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn notify(_app: &AppHandle, _n: &Notice) -> Result<(), String> {
    Err("disponibile solo su Windows".into())
}

/// All'uscita: via dal registro il nome registrato per gli avvisi, così Cobalto non lascia nulla.
pub fn cleanup(app: &AppHandle) {
    if let Some(d) = app.try_state::<Desktop>() {
        if d.app_id_registered.load(Ordering::SeqCst) {
            winsys::unregister_app_id(APP_ID);
        }
    }
}

// ───────────────────────────── Indicatore in gioco ─────────────────────────────

fn overlay_on(app: &AppHandle) -> bool {
    app.get_webview_window(OVERLAY).is_some()
}

fn toggle_overlay(app: &AppHandle) {
    // Mai dal thread dell'interfaccia: su Windows creare lì una finestra dentro un evento blocca l'app.
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = overlay_set(&app, !overlay_on(&app)) {
            app.state::<Desktop>().core.log.info("sistema", &format!("Indicatore in gioco: {e}"));
        }
    });
}

fn overlay_set(app: &AppHandle, on: bool) -> Result<(), String> {
    let d = app.state::<Desktop>();
    let _one = lock(&d.overlay_gate);
    let r = match (on, app.get_webview_window(OVERLAY)) {
        (true, None) => create_overlay(app),
        (false, Some(w)) => w.destroy().map_err(|e| e.to_string()),
        _ => Ok(()),
    };
    if let Some((_, check)) = d.tray.get() {
        let _ = check.set_checked(if r.is_ok() { on } else { !on });
    }
    r
}

fn create_overlay(app: &AppHandle) -> Result<(), String> {
    let w = WebviewWindowBuilder::new(app, OVERLAY, WebviewUrl::App("index.html#/overlay".into()))
        .title("Cobalto – indicatore")
        .inner_size(OVERLAY_SIZE.0, OVERLAY_SIZE.1)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()
        .map_err(|e| e.to_string())?;
    place_overlay(app);
    // Prima visibile, poi trasparente al mouse: su Linux l'ordine inverso manda in errore la libreria delle finestre.
    // Se il mouse non può attraversarla la finestra darebbe fastidio al gioco: meglio non averla.
    let r = w.show().and_then(|_| w.set_ignore_cursor_events(true));
    if r.is_err() {
        let _ = w.destroy();
    }
    r.map_err(|e| e.to_string())
}

fn corner(core: &Core) -> String {
    core.db.setting_get("overlay_corner").ok().flatten().unwrap_or_else(|| "tr".into())
}

fn place_overlay(app: &AppHandle) {
    let Some(w) = app.get_webview_window(OVERLAY) else { return };
    let Ok(Some(m)) = w.primary_monitor() else { return };
    let (x, y) = overlay_position(&corner(&app.state::<Desktop>().core), (m.position().x, m.position().y), (m.size().width, m.size().height), m.scale_factor());
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

fn overlay_position(corner: &str, origin: (i32, i32), screen: (u32, u32), scale: f64) -> (i32, i32) {
    let margin = (OVERLAY_MARGIN * scale) as i32;
    let (w, h) = ((OVERLAY_SIZE.0 * scale) as i32, (OVERLAY_SIZE.1 * scale) as i32);
    let x = if corner.ends_with('l') { margin } else { screen.0 as i32 - w - margin };
    let y = if corner.starts_with('t') { margin } else { screen.1 as i32 - h - margin };
    (origin.0 + x, origin.1 + y)
}

/// I comandi che riguardano finestre e avvisi. `None` = non è uno di questi: risponde il nucleo.
pub fn command(app: &AppHandle, cmd: &str, args: &Value) -> Option<Result<Value, String>> {
    let status = |app: &AppHandle| {
        let d = app.state::<Desktop>();
        let error = lock(&d.hotkey_error).clone();
        let hotkey = (d.core.flag("overlay_hotkey", false) && error.is_none()).then_some(HOTKEY);
        json!({ "enabled": overlay_on(app), "corner": corner(&d.core), "hotkey": hotkey, "hotkey_error": error })
    };
    Some(match cmd {
        "overlay_status" => Ok(status(app)),
        "overlay_set" => match args["enabled"].as_bool() {
            Some(on) => overlay_set(app, on).map(|_| status(app)),
            None => Err("Parametro mancante: enabled".into()),
        },
        "notify_test" => notify(app, &Notice { title: "Avviso di prova".into(), body: "Gli avvisi di Cobalto funzionano.".into(), hash: "#/settings" })
            .map(|_| json!({ "ok": true }))
            .map_err(|e| format!("Avviso non mostrato: {e}")),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_window_can_only_read() {
        assert!(allowed("main", "clean_run"));
        assert!(allowed("overlay", "live_latest"));
        for c in ["clean_run", "settings_set", "close_process", "gamemode_start", "restart_elevated", "overlay_set"] {
            assert!(!allowed("overlay", c), "{c}");
        }
        assert!(!allowed("altra", "live_latest"));
    }

    #[test]
    fn the_overlay_stays_inside_the_chosen_corner() {
        assert_eq!(overlay_position("tl", (0, 0), (1920, 1080), 1.0), (16, 16));
        assert_eq!(overlay_position("br", (0, 0), (1920, 1080), 1.0), (1920 - 280 - 16, 1080 - 200 - 16));
        assert_eq!(overlay_position("tr", (-2560, 0), (2560, 1440), 1.5), (-420 - 24, 24));
    }
}
