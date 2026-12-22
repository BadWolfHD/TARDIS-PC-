//! Ponte HTTP SOLO per lo sviluppo: permette di provare l'interfaccia nel browser con i dati
//! reali del computer su cui gira (sul sistema di sviluppo Linux le funzioni Windows sono
//! dichiarate «non disponibili»). NON fa parte dell'applicazione distribuita.
//!
//! Uso: cargo run --example devbridge [cartella-dati] [porta]

use cobalto_core::Core;
use serde_json::{json, Value};
use std::io::Read;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = args.get(1).map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("cobalto-devbridge-data"));
    let port: u16 = args.get(2).and_then(|p| p.parse().ok()).unwrap_or(1421);
    let core = Core::open(Some(dir.clone())).expect("apertura del nucleo");
    core.spawn_initial_scan();
    let server = tiny_http::Server::http(format!("127.0.0.1:{port}")).expect("porta occupata");
    eprintln!("devbridge: http://127.0.0.1:{port}  dati in {}", dir.display());
    for mut req in server.incoming_requests() {
        let core = core.clone();
        std::thread::spawn(move || {
            let header = |name: &str| req.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name)).map(|h| h.value.as_str().to_string());
            // Difesa da DNS rebinding e da pagine web estranee: solo host locale e origine di sviluppo.
            let host_ok = header("Host").map(|h| h.starts_with("127.0.0.1:") || h.starts_with("localhost:")).unwrap_or(false);
            let origin = header("Origin");
            let origin_ok = origin.as_deref().map(|o| o == "http://localhost:1420" || o == "http://127.0.0.1:1420").unwrap_or(true);
            let cors = |r: tiny_http::Response<std::io::Cursor<Vec<u8>>>| {
                let mut r = r.with_header(tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap());
                if let Some(o) = &origin {
                    r = r.with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], o.as_bytes()).unwrap());
                    r = r.with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"Content-Type"[..]).unwrap());
                }
                r
            };
            if !host_ok || !origin_ok {
                let _ = req.respond(cors(tiny_http::Response::from_string("{\"error\":\"origine non consentita\"}").with_status_code(403)));
                return;
            }
            if req.method() == &tiny_http::Method::Options {
                let _ = req.respond(cors(tiny_http::Response::from_string("{}")));
                return;
            }
            let url = req.url().to_string();
            let Some(cmd) = url.strip_prefix("/api/") else {
                let _ = req.respond(cors(tiny_http::Response::from_string("{\"ok\":true}")));
                return;
            };
            let mut body = String::new();
            let _ = req.as_reader().take(4 * 1024 * 1024).read_to_string(&mut body);
            let args: Value = serde_json::from_str(&body).unwrap_or(json!({}));
            let out = match core.dispatch(cmd, &args) {
                Ok(v) => json!({ "ok": true, "data": v }),
                Err(e) => json!({ "ok": false, "error": format!("{e:#}") }),
            };
            let _ = req.respond(cors(tiny_http::Response::from_string(out.to_string())));
        });
    }
}
