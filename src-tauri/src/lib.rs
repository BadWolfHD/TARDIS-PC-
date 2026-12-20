//! Guscio Tauri di Cobalto: eseguibile unico «ibrido». Alla prima apertura crea da solo la cartella dati accanto a sé
//! ed estrae i componenti opzionali incorporati (vedi `Core::open_portable`).
//!
//! Espone UN solo comando (`cobalto_call`) che inoltra a `cobalto_core::Core::dispatch`, e pubblica
//! i campioni dal vivo come evento `cobalto://sample`. Nessuna logica di sistema vive qui.

use serde_json::{json, Value};
use std::sync::Arc;
use cobalto_core::Core;
use tauri::{Emitter, Manager, State};

// Componenti opzionali incorporati dalla compilazione (vedi build.rs / embed.rs).
mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

struct AppCore(Arc<Core>);

#[tauri::command]
async fn cobalto_call(core: State<'_, AppCore>, cmd: String, args: Option<Value>) -> Result<Value, String> {
    let core = core.0.clone();
    // I comandi possono bloccare (PowerShell, scansioni): mai sul thread dell'interfaccia.
    tauri::async_runtime::spawn_blocking(move || core.dispatch(&cmd, &args.unwrap_or_else(|| json!({}))).map_err(|e| format!("{e:#}")))
        .await
        .map_err(|e| format!("Errore interno: {e}"))?
}

pub fn run() {
    // Cartella di lavoro neutra: ogni programma avviato da Cobalto (PowerShell, PresentMon, sensori) eredita la cartella
    // di lavoro, e Windows non permette di cancellare una cartella usata da un processo ancora attivo. Così Cobalto non
    // tiene mai «in uso» la cartella da cui è stato aperto. Il percorso dei dati si ricava dall'eseguibile, non da qui.
    let _ = std::env::set_current_dir(std::env::temp_dir());
    tauri::Builder::default()
        .setup(|app| {
            let core = Core::open_portable(embedded::EMBEDDED).map_err(|e| format!("Impossibile aprire l'archivio locale: {e:#}"))?;
            core.spawn_initial_scan();
            // Campioni dal vivo → interfaccia (1 al secondo circa).
            let handle = app.handle().clone();
            let c = core.clone();
            std::thread::spawn(move || {
                let mut last = 0i64;
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    if let Some(s) = c.monitor.latest() {
                        if s.ts_ms != last {
                            last = s.ts_ms;
                            let _ = handle.emit("cobalto://sample", &s);
                        }
                    }
                }
            });
            app.manage(AppCore(core));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![cobalto_call])
        .build(tauri::generate_context!())
        .expect("errore durante l'avvio di Cobalto")
        .run(|app, event| {
            // All'uscita normale (chiusura della finestra): niente processi lasciati in giro.
            if let tauri::RunEvent::Exit = event {
                if let Some(core) = app.try_state::<AppCore>() {
                    core.0.shutdown();
                }
            }
        });
}
