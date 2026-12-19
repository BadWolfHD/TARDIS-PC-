//! Guscio Tauri di TARDIS PC.
//!
//! Espone UN solo comando (`tardis_call`) che inoltra a `tardis_core::Core::dispatch`, e pubblica
//! i campioni dal vivo come evento `tardis://sample`. Nessuna logica di sistema vive qui.

use serde_json::{json, Value};
use std::sync::Arc;
use tardis_core::Core;
use tauri::{Emitter, Manager, State};

struct AppCore(Arc<Core>);

#[tauri::command]
async fn tardis_call(core: State<'_, AppCore>, cmd: String, args: Option<Value>) -> Result<Value, String> {
    let core = core.0.clone();
    // I comandi possono bloccare (PowerShell, scansioni): mai sul thread dell'interfaccia.
    tauri::async_runtime::spawn_blocking(move || core.dispatch(&cmd, &args.unwrap_or_else(|| json!({}))).map_err(|e| format!("{e:#}")))
        .await
        .map_err(|e| format!("Errore interno: {e}"))?
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let core = Core::open(None).map_err(|e| format!("Impossibile aprire l'archivio locale: {e:#}"))?;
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
                            let _ = handle.emit("tardis://sample", &s);
                        }
                    }
                }
            });
            app.manage(AppCore(core));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![tardis_call])
        .run(tauri::generate_context!())
        .expect("errore durante l'avvio di TARDIS PC");
}
