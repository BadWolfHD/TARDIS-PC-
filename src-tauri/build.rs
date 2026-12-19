// Incorpora nell'eseguibile i componenti opzionali presenti in `resources/` (vedi embed.rs), poi la build di Tauri.
#[path = "embed.rs"]
mod embed;

fn main() {
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let items = embed::collect(&manifest.join("resources"));
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("embedded.rs");
    std::fs::write(out, embed::generate(&items)).expect("scrittura di embedded.rs");
    println!("cargo:rerun-if-changed=resources");
    tauri_build::build();
}
