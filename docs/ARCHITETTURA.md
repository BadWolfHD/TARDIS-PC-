# Cobalto – Architettura

## Visione d'insieme

```
┌────────────────────────── Interfaccia (React 18 + TypeScript + Vite) ──────────────────────────┐
│ src/pages/*  src/components/*  src/lib/{api,store,format,types}.ts  src/learn/content.ts       │
└───────────────┬──────────────────────────────────────────────────────────────┬─────────────────┘
        invoke("cobalto_call", {cmd,args})                          evento "cobalto://sample" (live)
┌───────────────▼──────────────────────────────────────────────────────────────┴─────────────────┐
│ src-tauri  (guscio sottile, Tauri 2, WebView2)                                                  │
└───────────────┬────────────────────────────────────────────────────────────────────────────────┘
                │ Core::dispatch(cmd, args) -> JSON
┌───────────────▼────────────────────────────────────────────────────────────────────────────────┐
│ crates/cobalto-core  (Rust puro, nessuna dipendenza da Tauri, testabile su Linux)                 │
│ app · devices · db (SQLite) · inventory · monitor · sensors · thermal · health · diagnose         │
│ optimizer · backup · cleaner · processes · storage · drivers · stability · games · session · lol  │
│ report · oplog · lists · ps (esecuzione PowerShell) · paths                                       │
└───────────────┬───────────────────────────────┬───────────────────────────┬────────────────────┘
        script PowerShell             named pipe (sola lettura)      processo figlio
        (src/scripts/*.ps1)           CobaltoSensori.exe (opz.)       PresentMon.exe (opz.)
```

## Decisioni principali

- **Locale per principio.** Ogni PC ha il proprio agente (il nucleo) e il proprio database SQLite. Nessun server,
  nessun account, nessuna telemetria. Un dispositivo può essere esportato in un file e importato su un altro PC
  (sola lettura, contrassegnato come «remoto»).
- **Nucleo separato dalla shell.** `cobalto-core` non dipende da Tauri: i test girano ovunque e la stessa logica può
  servire in futuro un agente senza interfaccia (sincronizzazione opzionale).
- **Un solo comando.** L'interfaccia chiama `cobalto_call(cmd, args)`; l'elenco dei comandi è in `Core::dispatch`
  (`crates/cobalto-core/src/app.rs`). Meno superficie esposta alla WebView, un solo punto da controllare.
- **Accesso a Windows tramite script PowerShell di sola lettura**, incorporati nel binario, eseguiti nascosti, con
  parametri passati da variabile d'ambiente (mai concatenati nel comando) e **ogni comando registrato** nel
  registro visibile all'utente. Il trait `Runner` permette di sostituire l'esecuzione con dati finti nei test.
- **Sensori a strati con affidabilità dichiarata**: sidecar opzionale (LibreHardwareMonitor) → WMI di LHM/OHM →
  `nvidia-smi` → contatori di prestazioni. Un sensore non rilevato è «non disponibile» con la motivazione, mai 0.
- **Punteggio di salute trasparente** (`health.rs`): 6 categorie con pesi configurabili (Hardware 15, Temperatura 20,
  Prestazioni 20, Archiviazione 20, Software e driver 15, Sicurezza 10); ogni controllo ha stato
  (ok/info/warning/critical/non disponibile) e classe (reale/possibile/non disponibile). I dati non disponibili non
  sottraggono mai punti e le categorie senza dati sono escluse dal calcolo (con la copertura mostrata).
- **Optimizer sicuro** (`optimizer.rs`, `backup.rs`): ogni azione ha livello A/B/C/D, problema, motivo, modifiche,
  benefici, rischi e come ripristinare; richiede `confirmed=true`; salva un backup prima di modificare; in caso di errore
  ripristina; il livello C/D richiede una conferma esplicita nell'interfaccia. Le azioni sono un elenco chiuso:
  l'interfaccia non può chiedere comandi arbitrari.
- **Ponte di sviluppo** (`examples/devbridge.rs`): server HTTP su localhost che accetta solo origini 1420, usato solo per
  provare l'interfaccia in un browser con dati reali. Non è incluso nell'app distribuita.

## Struttura delle cartelle

```
crates/cobalto-core/   nucleo Rust (+ src/scripts/*.ps1, examples/devbridge.rs)
src-tauri/            guscio Tauri 2 (tauri.conf.json, capabilities, icone; resources/ = ingresso dei componenti da incorporare)
src/                  interfaccia React (pages, components, lib, learn, styles)
sidecar/CobaltoSensori componente C# opzionale per le temperature
scripts/              fetch-presentmon.ps1, check-powershell-syntax.ps1
.github/workflows/    build-windows.yml (test, controllo script, installer)
docs/                 questo documento, STATO_PROGETTO.md, SICUREZZA.md
```

## Dove si trovano i dati dell'utente

**Eseguibile ibrido** (`paths.rs`, `components.rs`, `Core::open_portable`): Cobalto non va installato. Alla prima apertura
crea da solo, accanto all'eseguibile, la cartella `Cobalto-dati` con database SQLite, backup prima delle modifiche,
esportazioni, report, sessioni registrate e `tools\` (componenti opzionali), più un `LEGGIMI.txt` che spiega come
rimuovere tutto. I componenti opzionali (PresentMon, sensori) sono **incorporati nell'eseguibile** dalla compilazione
(`src-tauri/build.rs` + `embed.rs`: includono i file presenti in `src-tauri/resources`) ed estratti in `tools\` al primo
avvio, con scrittura atomica e senza toccare file già identici.

Ripiego su `%LOCALAPPDATA%\Cobalto` (e report in Documenti) quando l'eseguibile sta in una cartella di sistema
(Program Files, `%LOCALAPPDATA%\Programs`: versione installata) o la cartella accanto non è scrivibile.

## Come aggiungere

- **Un controllo di salute**: aggiungerlo in `health.rs` con `learn_id`, e la voce in `src/learn/content.ts`.
- **Un'azione dell'Optimizer**: variante in `optimizer.rs` + script `act_*.ps1` con parametri, backup e ripristino, più test.
- **Un comando**: ramo in `Core::dispatch`, tipo in `src/lib/types.ts`, uso con `useCall`/`useAction`.
