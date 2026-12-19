# TARDIS PC – System Intelligence, Diagnostics & Optimization

App desktop per Windows (Tauri 2 + Rust + React/TypeScript + SQLite) per capire come sta davvero il proprio PC:
hardware, prestazioni, temperature, archiviazione, driver, Windows Update, sicurezza, giochi (con analisi dedicata a
League of Legends) e ottimizzazioni sicure e reversibili. Italiano per primo, tema scuro di default, tutto locale.

> **Stato onesto:** il nucleo e l'interfaccia sono testati (vedi `docs/STATO_PROGETTO.md`), ma la parte che dialoga con
> Windows, il guscio Tauri, il sensore e l'installer sono stati scritti su Linux e **non ancora provati su un PC
> Windows**. Leggi `docs/STATO_PROGETTO.md` prima di usarla su un computer importante.

## Come ottenere l'installer (Windows)

**Con GitHub Actions** (consigliato): carica il progetto in un repository, apri la scheda *Actions* → `build-windows` →
*Run workflow*. Al termine scarichi l'installer (NSIS `.exe` e `.msi`) dagli artefatti.

**A mano**, su Windows con [Node 20](https://nodejs.org), [Rust](https://rustup.rs) e gli *strumenti di compilazione
C++* di Visual Studio:

```powershell
npm ci
npx tauri icon app-icon.png -o src-tauri/icons      # icone dal logo originale
./scripts/fetch-presentmon.ps1                       # opzionale: misura degli FPS
dotnet build sidecar/TardisSensors -c Release -o sidecar/out   # opzionale: temperature CPU
mkdir src-tauri/resources/sensors; copy sidecar/out/* src-tauri/resources/sensors/
npx tauri build
```

L'installer risultante è in `src-tauri/target/release/bundle/` e si può usare su più PC (installazione per macchina).
Senza firma del codice, Windows SmartScreen mostrerà un avviso al primo avvio.

## Sviluppo

```bash
cargo test -p tardis-core --lib      # test del nucleo (anche su Linux/macOS)
npm ci && npm run typecheck && npm test
npm run dev                          # interfaccia su http://localhost:1420
cargo run -p tardis-core --example devbridge   # nucleo reale via HTTP, per provare l'interfaccia nel browser
```

Nel browser (senza Tauri) l'interfaccia parla con `devbridge` sulla porta 1421; su Linux le sezioni specifiche di
Windows risultano «non disponibile».

## Documentazione
- `docs/STATO_PROGETTO.md` – cosa è fatto, cosa è verificato, cosa no, prossimi passi
- `docs/ARCHITETTURA.md` – struttura e decisioni
- `docs/SICUREZZA.md` – privacy, modifiche al sistema, privilegi
- `sidecar/README.md` – componente opzionale per le temperature

Il logo è originale (una cabina blu minimalista ispirata all'idea, senza asset ufficiali di terzi). PresentMon (MIT) e
LibreHardwareMonitor (MPL-2.0) sono componenti di terzi scaricati/compilati a parte, non inclusi nel repository.
