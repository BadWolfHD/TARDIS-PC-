//! Guscio Tauri di Cobalto: eseguibile unico «ibrido». Alla prima apertura crea da solo la cartella dati accanto a sé
//! ed estrae i componenti opzionali incorporati (vedi `Core::open_portable`).
//!
//! Espone UN solo comando (`cobalto_call`) che inoltra a `cobalto_core::Core::dispatch`, e pubblica
//! i campioni dal vivo come evento `cobalto://sample`. Nessuna logica di sistema vive qui.

mod desktop;

use cobalto_core::winsys::Signal;
use cobalto_core::Core;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use tauri::{Emitter, Manager, State, WindowEvent};

// Componenti opzionali incorporati dalla compilazione (vedi build.rs / embed.rs).
mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

struct AppCore(Arc<Core>);

#[tauri::command]
async fn cobalto_call(app: tauri::AppHandle, window: tauri::WebviewWindow, core: State<'_, AppCore>, cmd: String, args: Option<Value>) -> Result<Value, String> {
    if !desktop::allowed(window.label(), &cmd) {
        return Err("Questa finestra non può usare questo comando.".into());
    }
    let core = core.0.clone();
    // I comandi possono bloccare (PowerShell, scansioni): mai sul thread dell'interfaccia.
    tauri::async_runtime::spawn_blocking(move || {
        let args = args.unwrap_or_else(|| json!({}));
        if let Some(r) = desktop::command(&app, &cmd, &args) {
            return r;
        }
        let r = core.dispatch(&cmd, &args).map_err(|e| format!("{e:#}"));
        if cmd == "settings_set" && r.is_ok() {
            desktop::apply_settings(&app);
        }
        r
    })
    .await
    .map_err(|e| format!("Errore interno: {e}"))?
}

/// Errore che impedisce l'avvio: messaggio visibile e uscita, invece di una chiusura muta.
fn stop(why: &str) -> ! {
    cobalto_core::winsys::fatal_message("Cobalto non può partire", why);
    std::process::exit(1)
}

pub fn run() {
    // Cartella di lavoro neutra: ogni programma avviato da Cobalto (PowerShell, PresentMon, sensori) eredita la cartella
    // di lavoro, e Windows non permette di cancellare una cartella usata da un processo ancora attivo. Così Cobalto non
    // tiene mai «in uso» la cartella da cui è stato aperto. Il percorso dei dati si ricava dall'eseguibile, non da qui.
    let _ = std::env::set_current_dir(std::env::temp_dir());
    // Una sola copia aperta: con la finestra nascosta accanto all'orologio, riaprire Cobalto deve mostrare quella.
    let handle: Arc<OnceLock<tauri::AppHandle>> = Arc::default();
    let (h, instance) = (handle.clone(), handle);
    let first = cobalto_core::winsys::single_instance(cobalto_core::ps::is_elevated(), move |s| {
        if let Some(app) = h.get() {
            match s {
                Signal::Show => desktop::show_main(app, None),
                Signal::Quit => app.exit(0),
            }
        }
    });
    if !first {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(move |app| {
            // Senza archivio Cobalto non può lavorare: lo si dice con un messaggio di Windows, perché la finestra non c'è ancora.
            let core = Core::open_portable(embedded::EMBEDDED).unwrap_or_else(|e| stop(&format!("Impossibile aprire l'archivio locale.\n\n{e:#}")));
            core.spawn_initial_scan();
            // Campioni dal vivo → interfaccia (1 al secondo circa).
            let handle = app.handle().clone();
            let c = core.clone();
            desktop::setup(app.handle(), core.clone());
            let _ = instance.set(app.handle().clone());
            std::thread::spawn(move || {
                let mut last = 0i64;
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    if let Some(s) = c.monitor.latest() {
                        if s.ts_ms != last {
                            last = s.ts_ms;
                            let _ = handle.emit("cobalto://sample", &s);
                            desktop::set_tooltip(&handle, &s);
                        }
                    }
                }
            });
            app.manage(AppCore(core));
            Ok(())
        })
        .on_window_event(|w, e| {
            // Conta solo la finestra principale: chiusa quella, l'indicatore non deve tenere in vita l'app.
            if let (WindowEvent::CloseRequested { api, .. }, "main") = (e, w.label()) {
                if desktop::hides_on_close(w.app_handle()) {
                    api.prevent_close();
                    let _ = w.hide();
                } else {
                    w.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![cobalto_call])
        .build(tauri::generate_context!())
        .unwrap_or_else(|e| stop(&e.to_string()))
        .run(|app, event| {
            // All'uscita normale (chiusura della finestra): niente processi lasciati in giro.
            if let tauri::RunEvent::Exit = event {
                desktop::cleanup(app);
                if let Some(core) = app.try_state::<AppCore>() {
                    core.0.shutdown();
                }
            }
        });
}
