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
│ optimizer · backup · cleaner · deepclean · restore · crashes · tuning · diagnostics · processes   │
│ storage · drivers · stability · games · session · lol · report · oplog · lists · ps · paths       │
│ history · battery · integrity · tidy · care · maintenance                                          │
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
  (`crates/cobalto-core/src/app.rs`), che smista soltanto: il codice sta in `src/app/*cmds.rs` e i parametri passano da
  strutture tipizzate (`app/args.rs`). Meno superficie esposta alla WebView, un solo punto da controllare.
- **Un lavoro lungo alla volta** (`app/jobs.rs`): il posto si prenota prima di creare il punto di ripristino e si libera da solo.
- **Tempo scaduto = tutto fermo** (`ps.rs`, `winsys.rs`): allo scadere si chiude l'intero albero dei processi (Job Object).
- **Migrazioni** (`db.rs`): `SCHEMA` è la versione 1 e non si modifica più; ogni cambiamento è una voce in fondo a `MIGRATIONS`,
  applicata in transazione. Un archivio creato da una versione più nuova viene rifiutato con un messaggio, non toccato.
- **Registro operazioni** (`oplog.rs`): oltre 5 MB `operazioni.log` diventa `operazioni.vecchio.log` (se ne tiene uno).
- **Tipi dell'interfaccia generati dal nucleo** (`bindings.rs` → `src/lib/bindings.ts`): un test fallisce se il file non è
  aggiornato. In `src/lib/types.ts` restano a mano solo le risposte composte con `json!`.
- **Fuori dalla finestra** (`src-tauri/src/desktop.rs`): icona vicino all'orologio, avvisi di Windows, indicatore in gioco. Cosa
  dire e quando lo decide il nucleo (`notices.rs`, `Core::background_tick`, chiamato ogni minuto). `overlay_set`,
  `overlay_status` e `notify_test` rispondono dal guscio; l'evento `cobalto://navigate` { hash } apre una pagina.
- **Modalità gioco** (`gamemode.rs`): lo stato è salvato a ogni passo; se Cobalto si chiude a metà, all'avvio rimette il piano
  di alimentazione, ma solo se è ancora quello impostato da lui.
- **Controllo settimanale** (`autocheck.rs`): sola lettura, un tentativo per orario, mai durante una partita o un lavoro lungo.
- **Errori dell'interfaccia** (`ErrorBoundary.tsx`): una pagina che si rompe mostra «Riprova» e lascia usabile il resto.
- **Accesso a Windows tramite script PowerShell di sola lettura**, incorporati nel binario, eseguiti nascosti, con
  parametri passati da variabile d'ambiente (mai concatenati nel comando) e **ogni comando registrato** nel
  registro visibile all'utente. Il trait `Runner` permette di sostituire l'esecuzione con dati finti nei test.
- **Sensori a strati con affidabilità dichiarata**: sidecar opzionale (LibreHardwareMonitor) → WMI di LHM/OHM →
  `nvidia-smi` → contatori di prestazioni. Un sensore non rilevato è «non disponibile» con la motivazione, mai 0.
- **Storico, controlli lunghi, file dell'utente** (`history`, `integrity`, `tidy`): lo storico è una tabella SQLite
  `history(key, ts, value)` scritta da un registratore che ascolta il monitor (finestre di 10 minuti per distinguere
  «a riposo» da «sotto sforzo») e dall'inventario; i controlli di Windows (DISM, SFC, chkdsk) girano in un thread con
  un solo lavoro alla volta, l'esito resta in `cache` (`integrity:<op>`) e l'interfaccia lo rilegge; «Fai spazio»
  tiene in memoria il registro dell'ultima ricerca e l'interfaccia manda solo id: il nucleo ricontrolla ogni file
  (cartelle cercate, stesso peso e data, almeno una copia per gruppo di doppioni) prima di spostarlo nel Cestino.
- **Letture di ciò che Windows sa già** (`reliability`, `bootslow`, `signatures`, `diskverdict`): tre script PowerShell in
  sola lettura (`reliability.ps1`, `bootslow.ps1`, `startup_sig.ps1`) restituiscono JSON grezzo; il nucleo lo ripulisce in
  moduli puri e testabili senza Windows (`parse` ignora ciò che non è stato chiesto e non trasforma mai un dato ignoto in
  un valore). Gli esiti stanno in `cache` (`reliability:<giorni>`, `bootslow:<giorni>`, `startup_sig`). Le firme partono
  solo con `confirmed`, perché Windows può contattare i server dei certificati. Il verdetto dei dischi si calcola dal
  nucleo con le soglie di `health::Thresholds` e viaggia dentro `inventory_get` (`disk_verdicts`).
- **Monitor e interfaccia** (`monitor::extremes_of`, `monitor::to_csv`, `src/lib/treemap.ts`, `src/lib/motion.ts`): minimo,
  massimo e media si calcolano sui punti non decimati; il CSV lascia vuote le misure assenti; la mappa a blocchi è un
  layout «squarified» puro (testato per area proporzionale e assenza di sovrapposizioni); le animazioni leggono
  `data-anim` e `prefers-reduced-motion`, e Esc imposta per un attimo `data-motion="skip"`.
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
- **Un comando**: ramo in `Core::dispatch`, funzione in `src/app/*cmds.rs`, uso con `useCall`/`useAction`. Se cambia una struttura Rust:
  `COBALTO_AGGIORNA_TIPI=1 cargo test -p cobalto-core --lib bindings`.
- **Una modifica al database**: nuova voce in `MIGRATIONS`, mai ritocchi a `SCHEMA`.

## Pulizia profonda, punto di ripristino, arresti anomali, controlli (19-12-2026)

- `cleaner` è il motore di basso livello (scansione/eliminazione di cartelle con soglia di età, mai seguendo collegamenti,
  saltando i file in uso). `deepclean` decide **cosa** si può pulire: un catalogo chiuso di voci (Windows, browser, cache
  GPU, launcher) più le voci per singolo gioco. L'interfaccia sceglie solo tra identificatori del catalogo; i percorsi li
  decide sempre il programma, e il server ricalcola il catalogo a ogni richiesta (`clean_run`, `clean_game_run`).
- I giochi sono quelli rilevati dai launcher più quelli inseriti dall'utente (impostazione `user_games`, massimo 50);
  una cartella è accettata solo se assoluta, esistente, non un collegamento e non di Windows/di sistema/personale.
  Elenco nero di cartelle mai toccate (salvataggi, configurazioni, profili, screenshot, mod, account…).
- `restore` crea un punto di ripristino con `Checkpoint-Computer` (script `act_restorepoint.ps1`); le operazioni lo
  chiedono con la spunta «Crea prima un punto di ripristino» e **non partono** se la creazione fallisce.
- `crashes` legge dal registro eventi i codici di arresto (BSOD), i riavvii imprevisti, i reset del driver video e i dump;
  `tuning` confronta velocità dichiarata/effettiva della RAM e frequenza dello schermo con quelle supportate. Nessuno dei
  due modifica il sistema.
- `diagnostics` produce un rapporto di testo copiabile, con nome utente e nome del PC oscurati.

## Impostazioni per gioco (19-12-2026)

- `gametune` (puro, senza Windows): `pc_from` riassume il PC (scheda video con più memoria, thread, schermo), `recommend`
  applica regole a fasce (memoria video → livello di texture/qualità, CPU → voci legate alla CPU, risoluzione 4K abbassa di un
  livello, limite FPS = frequenza dello schermo) e restituisce anche le **ragioni**; `plan` cerca i file noti del gioco
  (Unreal, LoL, CS2) e confronta valore attuale e consigliato. `prepare`/`write_verified`/`restore_file` scrivono con
  controlli (solo le righe previste cambiano, scrittura atomica, rilettura, ripristino automatico).
- `nvidia`: riconoscimento della scheda NVIDIA, eseguibili del gioco, le due voci da cambiare a mano nell'app NVIDIA
  (`manual_settings`, solo testo), ricerca/apertura dell'app NVIDIA (`act_nvidiaapp.ps1`, `Get-StartApps`) e gestione della
  preferenza GPU di Windows (`act_gpupref.ps1`). Tutto passa per il trait `Runner`, quindi i test usano un driver finto.
  **Nessuna scrittura nel driver NVIDIA** (il profilo con NVIDIA Profile Inspector è stato rimosso il 20-12-2026).
- `app/gamecmds.rs`: comandi `gametune_plan`, `gametune_apply`, `nvidia_app` (find/open), `gpu_pref_apply`. Ogni modifica crea un backup
  (tipi `game_files`, `gpu_pref`; `nvidia_profile` esiste solo nei backup di versioni vecchie e non si ripristina) **prima** di scrivere; `optimizer_restore` li ripristina (History e scheda del gioco).
- `gametune_restore_all`: «Ripristina com'era prima». Raccoglie i backup attivi del gioco (esclusi quelli di salvataggio), per ogni file
  riporta il contenuto del backup più vecchio (un'unica scrittura per file); se il file è cambiato dopo Cobalto salva prima una
  **copia di salvataggio** (backup con `rescue: true`, escluso dal ripristino totale ma ripristinabile a parte). Per la preferenza
  GPU ripristina i valori in ordine inverso; i vecchi profili NVIDIA creati da versioni precedenti non vengono toccati e il passo lo dichiara.
- `nvtech` (puro): `gpu_caps` (requisiti NVIDIA dal nome della scheda; ciò che non si riconosce resta «non determinabile»),
  `scan_game` (ricerca in ampiezza, profondità ≤ 14, ≤ 200 000 voci, senza seguire collegamenti, di `nvngx_dlss/dlssd/dlssg.dll`,
  `sl.dlss/dlss_d/dlss_g/reflex.dll`), `read_versions` (script di sola lettura `filever`), `listed_techs` (elenco Reflex di NVIDIA
  copiato il 19-12-2026 + guida Epic per Fortnite, solo per nome esatto), `dlss_recommendation` (modalità secondo risoluzione e
  obiettivo, con scala di rendering NVIDIA), `techs` (una scheda per tecnologia con stato, prove e consiglio). Comandi:
  `nvidia_overview`, `nvidia_games` e il campo `nv_tech` di `gametune_plan`. Un «non trovato» non dichiara mai «non supportato».
- Interfaccia: `src/pages/Games.tsx` (elenco e pagina del gioco con i due tasti), `src/components/GameSheets.tsx` (finestre
  «Ottimizza» e «Ripristina»), `src/components/GameTune.tsx` (schede di dettaglio), `src/components/NvTech.tsx` e `src/pages/Nvidia.tsx`.
  Stile Apple in `styles/tokens.css` + `styles/app.css`; `Notice fold` mette le spiegazioni lunghe dietro un titolo.
- Hub (stile Apple TV): `src/nav.tsx` definisce le quattro schede della barra in alto (`TABS`: Home, Giochi, Il mio PC, Altro; Diagnosi appartiene alla Home, NVIDIA ai Giochi) e
  a quale scheda appartiene ogni pagina; `src/App.tsx` disegna barra, selettore PC e briciola «‹ …»; `src/pages/Hub.tsx` sono le pagine a
  riquadri «Il mio PC» e «Altro»; `src/components/StatusHero.tsx` è la scheda «Stato del PC» della Home (anello, passi del controllo con stato
  vero per ognuno); `src/components/FixAll.tsx` + `src/lib/bulk.ts` sono «Sistema N cose» (solo livelli A/B, annullabili, senza permessi che mancano);
  l'intensità delle animazioni è `anim` (`vivid`/`calm`, impostazione salvata, attributo `data-anim` sull'elemento radice); `src/components/Shelf.tsx` ha gli elementi condivisi (`Hero`, `Poster`, colore stabile per gioco calcolato
  dal nome, stato «Ottimizzato / Da ottimizzare / Aperto ora»). Percorso `#/games/<id>/ottimizza` apre la finestra «Ottimizza» senza
  applicare nulla da sola. Nessun comando nuovo del nucleo: l'hub legge gli stessi dati di prima.

## Diagnosi («Perché il PC laggia?»)
- `crates/cobalto-core/src/verdict.rs` non misura nulla di nuovo: smista i controlli di salute esistenti (`HealthReport`) e l'ultima partita
  registrata (`Diagnosis` di `diagnose.rs`) in tre cause: **wear** (`hw_disk_health`, `hw_smart_predict`, `hw_ssd_wear`, `hw_disk_errors`,
  `hw_whea`, `hw_crashes`), **fixable** (temperature, piano di alimentazione, RAM/CPU, spazio, tipo di disco, driver, dispositivi con errori,
  più le ipotesi «supportate» della partita) e **limit** (ipotesi `gpu_limit`, `cpu_limit`, `ram` della partita, più indizi statici).
- Regole: una causa è `supported` solo con una prova *reale* (misura o stato dichiarato da Windows/driver); una prova *possibile* o un
  indizio dà solo `possible`; `not_supported` solo se tutti i controlli rilevanti erano disponibili e a posto; altrimenti `unknown` con
  l'elenco di ciò che manca (`missing`). Una partita sotto i 120 s non viene usata. Se la partita mostra temperature alte, i controlli di
  temperatura «a riposo» non vengono ripetuti. Gli indizi statici (8 GB di RAM o meno, ≤ 4 GB di memoria video, ≤ 4 thread, grafica
  integrata, CPU/scheda video di 8 anni o più) sono scelte di soglia dichiarate nel codice e non cambiano da soli il verdetto.
- Età: `cpu_generation` e `gpu_generation` ricavano generazione e anno **indicativo** dal nome del modello (Intel Core iX-NNNN, Ryzen, GeForce
  GT/GTX/RTX, Radeon RX); nome non riconosciuto → nessuna età. Non esiste (e non va aggiunta) una stima della «fine vita».
- Comando: `verdict_get` in `app.rs` (solo PC locale). Interfaccia: `src/pages/Diagnosis.tsx`, `src/lib/verdict.ts` (colori ed etichette),
  striscia in `Dashboard.tsx`. «Prestazioni di gioco» (registrazione) sta sotto la scheda Diagnosi.

## Cosa fare, Aggiornamenti, Manutenzione
- `solutions.rs`: `build(health, inv, diagnosi)` produce le **soluzioni** (`Solution{kind subito|manutenzione|hardware, title, why, details, route, severity, real, basis}`)
  dentro `Verdict.solutions`. Ogni regola parte da un controllo di salute segnalato (`temp_*`, `perf_ram`, `stor_media`, `hw_*`, `sw_*`), da un'ipotesi
  «supportata» dell'ultima partita (`gpu_limit`, `cpu_limit`, `ram`, `temperatures`) o da un dato dichiarato (RAM ≤ 8 GB, solo grafica integrata).
  Sensori assenti o dati mancanti non producono consigli. Le soluzioni con prova solo «possibile» hanno `real: false` e l'interfaccia scrive «da verificare».
  `basis` elenca i controlli usati: la Home non li ripete come avvisi a parte. Per la RAM `ram_details` aggiunge tipo, velocità, slot liberi e massimo
  dichiarato dalla scheda madre. Un test controlla che i testi non contengano prezzi, marche o promesse di FPS.
- `updates_overview.rs` (comando `updates_overview`): una riga per BIOS, processore, scheda video, chipset, audio, rete, Windows. Solo lettura da inventario,
  ultima scansione driver e controlli di salute. Giudizio ("da controllare") solo per scheda video e Windows, con le stesse soglie del punteggio; i driver forniti
  da Windows (Microsoft) non hanno data utile e non si giudicano. `CpuInfo.microcode` è letto dal registro (`Update Revision`) e mostrato senza giudizio.
  Il modello da cercare viene dal PC (se è un prodotto finito) o dalla scheda madre; i segnaposto del produttore («System Product Name»…) sono scartati.
- `maintenance.rs` (comandi `maintenance_get`, `maintenance_mark`, `maintenance_clear`): date inserite dall'utente, salvate come impostazioni locali `maint.<id>`.
  Voce mai segnata = nessun promemoria. Le date prima del 2000 o nel futuro sono rifiutate.
- Interfaccia: `components/Solutions.tsx` (lista con prove su richiesta), `pages/Updates.tsx`, `pages/Maintenance.tsx`. `NavItem.hidden` nasconde dalla pagina a riquadri
  «Driver & Windows», che resta raggiungibile da Aggiornamenti («Elenco completo dei driver»). Il logo (`HeroArt`) è l'immagine `logo.svg` trasparente dentro ogni scheda in evidenza.

## Arresti anomali: guida «Come risolvere» (20-12-2026)

- `crashes::fix_plan(&CrashReport, is_admin) -> FixPlan{steps, suspects, caveat}` è una funzione pura (testata senza Windows). Gli **indizi** (`Suspect`) contano, per area
  (scheda video, driver, RAM, disco, alimentazione/hardware, BIOS), quante segnalazioni puntano lì: un codice può contare per più aree, i riavvii improvvisi contano come
  «alimentazione e hardware», i reset del driver video come «scheda video». I **passi** (`FixStep{id, kind, title, why, how, caution, action}`) compaiono solo se i dati
  li giustificano e sono ordinati: prima quelli che valgono sempre (amministratore se manca, aggiornamenti), poi quelli specifici per numero di indizi, poi il dump (se
  esistono minidump) e «se dopo tutto continua». Se non c'è nessun arresto il piano è vuoto.
- Ogni azione punta a qualcosa che esiste: `route` (pagine di Cobalto `#/updates`, `#/integrity`, `#/storage`, `#/monitor`), `setting` (solo `memory_diagnostic`, già nell'elenco
  chiuso di `open_windows_setting`), `elevate` (`restart_elevated`) o uno dei tre interventi eseguiti da Cobalto (`winupdate`, `sfc`, `power_plan`, vedi sotto). Un test controlla che nessun
  passo abbia azioni diverse. Il testo non nomina mai un colpevole. `fix_plan` riceve un `FixContext{is_admin, high_perf_offered}`: il passo del piano di alimentazione compare solo se
  l'Ottimizzazione lo proporrebbe davvero (PC fisso, piano presente e non già attivo).
- `crashes_scan` aggiunge `plan` alla risposta (`is_admin` dal processo). I passi segnati «L'ho fatto» sono nell'impostazione locale `crashfix_done` (`id:ms,id:ms`,
  validata: solo id noti di `crashes::STEP_IDS`, uno per passo, al massimo 300 caratteri). L'interfaccia (`src/lib/crashfix.ts`) conta gli arresti con data **successiva**
  all'ultimo passo segnato e lo dice con tre stati: «è presto» (meno di 7 giorni), «nessun arresto da allora» (con l'avviso che non prova nulla) e «continuano».
- Interfaccia: `components/CrashModal.tsx` (schede «Come risolvere» e «Cosa è successo»); il pulsante compare nel risultato «Arresti anomali» di Diagnosi, nelle voci di «Cosa fare»
  con `basis` `hw_crashes` e nel controllo in Home, solo su Windows e sul PC locale.
- **Interventi eseguiti dalla guida** (`src/components/FixPanels.tsx`, pannelli che si aprono nel passo; all'apertura leggono soltanto, nessuna modifica senza un clic e una conferma):
  - `WinUpdatePanel`: `updates_check` (su clic) → elenco → `updates_install{ids, confirmed, restore_point}`. Il nucleo (`cmd_updates_install`) richiede conferma, 1–20 GUID validi che
    compaiono nell'ultima ricerca (`State.updates`, per questo `UpdateItem` ha ora `id`), esclude firmware/BIOS/UEFI/microcodice (`updateinstall::is_firmware`, ripetuto nello script
    `act_winupdate.ps1` e in `src/lib/updates.ts`), richiede Windows e amministratore, crea il punto di ripristino se richiesto (se fallisce non parte) e lancia un thread. Un lavoro lungo alla
    volta: usa la stessa mappa `integrity_running` dei controlli di Windows (chiave `winupdate_install`). L'esito (`updateinstall::interpret`) è quello dichiarato da Windows per ogni
    aggiornamento (codici 2/3/4/5), salvato in `cache` (`winupdate:install`) e letto da `updates_install_get`; il riavvio è solo segnalato.
  - `SfcPanel`: `integrity_get`/`integrity_start` esistenti; `integrity_start` accetta ora `restore_point` per le riparazioni (creato prima; se non riesce la riparazione non parte).
    Il passo si segna «fatto» da solo solo a riparazione conclusa, non dopo il solo controllo.
  - `PowerPlanPanel`: `optimizer_scan` → azione `power_plan` con destinazione `optimizer::HIGH_PERF` → `optimizer_apply` (backup e ripristino già esistenti) e `optimizer_restore`.
- **Guida agli arresti, un passo alla volta** (`CrashModal`): ogni passo ha un'intestazione cliccabile (`.cfix-head`, `aria-expanded`) e si apre un passo alla volta; di base il primo non ancora segnato come fatto. «L'ho fatto» porta al passo successivo non fatto; un intervento che riesce (`autoMark`) tiene aperto il suo passo, così l'esito resta leggibile. Il pulsante che mostra il pannello di un intervento diventa «Nascondi» (secondario).
- **Home**: il riquadro «Cosa fa Cobalto, in tre punti» è compatto (una riga) con «Mostra i tre punti» e «Ho capito» (`home_intro_dismissed`); la striscia «Perché il PC laggia?» mostra le tre etichette solo se il verdetto non è «Dati insufficienti» (in quel caso mostra la frase di `detail`).
- **Stato dei dischi**: `src/lib/disks.ts` traduce lo stato di Windows (Healthy/Warning/Unhealthy/Unknown → Sano/Avviso/Non sano/Sconosciuto; un valore sconosciuto resta com'è e neutro; «Avviso» è giallo, non rosso).
- **Release**: nel workflow `build-windows` il job `release` parte solo su tag `v*` e dopo `core-linux` e `windows`; scarica l'artefatto `Cobalto-portatile`, controlla che ci siano exe, guida e `Licenze`, crea `Cobalto-portatile.zip` (cartella `Cobalto/` dentro) con `SHA256.txt` e lo allega con le note di `scripts/portatile/NOTE-RELEASE.md`. Se la Release esiste già (creata dal sito con quel tag) il job carica i file sopra e aggiorna titolo e note; altrimenti la crea (`gh release create --verify-tag`). Provato in sandbox solo nei passi di shell (zip, impronta, note): la parte con `gh` si vede solo al primo tag.
