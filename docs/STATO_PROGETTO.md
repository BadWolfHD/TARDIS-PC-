# Cobalto – Stato del progetto

Ultimo aggiornamento: 2026-12-19 (fine della prima sessione di sviluppo, svolta in un ambiente **Linux**, non su Windows).

Questo documento è la fonte di verità su ciò che esiste, ciò che è stato provato e ciò che **non** lo è stato.
Va aggiornato a ogni sessione. Se una funzione non è elencata come «verificata», va considerata non verificata.

## 1. Cosa è stato verificato davvero (in questa sessione)

| Area | Esito | Come |
|---|---|---|
| Nucleo Rust `cobalto-core` | **123 test superati, 0 falliti** (19-12-2026, dopo le nuove funzioni) | `cargo test -p cobalto-core --lib` su Linux |
| Interfaccia React/TypeScript | tipi corretti, **9 test superati**, build di produzione riuscita | `npm run typecheck`, `npm test`, `npm run build` |
| Interfaccia a schermo | 11 sezioni + tema chiaro del Dashboard osservate in un vero browser, nessun errore in console | Playwright + Chrome, collegato al nucleo reale tramite `examples/devbridge.rs` |
| Compilazione su Windows (GitHub Actions, 2026-12-19) | **riuscita**: 91 test del nucleo superati su Windows, sintassi di tutti gli script PowerShell corretta, guscio Tauri compilato, sensori C# compilati (0 errori), PresentMon 2.3.1 scaricato, installer NSIS e MSI prodotti | workflow `build-windows` (un test usava un percorso Linux ed è stato corretto) |
| Dati reali del sistema | CPU, RAM, dischi, processi letti dal sistema Linux del sandbox; le sezioni solo-Windows risultano onestamente «non disponibile» | devbridge |

Il punteggio di salute sul sandbox Linux è «Ottimo (dati parziali)» con copertura 40 %: sono misurabili solo
Prestazioni e Archiviazione; il resto non viene inventato né sottratto dal punteggio.

Modalità ibrida (19-12-2026): scelta della cartella dati accanto all'eseguibile, ripiego su AppData, creazione di tutte le
cartelle al primo avvio, estrazione dei componenti incorporati e generatore di `build.rs` sono coperti da test automatici su
Linux (99 test del nucleo + 1 del generatore). Il comportamento reale dell'exe su Windows va ancora provato (vedi §2).

Nuove funzioni del 19-12-2026 (pulizia profonda, giochi dell'utente, punto di ripristino, dettaglio arresti anomali, controlli
RAM e schermo, rapporto di diagnostica, nuova Dashboard): logica coperta da test automatici su Linux (percorsi sicuri, elenco
nero, età dei file, nessun tocco a cookie/password/salvataggi, validazione dei giochi inseriti, parsing e testi dei controlli,
oscuramento dei nomi nel rapporto) e interfaccia provata in un vero browser con risposte di Windows **simulate solo nel test**.

## 2. Cosa è scritto ma NON è mai stato eseguito (richiede un PC Windows)

- **Eseguibile ibrido** (`Cobalto.exe`): mai avviato su un Windows pulito. Da provare: creazione di `Cobalto-dati` accanto
  all'exe (Desktop, chiavetta, cartella di sola lettura → ripiego su `%LOCALAPPDATA%\Cobalto`), estrazione di PresentMon e
  sensori incorporati, avvio su un Windows 10 senza WebView2 (si conta sul messaggio di Tauri, non verificato).
- **Dati delle versioni precedenti**: l'app si chiamava TARDIS PC e salvava in `%LOCALAPPDATA%\TardisPC`; Cobalto non li
  riprende (nessun dato importante era stato creato).
- **Tutto il codice che parla con Windows**: gli script PowerShell in `crates/cobalto-core/src/scripts/` (inventario,
  driver, Windows Update, stabilità/WHEA, servizi, avvio automatico, app, azioni dell'Optimizer). Non sono mai stati
  eseguiti su un Windows reale. La **sintassi** è corretta (controllo del parser PowerShell in CI), ma questo non
  prova che restituiscano i dati giusti.
- **Guscio Tauri** (`src-tauri/`): compila in CI, ma l'app installata non è mai stata avviata. Il percorso
  `invoke("cobalto_call")` e l'evento `cobalto://sample` non sono stati provati in un vero WebView2.
- **Sidecar sensori** (`sidecar/CobaltoSensori`, C#/.NET 4.8 + LibreHardwareMonitorLib): compila in CI, mai
  provato su hardware. L'avvio da parte del nucleo (solo se l'app è amministratore e il componente è presente) è
  coperto solo dal test di ricerca del file, non dall'avvio reale.
- **PresentMon / FPS**: esiste il parser del CSV e la gestione del processo figlio (provati con un processo finto).
  Non è mai stato misurato un gioco vero. `scripts/fetch-presentmon.ps1` presume il nome dell'asset
  `PresentMon-<versione>-x64.exe` (da documentazione ufficiale), non verificato sul download.
- **Installer** NSIS/MSI: generati in CI ma mai installati né avviati; non è stato controllato che contengano i componenti
  opzionali (sensori in `resources/sensors`, PresentMon).
- **Stampa/salvataggio PDF del report** via `window.print()` di WebView2: provato solo l'HTML generato.
- **Rilevamento giochi**: Steam, Epic, Riot sono implementati; **GOG non è implementato**.
- **Pattern di log di League of Legends**: pattern generici curati a mano, mai confrontati con log reali di Riot;
  la diagnosi riporta solo evidenze trovate e dichiara «non determinabile» negli altri casi.
- **Sincronizzazione opzionale tra PC**: non implementata (esiste solo export/import manuale di un dispositivo,
  in sola lettura sul PC che importa).

- **Script nuovi di questa sessione**, mai eseguiti su Windows: `act_clean.ps1` (Cestino, cache Ottimizzazione recapito,
  `DISM /StartComponentCleanup`), `act_restorepoint.ps1` (richiede amministratore e Protezione sistema attiva; Windows
  consente un punto ogni 24 ore), `crashes.ps1` (eventi 1001/41/4101 e minidump), `displays.ps1` (P/Invoke di
  `EnumDisplaySettings`). Nomi di cartelle e processi dei launcher, dei browser e delle cache GPU sono scritti dalla
  documentazione e dall'esperienza, non confrontati con un PC reale.
- **Controllo RAM (XMP/EXPO)**: `Speed` e `ConfiguredClockSpeed` di WMI non sono coerenti su tutti i BIOS; il controllo
  propone, non afferma. **Arresti anomali**: il codice dà la categoria del problema, non il driver colpevole (nessuna analisi
  dei dump).
- **Pulizia dei giochi**: le cartelle di log/cache cercate per nome (`Logs`, `Cache`, `ShaderCache`, `Crashes`…) e
  `%LOCALAPPDATA%\<Gioco>\Saved\…` (stile Unreal) non sono state provate su giochi reali.

- **Impostazioni per gioco** (`gametune`, `nvidia`, `act_nvidiaapp.ps1`, `act_gpupref.ps1`): la logica Rust è provata con test
  (scrittura/rilettura/ripristino su file temporanei, formati e codifiche, driver finto) e l'interfaccia in un browser con
  risposte simulate. **Mai eseguito su Windows**: lettura/scrittura reale dei file di Fortnite/Valorant/LoL/CS2 (percorsi e nomi
  delle chiavi sono dalla documentazione e dai formati noti, non confrontati con un'installazione), registro delle preferenze
  GPU, ricerca e apertura dell'app NVIDIA (`Get-StartApps` con nome «NVIDIA app» + `explorer shell:AppsFolder\…`; il nome e l'apertura
  NON sono confermati su un PC reale). **Profilo del driver NVIDIA: rimosso il 20-12-2026** (con lo strumento di terze parti falliva su
  THE FINALS e Baldur's Gate 3, giochi già presenti nell'elenco programmi dell'app NVIDIA, e duplicava ciò che l'app NVIDIA fa in modo
  ufficiale). Cobalto mostra le due voci da cambiare a mano. Limiti noti: Steam Cloud/Riot/Epic possono riscrivere i file;
  CS2/LoL: qualità non scritta (significato non verificato); nessuna misura di FPS prima/dopo.
- **Ripristina com'era prima e tecnologie NVIDIA**: ripristino totale, copia di salvataggio e ricerca delle librerie sono provati con
  test su file temporanei (Linux). **Mai eseguiti su Windows**: lettura reale della versione dei file DLL (`filever`), riconoscimento
  del nome della scheda con nomi reali di Windows, il ripristino (nessun profilo NVIDIA, rimosso). L'elenco Reflex di NVIDIA è una copia del
  19-12-2026 (la colonna «Reflex Low Latency» della pagina non era leggibile: la lista è quella dei giochi nella tabella ufficiale);
  l'unico gioco con DLSS attribuito da fonte ufficiale è Fortnite (guida di Epic). Le regole su DLSS (modalità consigliata per
  risoluzione) sono scelte di Cobalto basate sulle scale di rendering pubblicate da NVIDIA, non misure. La versione 310+ della libreria
  indica la generazione DLSS 4, non che il gioco usi il modello transformer. Nessun test dell'aspetto su Windows reale.

## 3. Cosa è implementato (codice presente e coperto da test dove possibile)

Fase 1–2: architettura, design system (token scuro/chiaro, componenti, grafici SVG propri), 11 sezioni della barra
laterale con selettore PC sempre visibile, «Spiegazioni» (ex Learn Mode, ~38 voci + suggerimenti «nel tuo caso»).
Fase 3: database SQLite, dispositivi con ID univoco / nome / PSU manuale / note / storico, inventario hardware,
monitoraggio con finestre 5 min / 15 min / 1 h / sessione, punteggio di salute 0–100 con pesi e soglie
configurabili, distinzione problema reale / possibile anomalia / dato non disponibile.
Fase 4–5: Optimizer a livelli A/B/C/D (con backup prima della modifica, ripristino e rollback in caso di errore),
pulizia profonda (Windows, browser, GPU, launcher, singoli giochi anche inseriti dall'utente), punto di ripristino, dettaglio arresti
anomali, controlli RAM/schermo, rapporto di diagnostica copiabile, processi con classificazione, Archiviazione, Driver & Windows Update, stabilità (WHEA, arresti
anomali), Gaming Center, registratore di sessioni, League of Legends (diagnosi con evidenze e assistente di
riparazione progressivo), report di salute in HTML stampabile/PDF, registro di tutti i comandi eseguiti.
Dashboard semplificata (19-12-2026): un voto grande con una frase, categorie dietro «Dettagli», un'unica lista «Cosa fare ora»
(problemi, spazio recuperabile, impostazioni da controllare, miglioramenti sicuri; una riga = un pulsante), quattro riquadri in
tempo reale e dischi; sezioni facoltative scelte in «Personalizza» e ricordate. Finestre di conferma e suggerimenti «?» sono disegnati sul
<body> (prima potevano finire sotto le schede vicine). Verificati in un browser reale con dati simulati SOLO per la prova di
impaginazione; l'esito reale su Windows va ancora controllato.
Impostazioni per gioco (19-12-2026): ora nella pagina di ogni gioco, in «Giochi» (obiettivo fluidità/bilanciato/qualità,
ragioni dei valori, modifiche ai file riconosciuti con backup e ripristino, scheda dei valori a mano, preferenza GPU di Windows,
niente profilo del driver NVIDIA: rimosso il 20-12-2026, due voci da cambiare a mano nell'app NVIDIA). Vedi `SICUREZZA.md` e `ARCHITETTURA.md`.
Interfaccia stile Apple, ripristino e NVIDIA (19-12-2026): Home a tessere e menu a gruppi; sezione «Giochi» con pagina per gioco e due
tasti («Ottimizza per questo PC», «Ripristina com'era prima»); `gametune_restore_all` con copia di salvataggio delle modifiche fatte
dopo Cobalto; pagina «NVIDIA» e scheda NVIDIA nel gioco (supporto della scheda, librerie DLSS/Reflex trovate nei file del gioco,
elenco Reflex di NVIDIA, valori consigliati con spiegazione); zip «Cobalto-portatile» (exe + LEGGIMI + licenze) come artefatto della CI.
Diagnosi «Perché il PC laggia?» (20-12-2026): nuovo modulo `verdict.rs`, comando `verdict_get`, scheda «Diagnosi» nella barra e striscia in Home.
Risponde a «guasto o usura / limite della potenza / si sistema» con prove, dati mancanti e senza previsioni di fine vita. 17 test nuovi del nucleo
(179 in tutto), 3 dell'interfaccia (12 in tutto), prova in browser reale con 4 scenari simulati SOLO per l'impaginazione. Da controllare su Windows reale:
tutti i controlli di salute da cui dipende (dischi, SMART, WHEA, arresti anomali) sono scritti ma mai eseguiti su un PC vero; le soglie degli indizi
(8 GB, 4 GB di memoria video, 4 thread, 8 anni, partita di almeno 120 s) sono scelte mie, non misure.
Sensori avanzati, libreria aggiornata (20-12-2026, approvata dall'utente): LibreHardwareMonitorLib 0.9.4 → 0.9.6, che non usa più il driver WinRing0 (vulnerabile, CVE-2020-14979) ma
PawnIO. **PawnIO non è incluso e Cobalto non lo installa** (regola «niente driver da siti sconosciuti»): lo installa l'utente; senza, temperatura/consumi/frequenza della CPU e sensori della
scheda madre sono «non disponibili» e l'interfaccia lo dice (riga «Driver PawnIO» in Monitoraggio e Impostazioni → Sensori, con pagina ufficiale e comando winget; avviso su anti-cheat come FACEIT).
Il sensore dichiara `pawnio: true|false` sulla pipe (rilevamento del servizio/file: NON verificato su un PC reale). `scripts/check-sidecar.ps1` in CI avvia il sensore e controlla risposta,
uscita con l'app e cartella cancellabile (non blocca la build). Aggiunta alla lista dei siti apribili solo la pagina `github.com/namazso/PawnIO.Setup`. 215 test del nucleo.
Tutorial, aiuto e stile Apple TV (20-12-2026): tutorial di 5 schermate al primo avvio (impostazione `tutorial_done`, salvata solo
in locale; si salta, si rivede da Impostazioni o dal pannello «?»); pannello «Come funziona» per ogni pagina (`src/lib/help.ts`, testi
controllati uno a uno contro il codice, con un test che impedisce pagine senza spiegazione); navigazione da tastiera spaziale (`src/lib/spatial.ts`,
`tvnav.ts`: frecce, Invio, Esc = un passo indietro, `?` = aiuto; non interferisce con campi di testo e finestre aperte); effetto «focus»
da Apple TV (sollevamento, inclinazione e riflesso che seguono il mouse, rispetta «riduci movimento»). Corretta una frase falsa nella pagina Giochi
e nel README: GOG, EA e Ubisoft NON sono rilevati (solo Steam, Epic, Riot). Verificato in un browser reale (Playwright, dati del solo ambiente di prova):
primo avvio, Salta/Esc/Inizia con salvataggio, «?» su 16 pagine, frecce/Invio/Esc, effetto mouse, tema chiaro e finestra stretta. NON verificato
su un PC Windows reale (aspetto e fluidità dell'effetto su GPU diverse).
Chiusura pulita (20-12-2026): l'utente non riusciva più a cancellare le cartelle in cui aveva aperto Cobalto. Causa NON confermata su Windows; trovati due difetti reali nel codice che possono lasciare una cartella «in uso»:
(1) la sonda PowerShell persistente (`probe.ps1`, `while ($true)` con `$ErrorActionPreference = 'SilentlyContinue'`) non si fermava se Cobalto usciva, perché la scrittura su una pipe chiusa veniva ignorata, e ereditava come cartella di lavoro quella dell'exe; ora controlla il PID di Cobalto (`COBALTO_PARENT_PID`) a ogni giro, esce se la scrittura fallisce, e Cobalto imposta una cartella di lavoro neutra (temp) all'avvio;
(2) il programma dei sensori avanzati (solo se Cobalto gira da amministratore) usciva con `Environment.Exit` senza chiudere LibreHardwareMonitor, il cui driver poteva restare caricato con il proprio file nella cartella; ora chiama `Computer.Close()` prima di uscire. In più `Core::shutdown` (chiamato a `RunEvent::Exit`) ferma una registrazione PresentMon in corso. NON provato su Windows reale: né che questa fosse la causa né che il driver venga davvero scaricato; chiudere l'app con «Termina» da Gestione attività non esegue nessuna di queste protezioni. Corretta anche la frase «non resta nulla» in README e LEGGIMI.
Cosa fare, Aggiornamenti, Manutenzione e logo grande (20-12-2026): richiesta dell'utente di un programma meno prolisso e con soluzioni reali, anche non software.
Nuovi moduli `solutions.rs` (soluzioni Subito / Manutenzione / Hardware legate a una prova, dentro `verdict_get`), `updates_overview.rs` (comando
`updates_overview`: BIOS, processore, scheda video, chipset, audio, rete, Windows) e `maintenance.rs` (comandi `maintenance_*`, date inserite dall'utente).
Nuove pagine «Aggiornamenti» e «Manutenzione», «Cosa fare» in Diagnosi e in Home (3 righe di default), logo 46 px nella barra e grande e trasparente nelle schede,
testi delle intestazioni accorciati. 33 test nuovi del nucleo (212 in tutto) e 12 dell'interfaccia; prova in browser reale (uitest2-6) con risposte simulate SOLO per
l'impaginazione. Da controllare su Windows reale: (1) la lettura del microcode dal registro (`Update Revision`, decodifica scelta da me: metà alta o bassa a 32 bit,
mostrata solo come informazione); (2) il riconoscimento dei driver «di Windows» dal campo produttore/editore; (3) il testo «Kernel-Power» nelle prove degli arresti
anomali, da cui dipende il consiglio sull'alimentatore; (4) slot liberi e massimo di RAM, letti da `Win32_PhysicalMemoryArray` (alcuni portatili li dichiarano male);
(5) le soglie degli indizi (8 GB di RAM, scheda video integrata) e dei promemoria (6 e 12 mesi) sono scelte mie, non misure. Le indicazioni «Come si fa» della
Manutenzione sono consigli generali scritti a mano, non dipendono dalle misure del PC.
Interfaccia a hub, stile Apple TV (19-12-2026): barra in alto con pulsanti a pillola al posto del menu laterale; Home con grande scheda in
evidenza (gioco da ottimizzare o messaggio sulla salute), locandine dei giochi, «Cosa fare ora» e riquadri; voto 0–100 dentro il tondo della
scheda (apre il dettaglio); «Il mio PC» e «Altro» come pagine a riquadri; «Giochi» a locandine. Solo interfaccia: il nucleo Rust non è cambiato
(162 test del nucleo e 9 dell'interfaccia superati, build di produzione riuscita, prova in un vero browser in tema scuro e chiaro con risposte
simulate SOLO per la prova di impaginazione). Da controllare su Windows reale: aspetto e scorrimento con schermi diversi e con scala del 125–150 %.
Rinomina in Cobalto con logo nuovo e originale (cristallo blu cobalto con linea di battito); eseguibile unico ibrido
(niente installazione, cartella dati creata da sola accanto all'exe, componenti incorporati).
Fase 6–7 (parziale): test automatici, script di build, workflow CI, icone generate dal logo originale.

## 4. Regole di sicurezza rispettate dal codice (impegni del brief)

Nessuna telemetria né invio di dati; nessun dato hardware simulato; ogni pulsante esegue un'azione reale o è assente;
nessun BIOS aggiornato in automatico; nessun driver scaricato (si apre solo il sito ufficiale del produttore, da una
lista di domini consentiti); nessun processo essenziale terminato in automatico; nessuna cancellazione di dati personali,
account o impostazioni di gioco; nessuna funzione di sicurezza finta (si legge lo stato reale di Defender, firewall, UAC,
Secure Boot, Windows Update). Dettagli in `SICUREZZA.md`.

## 5. Prossimi passi consigliati (in ordine)

1. (Fatto per l'installer) Il workflow `build-windows` compila il guscio, prova il nucleo e controlla la sintassi degli script su
   Windows, e ora produce anche l'eseguibile unico `Cobalto.exe`. Da fare: provarlo su un PC reale (vedi §2).
2. Installare su un PC Windows reale e controllare, sezione per sezione, che i dati mostrati corrispondano a Gestione
   attività / Informazioni di sistema. Correggere gli script che restituiscono errori (il «Registro comandi» in
   Impostazioni → Privacy e trasparenza mostra l'esito di ognuno).
3. Compilare il sidecar sensori e verificare le temperature con un altro strumento (es. HWiNFO).
4. Registrare una sessione di gioco con PresentMon e verificare i tempi dei frame.
5. (Fatto) L'impronta SHA-256 di PresentMon 2.3.1 è fissata in `scripts/presentmon.expected.sha256`; va aggiornata a ogni cambio di versione.
6. Provare su un PC con scheda NVIDIA il tasto «Apri app NVIDIA» (compare solo se la trova) e controllare che le due voci indicate
   corrispondano a quelle dell'app NVIDIA.
7. Firma del codice dell'installer (senza firma Windows SmartScreen mostrerà un avviso).

## Nuova Home: capire cosa va e cosa no, e sistemare da Cobalto (20-12-2026)
Cambio di rotta richiesto dall'utente: Cobalto era troppo centrato sui giochi; la Home ora serve prima di tutto a capire lo stato del PC e a sistemarlo, e i giochi (LoL, Genshin, ecc.) stanno in fondo e nella scheda «Giochi».
- **Barra a quattro voci**: Home · Giochi · Il mio PC · Altro. «Diagnosi» si apre dalla striscia «Perché il PC laggia?» e da un riquadro della Home; «NVIDIA» dalla pagina Giochi.
- **«Controlla il PC»**: sette passi, ognuno una chiamata vera al nucleo (`inventory_refresh`, `health_get`, `verdict_get`, `optimizer_scan`, `clean_scan`, `tuning_scan`, `maintenance_get`; gli ultimi due solo su Windows e con «Consigli e pulizia» attivo). Un passo passa a «fatto» solo quando la chiamata è finita; se fallisce compare «!» con il motivo e la frase sotto il titolo lo dichiara. Nessun ritardo finto.
- **«Cosa non va»**: problemi misurati, consigli, pulizia (apre la pulizia profonda, che resta con la sua conferma), suggerimenti RAM/monitor e interventi dell'Ottimizzazione. «Sistema» riusa la stessa conferma e lo stesso ripristino di prima. «Sistema N cose» compare con almeno due interventi di livello A/B, annullabili e che non richiedono permessi mancanti; mostra l'elenco, chiede conferma, applica uno alla volta e riporta l'esito di ognuno (il punto di ripristino di Windows si chiede una volta, alla prima). Per i problemi hardware non ci sono pulsanti: c'è la spiegazione.
- **Spazio non più vuoto**: «Cosa va bene» (controlli misurati e a posto), processi più attivi, CPU/RAM/GPU/temperatura dal vivo e dischi sempre in pagina, su due colonne da 1100 px in su. I processi non si chiudono da qui.
- **Animazioni**: anello con radar durante il controllo, alone a controllo finito, comparsa dei passi e delle righe, «+N» accanto al voto quando un intervento o un controllo lo fa salire davvero (confronto tra due letture vere). Impostazione `anim` (vivaci di default, sobrie a scelta); `prefers-reduced-motion` le ferma.
- Verifiche: 207 test del nucleo (il test delle impostazioni ora copre `anim`), 29 dell'interfaccia (nuovo `bulk.test.ts`), tsc e build di produzione puliti, prova in un vero browser con risposte simulate SOLO per l'impaginazione (nuove prove: controllo con passi che avanzano, passo fallito dichiarato, «Sistema N cose» con conferma prima di applicare).
- **Non verificato su Windows reale**: tempi del controllo (la pulizia può richiedere qualche secondo), aspetto con schermi e scale diverse, effetto visivo delle animazioni sul tuo monitor, comportamento di «Sistema N cose» con interventi veri. Non implementato: «Aggiorna firme» di Windows Defender (era nell'anteprima, non nell'app).

## Italiano ovunque, tutorial animato, nome Cobalto più presente (20-12-2026)

- **Testi in inglese tolti.** L'avviso di PresentMon («requires elevated privilege…») veniva mostrato com'era: ora `session.rs` lo traduce (`it_presentmon`, `pick_presentmon_note`; un «error» vale più di un «warning»). Un messaggio che non riconosce non viene spiegato a caso: viene citato e dichiarato «in inglese». Test: `presentmon_messages_are_shown_in_italian`.
- **Nomi in italiano:** «Learn Mode» → «Spiegazioni», «PC Optimizer» → «Ottimizzazione» (interfaccia, testi di aiuto, messaggi del nucleo, README, `LEGGIMI.txt`); «Download/Upload» nei grafici → «In ricezione/In invio». Restano in inglese solo i nomi propri e i valori che i programmi di terze parti mostrano con quel nome (es. impostazioni NVIDIA, «overlay» spiegato come «sovrapposizioni a schermo»).
- **Marchio animato** (`src/components/Logo.tsx`): `CobaltoMark` (cristallo + linea del battito come SVG, tre modalità), `Wordmark` (lettere che salgono), `BrandSignature` (nome grande in fondo alla Home con la frase sulla riservatezza). Usato in avvio, barra in alto (il battito si ripete **solo** mentre Cobalto sta davvero raccogliendo dati), schede in evidenza e tutorial.
- **Tutorial rifatto** (`Help.tsx`): apertura con il cristallo che si compone, battito che si disegna e nome a lettere; il cristallo resta sullo sfondo e ruota a ogni passo; le schermate entrano da destra (o da sinistra tornando indietro); il battito in basso è la barra di avanzamento (un picco per schermata, cliccabile e con etichette per gli screen reader). Geometria del battito testata (`ecg.test.ts`).
- **Animazioni:** tutto sotto `data-anim="vivid"`; con «Sobrie» e con «riduci movimento» di Windows non si muove nulla (verificato nel browser di prova).
- **Non verificato su Windows reale:** resa e fluidità delle animazioni sul tuo schermo; il tutorial su finestre molto piccole; la traduzione di messaggi di PresentMon diversi da quelli noti (resta citato in inglese).
- **Non fatto:** selettore della lingua inglese (da decidere: vedi proposta nella conversazione).

## Per far durare il PC: storico, controlli di Windows, spazio, guide di cura (20-12-2026)

Quattro pagine nuove (gruppo «Il mio PC», riga «Per far durare il PC» nella Home) e una Home più accogliente. Tutto resta sul PC; nessun dato esce.

- **Nel tempo** (`history.rs`, tabella `history`): registra, solo mentre Cobalto è aperto, temperatura CPU/GPU **a riposo** e **sotto sforzo** (finestre di 10 minuti con carico basso/alto, almeno l'80 % dei campioni con sensore; al massimo una voce l'ora), usura dei dischi (quella dichiarata dal disco), spazio libero dei volumi, salute e cicli della batteria, tempo di avvio di Windows (evento 100 di Diagnostics-Performance). Conserva 400 giorni. Giudizi onesti: la temperatura sotto sforzo non viene mai giudicata (dipende dal carico); la temperatura a riposo segnala «da guardare» solo con almeno 6 misure in entrambi i periodi (ultimi 30 giorni contro i 90 prima), almeno 14 giorni di storia e +6 °C, e dice sempre che Cobalto non misura la stanza. Nessuna previsione di «fine vita». «Cancella lo storico» chiede conferma.
- **Salute della batteria** (`battery.rs`, `battery.ps1`): capacità attuale / capacità di progetto (WMI), limitata a 100 %; oltre il 115 % il dato è giudicato incoerente e non viene mostrato come salute. Fasce 80 % e 60 %.
- **Controlli di Windows** (`integrity.rs`, `integrity.ps1`, `act_integrity.ps1`): controllo rapido e completo dell'immagine (DISM `-CheckHealth` / `-ScanHealth`), `sfc /verifyonly`, `chkdsk` senza `/f`, tutti in sola lettura e solo da amministratore; la prova della RAM apre `mdsched.exe` di Windows (chiede il riavvio, che decide l'utente). Un codice SFC diverso da zero è «da leggere», non «danneggiato». Le **riparazioni** (`-RestoreHealth`, `sfc /scannow`) si offrono solo dopo che un controllo le ha proposte e partono solo con conferma. Un solo lavoro alla volta, in un thread; l'esito resta salvato e la pagina lo rilegge ogni 4 s.
- **Fai spazio** (`tidy.rs`, `act_trash.ps1`): file grandi (≥ 100 MiB, i 40 più grandi) in Download e Desktop; doppioni (≥ 1 MiB) in Download, Documenti, Desktop, Immagini, Video, Musica e nella cartella OneDrive: per dimensione, poi impronta dei bordi, poi SHA-256 completo. Salta collegamenti simbolici, file nascosti/di sistema, `node_modules`, `.git`, `AppData`. Nulla si cancella da solo: l'interfaccia manda gli id della ricerca (mai percorsi), il nucleo li ricontrolla (file ancora uguale per dimensione e data, dentro le cartelle cercate, **almeno una copia di ogni gruppo resta sempre**) e sposta **nel Cestino**, non in cancellazione definitiva. Programmi pesanti (≥ 300 MB, esclusi i componenti condivisi) senza dire «inutilizzati»; pesi nascosti (Windows.old, `hiberfil.sys` con la guida di `powercfg`), solo desktop per l'ibernazione.
- **Guide di cura** (`care.rs`, in Manutenzione): otto schede (polvere, pasta termica, batteria, ciabatta con protezione, flusso d'aria, backup, dischi, spegnimento) con *quando*, *come*, *serve davvero?* con un livello di prova dichiarato (solida / ragionevole / limitata) e *cosa fa e non fa Cobalto*. La pasta termica è «limitata» e dichiarata regola pratica. Promemoria nuovi: «Ventole e filtri» (ex «Polvere») e «Controllo batteria» (solo portatili).
- **Home più accogliente:** saluto in base all'ora, frase che spiega il voto, scheda «Cosa fa Cobalto, in tre punti» (si chiude con «Ho capito», impostazione `home_intro_dismissed`), sottotitoli sotto ogni sezione, riga «Per far durare il PC» con badge «N da guardare» / «N da rifare».
- Nel nucleo: nuovi comandi `care_guides`, `tidy_scan`, `tidy_extras`, `tidy_trash`, `history_get`, `history_clear`, `battery_get`, `integrity_get`, `integrity_start`; `open_windows_setting` accetta anche `apps`, `startup_apps`, `memory_diagnostic`.
- **Verifiche fatte:** 250 test del nucleo, 36 dell'interfaccia, tsc e build di produzione puliti; prova in un vero browser (Home, Nel tempo, Controlli con conferma di riparazione e senza permessi di amministratore, Fai spazio con selezione e conferma, Manutenzione con guide, finestra stretta, tastiera). Le risposte simulate servono solo a verificare l'impaginazione e i flussi.
- **Non verificato su Windows reale (codice scritto, mai eseguito):** tutti i nuovi script PowerShell (WMI batteria, evento di avvio, DISM, SFC, chkdsk, Cestino); `mdsched`; il comportamento del Cestino con file più grandi del Cestino stesso; le temperature a riposo/sotto sforzo con sensori veri (dipendono da PawnIO); l'aspetto e le animazioni sul tuo schermo.
- **Soglie che sono scelte di progetto, non regole assolute:** +6 °C e 14 giorni (temperatura a riposo), fasce batteria 80 % / 60 %, usura ≥ 1 punto al mese, avvio più lento se +25 % e +10 s, spazio libero 10 % / 15 %, file grandi 100 MiB, doppioni 1 MiB, programmi 300 MB.
- **Volutamente non fatto:** pulitori di RAM o registro, deframmentazione degli SSD, overclock o undervolt automatici, scaricamento di driver, previsioni di fine vita. Resta una proposta: chiusura di processi scelti dall'utente con conferma, selettore dell'inglese.

## Idee prese da programmi simili (20-12-2026)

Dopo aver guardato come lavorano altri programmi (Gestione PC, CapFrameX, HWiNFO, WizTree, Hard Disk Sentinel, Autoruns, iStat Menus), sono state aggiunte solo le idee compatibili con i vincoli del progetto (nessun dato inviato fuori, nessun valore inventato, nessuna previsione di fine vita).

- **Stabilità di Windows** (`reliability.rs`, `reliability.ps1`, in «Nel tempo»): legge l'indice di affidabilità che Windows calcola da solo (`Win32_ReliabilityStabilityMetrics`, 1–10) e i suoi registri (`Win32_ReliabilityRecords`): guasti di programmi, di Windows (schermata blu, spegnimento anomalo) e installazioni, degli ultimi 7–90 giorni (30 predefiniti). Un indice 0 è un buco, non un valore. Se Windows non tiene questi dati (compito pianificato disattivato o criteria di gruppo) la scheda dice «non disponibile» con il motivo. I giorni in cui un guasto e un'installazione coincidono sono segnalati con la frase «stesso giorno non vuol dire che c'entrino».
- **Cosa rallenta l'avvio** (`bootslow.rs`, `bootslow.ps1`): legge le segnalazioni di Windows (Diagnostics-Performance, eventi 101/102/103) e le raggruppa per nome: quante volte, secondi persi in media e nel caso peggiore. Cobalto non misura nulla di suo e non dice «disattiva»: per i programmi rimanda a «Avvio automatico»; driver e servizi di Windows non vanno toccati.
- **Firme digitali all'avvio** (`signatures.rs`, `startup_sig.ps1`, in Ottimizzazione → Avvio automatico): per gli eseguibili delle voci di avvio (al massimo 80) mostra «Firmato da…», «Non firmato», «Firma non valida» o «Non verificabile». Windows per verificare una firma può contattare i server dei certificati, quindi il controllo parte **solo dopo una conferma esplicita** (`startup_signatures_run` con `confirmed`), mai da solo. «Non firmato» è un'informazione neutra, non un giudizio di pericolo. VirusTotal e simili non sono usati: avrebbero mandato file o impronte a un servizio esterno.
- **Sessioni di gioco: confronto prima/dopo** (`session.rs`, `src/lib/compare.ts`): due sessioni a confronto con la differenza relativa (meglio/peggio/simile), avviso se non sono dello stesso gioco, sovrapposizione di FPS e del frame time massimo al secondo. Aggiunti lo **0,1 % low** (solo con almeno 1000 frame) e la **quota di scatti** sul totale dei frame. Soglie di progetto: «simile» sotto il 3 % di differenza (o 2 °C per le temperature).
- **Monitor: minimo, massimo e media** (`monitor.rs`, `live_extremes`, `live_export_csv`): calcolati sui punti **non ridotti** (la riduzione a media nasconderebbe i picchi), con l'ora del picco; un sensore assente non compare e non entra nella media (nessuno zero inventato). «Azzera da adesso» riparte da zero senza cancellare nulla. «Salva in CSV» scrive in `esportazioni/` un file per Excel italiano (separatore «;», virgola decimale, celle vuote per le misure mancanti).
- **Fai spazio / Archiviazione: mappa a blocchi** (`src/lib/treemap.ts`, componente `Treemap`): l'area di ogni blocco è proporzionale allo spazio realmente misurato nella cartella analizzata (stessa analisi in sola lettura di prima, limite di 25 s); cliccando una cartella ci si entra. Le voci non misurate entro il tempo non compaiono e la mappa lo dice.
- **Verdetto per disco** (`diskverdict.rs`): una fascia a colori e una frase per ogni disco, con le stesse soglie del punteggio (usura 80 % / 95 %, temperatura per tipo di disco, stato di salute di Windows, contatori di errori). Ciò che il disco non comunica è scritto («non comunica: usura») e non viene mai riempito. Nessuna stima di quanto durerà.
- **Animazioni con significato** (`src/lib/motion.ts`, solo con «Vivaci»; disattivate con «Sobrie» o «Riduci animazioni» di Windows): l'anello della salute si disegna all'apertura; il numero scorre dal valore di prima a quello nuovo **solo quando cambia davvero** dopo un controllo; i file scivolano via dalla lista solo dopo che il Cestino ha confermato lo spostamento; la mappa a blocchi compare in cascata. I passi del controllo restano quelli veri (nessuna barra finta). Un clic o Esc salta tutto.
- **Verifiche fatte:** 270 test del nucleo, 48 dell'interfaccia, tsc e build di produzione puliti; prova in un vero browser di Nel tempo (con e senza dati), Archiviazione con mappa e verdetti, Monitor con minimi/massimi/CSV, firme con conferma (nessuna chiamata prima del consenso), animazioni accese/spente con «Sobrie» e «Riduci animazioni», più tutte le prove precedenti. I dati di prova servono solo a controllare l'impaginazione.
- **Non verificato su Windows reale (codice scritto, mai eseguito):** `reliability.ps1`, `bootslow.ps1`, `startup_sig.ps1`; i nomi esatti delle fonti con cui `reliability::classify` distingue programmi, Windows e installazioni; i nomi dei campi degli eventi di avvio (c'è un ripiego sul testo del messaggio); la gestione delle date WMI; il controllo Authenticode; la quantità di dati di affidabilità che Windows ha davvero su un PC.
- **Soglie che sono scelte di progetto:** «simile» sotto il 3 % (2 °C per le temperature), 1000 frame per lo 0,1 % low, 80 % / 95 % di usura dei dischi, 80 firme al massimo per controllo, 40 voci nella mappa a blocchi.
- **Volutamente non fatto:** effetto Mica della finestra (solo Windows 11, non verificabile qui), avvisi residenti in stile iStat Menus (servirebbe un processo in background), importazione massiva di regole winapp2, pulitori di RAM e registro, pulsante «Boost» che chiude processi, previsioni di fine vita, VirusTotal. Restano proposte: chiusura di processi scelti dall'utente con conferma, selettore dell'inglese, «Aggiorna firme» di Defender, cartella `Licenze` nello zip.

## Arresti anomali: «Come risolvere» (20-12-2026)

Prima Cobalto contava le schermate blu e i riavvii improvvisi ma diceva solo cose generiche («controlla driver e BIOS»). Ora c'è una guida a passi (`crashes::fix_plan`, `CrashModal`).

- **Cosa fa:** per il caso dell'utente (3 schermate blu, 20 riavvii improvvisi, minidump presenti) propone in ordine: amministratore, aggiornamenti, temperature, alimentazione e cavi, BIOS/overclock/XMP, prova della memoria, file di sistema, lettura del dump, «se dopo tutto continua». I passi cambiano con i dati: con reset del driver video compare la reinstallazione pulita del driver; con codici sul disco compare la copia dei dati; senza arresti non compare nulla.
- **Onestà:** nessun passo dice quale componente sia guasto; le tre aree (indizi) sono conteggi, non una diagnosi. L'avvio rapido e le prove sull'alimentatore sono presentati come prove. Gli arresti dopo un passo segnato sono contati, ma «nessun arresto» non è mai detto «risolto».
- **Nessun pulsante finto:** ogni pulsante apre una pagina di Cobalto, la prova della memoria di Windows, il riavvio come amministratore o uno dei tre interventi qui sotto.
- **Verifiche fatte:** 277 test del nucleo (7 nuovi sul piano e sull'impostazione `crashfix_done`), 51 dell'interfaccia (3 nuovi), tsc e build puliti; prova in un vero browser con un piano reale calcolato dal nucleo per il caso dell'utente (nessuna chiamata prima del clic, 9 passi, «L'ho fatto», conteggio «è presto»/«continuano», azioni, schermo stretto, apertura da Diagnosi e da «Cosa fare»); tutte le prove precedenti.
- **Non verificato su Windows reale:** la lettura degli eventi (`crashes_scan`), l'avvio della prova della memoria e il riavvio come amministratore da questa guida; i nomi esatti delle voci di Windows nei testi (Opzioni risparmio energia, avvio rapido); l'estensione e la posizione dei file di dump (`C:\Windows\Minidump`).
- **Scelte di progetto (non regole assolute):** l'ordine dei passi, la soglia di 7 giorni per «è presto», il numero di indizi mostrati (5).

### La guida ora esegue gli interventi (20-12-2026, richiesta dell'utente: «dovrebbe farlo Cobalto, visto che lo do ad altre persone»)

Scelti dall'utente tra quattro proposte (l'avvio rapido è stato lasciato fuori): installare aggiornamenti, riparare i file di sistema, piano di alimentazione. Ognuno con conferma e ritorno al punto di prima.
- **Aggiornamenti** (`updateinstall.rs`, `act_winupdate.ps1`, `updates_install`, `updates_install_get`): cerca su clic, mostra l'elenco, installa **solo ciò che spunti** e che l'ultima ricerca ha mostrato, da Windows Update (server Microsoft). Preselezionati solo gli aggiornamenti di Windows, **non i driver**. **Firmware, BIOS/UEFI e microcodice non si installano mai** (regola nel nucleo, nell'interfaccia e nello script). Il PC non viene mai riavviato da Cobalto. Serve l'amministratore; punto di ripristino opzionale (se non riesce, non parte). L'esito è quello dichiarato da Windows per ogni aggiornamento; «riuscito con errori» non è un successo.
- **File di sistema**: controllo SFC (sola lettura) e, solo se Windows propone la riparazione, riparazione con conferma e punto di ripristino opzionale. Il passo si segna fatto solo dopo la riparazione, non dopo il solo controllo.
- **Piano «Prestazioni elevate»**: nuovo passo nella guida **solo se** l'Ottimizzazione lo proporrebbe (PC fisso, piano presente e non già attivo); presentato come prova (più consumi e calore); con «Torna al piano di prima».
- Un lavoro lungo alla volta (controlli di Windows e installazione condividono lo stato «in corso»). Le frasi «Cobalto non scarica né installa driver» sono state corrette (README, aiuto, Spiegazioni, LEGGIMI, SICUREZZA): ora dicono che non scarica driver dai siti dei produttori e che l'unica installazione possibile è da Windows Update, su scelta.
- **Verifiche fatte:** 285 test del nucleo (11 nuovi in totale per la guida), 53 dell'interfaccia, tsc e build puliti; prova in browser con risposte simulate: nessuna chiamata prima del clic, conferma prima di ogni modifica, driver e firmware non spuntati, installazione di soli 2 su 4, esito «tutti e 2», riparazione con punto di ripristino, piano con ritorno, senza amministratore (installa disattivato); tutte le prove precedenti.
- **NON verificato su Windows reale:** `act_winupdate.ps1` (API Microsoft.Update.Session: download, installazione, codici di risultato, EULA), il punto di ripristino prima di una riparazione, l'esito di SFC su un sistema danneggiato, l'effetto reale del piano «Prestazioni elevate» sugli arresti. I dati di prova servono solo a controllare i flussi.

### Critica di grafica, Release pubblica e Licenze (21-12-2026)
- **Critica dell'interfaccia** (richiesta dell'utente, schermate di prova a 1400 px in tema scuro): applicate tutte le proposte.
  - Stato dei dischi in italiano («Sano», «Avviso» giallo, «Non sano»; prima compariva «Healthy» e ogni valore diverso era rosso; anche in Il mio PC → Hardware); «C'è 1 consiglio» (era «Ci è»); «Tutti gli interventi» su una riga; riga «usura dichiarata» allineata.
  - Home: riquadro dei tre punti compatto (si espande a richiesta); striscia della diagnosi senza le tre etichette «Non so» quando i dati non bastano.
  - Guida agli arresti: un passo aperto alla volta con «Passo N di M», «Nascondi» al posto del secondo «Chiudi». Una prova ha trovato un difetto mio: dopo un intervento riuscito il passo si richiudeva e l'esito spariva; ora resta aperto.
  - Leggibilità: grigio tenue schiarito (contrasto ≥ 4,5:1 su tutte le superfici scure; prima 4,44:1 sulle più chiare), badge 12 px, chip 13 px.
- **Release**: il repository è pubblico (scelta dell'utente). Il job `release` del workflow pubblica `Cobalto-portatile.zip` + `SHA256.txt` quando si crea un tag `v*`. **Il tag NON è stato creato da me**: da questa sessione né `git push` dei tag né le API di scrittura sui riferimenti sono permessi; si crea dal sito (Releases → Draft a new release → tag `v0.1.0` → Publish) e il job completa la Release. Il job è provato solo nei passi di shell (zip, impronta, note), non con `gh` né su GitHub. Zip con cartella `Cobalto/`, note in italiano (`scripts/portatile/NOTE-RELEASE.md`): versione di prova, non firmata (SmartScreen), funzioni verificate solo in parte su PC reali.
- **Licenze** (`scripts/portatile/Licenze/`, copiata nello zip): testi ufficiali di PresentMon (MIT) e LibreHardwareMonitor (MPL-2.0, con i loro avvisi di terzi), `Componenti-di-terzi.txt` generato da `scripts/make-licenses.py` (238 componenti Rust e npm normali per Windows, testi raggruppati; 5 pacchetti non hanno un file di licenza dentro il pacchetto e sono elencati con la licenza dichiarata). **NON incluse**: le librerie che LibreHardwareMonitorLib porta con sé come pacchetti NuGet (i loro avvisi stanno nel file `THIRD-PARTY-NOTICES.txt` di LibreHardwareMonitor, non verificato che coincida con la 0.9.6); il driver PawnIO (non incluso) e WebView2 (di Windows).
- Il nome utente Windows dell'utente non compare più nei test (resta nella cronologia dei commit precedenti).
- **Aperto**: il codice di Cobalto non ha un file `LICENSE` (nel manifest `Cargo.toml` c'è `license = "MIT"`, ma senza testo né nome del titolare): la scelta è dell'utente. Eseguibile non firmato.

### Grafica e facilità d'uso: ricerca rapida, colori per sezione, Home più corta (21-12-2026)
Richiesta dell'utente: «miglioriamo l'app a livello grafico e di uso». Aree scelte: navigazione, Home, pagine più pulite, identità visiva.
- **Ricerca rapida** (`components/Palette.tsx`, logica in `lib/palette.ts` con 5 test): `Ctrl+K` (o `/`) da qualsiasi pagina, oppure il pulsante «Cerca» in alto. Trova tutte le sezioni (anche quelle che stanno solo dentro le pagine a riquadri), le voci di «Spiegazioni» e tre comandi (tema chiaro/scuro, aiuto della pagina, tutorial). Ignora maiuscole e accenti, riconosce sinonimi (`keys` in `nav.tsx`: «ssd» → Archiviazione, «lag» → Diagnosi…). Frecce, Invio, Esc.
- **Colori per sezione**: ogni voce di `nav.tsx` ha un `tone`; le icone dei riquadri e della ricerca usano quel colore (token `--t-*` in `tokens.css`), uguali nei due temi.
- **Stato sui riquadri** di «Il mio PC» («N da guardare» per Nel tempo, «N da rifare» per Manutenzione), solo da misure vere (`lib/navStatus.tsx`).
- **Home**: «Il mio PC» e «Per far durare il PC» uniti in un'unica griglia di 8 riquadri compatti (la Diagnosi resta raggiungibile dalla striscia «Perché il PC laggia?» e dalla ricerca); il cubo decorativo non passa più dietro l'anello del punteggio; «Processi più attivi» spostato nella colonna dei dati dal vivo.
- **Ottimizzazione**: ogni intervento mostra un solo livello («Sicuro», «Rischioso»…) al posto di lettera + etichetta, il pulsante «Applica…» o lo stato, e le note (annullabile, riavvio, amministratore) in una riga di testo invece di 4–5 etichette colorate; «Non si può annullare» resta in evidenza. Tolta la barra vuota del punto di ripristino fuori da Windows.
- **Monitoraggio**: «Chiudi…» dei processi è neutro e diventa rosso solo sotto il puntatore; assi dei grafici con valori tondi (`niceTop` in `charts.tsx`, 3 test: 2 MB / 1,5 MB / 1 MB / 512 KB invece di 666 KB).
- Stati vuoti con icona (Giochi senza giochi).
- Verifica: `npm run typecheck`, **63 test dell'interfaccia superati**, `npm run build`; schermate in Chromium (tema scuro e chiaro) con il nucleo reale via devbridge su Linux, nessun errore in console. Non provato su Windows né in WebView2.

### Nuova veste grafica «Cobalto in vetro» (21-12-2026)

Solo interfaccia: nessuna modifica al nucleo Rust, ai comandi, ai dati o alle funzioni. Stesso framework (React + CSS scritto a mano), nessuna libreria nuova.

- **Fogli di stile riorganizzati**: `app.css` (un unico file cresciuto a strati) sostituito da cinque file in ordine: `tokens.css` (colori, vetro, raggi, spaziature, caratteri, movimento, tema chiaro), `base.css` (testo, moduli, utilità, animazioni base), `shell.css` (barra laterale, barra in alto, pagina), `components.css` (schede, pulsanti, linguette, finestre, ricerca, aiuto…), `pages.css` (Home, Diagnosi e le altre pagine, tutorial).
- **Navigazione laterale** (`components/Sidebar.tsx`) al posto della barra a pillole in alto: pannello di vetro fluttuante con Cerca (Ctrl K), Home, Diagnosi e i gruppi Giochi / Il mio PC / Altro richiudibili (la scelta resta salvata; il gruppo della pagina aperta resta sempre aperto), Impostazioni e stato dell'ultima analisi in fondo. Sotto i 1100 px diventa una colonna di sole icone.
- **Barra in alto** ridotta a «‹ sezione superiore», nome o scelta del dispositivo (la tendina compare solo se i dispositivi sono più di uno) e aiuto «?».
- **Materiale**: sfocatura vera (`backdrop-filter`) solo sui livelli fluttuanti (barra laterale, barra in alto, finestre, ricerca, aiuto, avvisi); le schede usano un vetro simulato (sfumatura, bordo luminoso sottile, riflesso interno) senza sfocatura, per non pesare su WebView2. Quattro raggi (28/20/12/pillola), scala tipografica unica, niente etichette in maiuscolo, una sola curva di movimento.
- Linguette e scelte a segmenti hanno lo stesso aspetto; su finestre strette scorrono in orizzontale invece di andare a capo.
- Verifica: typecheck, **63 test superati**, build; schermate di tutte le pagine in tema scuro e chiaro a 1440, 1000 e 600 px; prova automatica di barra laterale (link e gruppi), ricerca, aiuto con Esc, linguette, dettagli degli interventi, frecce, tutorial: nessun errore in console. Non provato su Windows né in WebView2.
- Rifiniture: avvisi del tema chiaro in ambra/rosso/verde/blu chiari (prima risultavano grigio-marrone); pulsante principale disattivato in grigio leggibile; stati vuoti dentro le schede più bassi; «Ctrl K» nella ricerca laterale non si allarga più; «Non disponibile» nei valori grandi senza il «·» iniziale sulla riga sotto.
- «Prestazioni di gioco»: link in alto ed Esc tornano a «Giochi», come nella barra laterale (prima a «Diagnosi»; test aggiornato).

### Primo controllo solo su richiesta (21-12-2026)

- Alla prima apertura la Home non calcola né mostra voto, «Perché il PC laggia?», problemi e consigli: dice «Pronto per il primo controllo», l'anello resta vuoto («Non ancora controllato») e aspetta che la persona prema «Controlla il PC». I dati dal vivo (CPU, RAM, dischi, processi) restano visibili perché sono misure, non giudizi.
- Dopo il primo controllo la scelta resta salvata (`cobalto.home.checked` nella memoria dell'interfaccia, come il tema): alle aperture successive la Home mostra subito il voto come prima. Vale come già fatto anche un'analisi salvata in passato, così chi aggiorna l'app non rivede la schermata iniziale.
- Solo interfaccia: il nucleo non cambia (la chiave non passa da `settings_set`, che accetta solo un elenco fisso di impostazioni). Diagnosi e Report, se aperti a mano, calcolano come prima.
- Verifica: typecheck, 63 test, build; percorso in Chromium con il nucleo reale via devbridge: primo avvio senza voto → «Controlla il PC» → voto → riapertura con il voto, nessun errore in console.

### Menu a 5 voci (21-12-2026, fase 1 del progetto «Cobalto ti parla»)

- Menu laterale: Home, Giochi, Il mio PC, Strumenti e, in fondo, Impostazioni. I gruppi partono chiusi (si ricordano quelli aperti, chiave `cobalto.side.open`); quello della pagina aperta è sempre aperto. Nella colonna a icone (sotto 1100 px) solo le 5 icone.
- Nuova pagina a riquadri «Strumenti» (`#/tools`): Ottimizzazione, Controlli di Windows, Fai spazio, Manutenzione, Report. «Il mio PC» tiene Hardware, Monitoraggio, Archiviazione, Aggiornamenti, Nel tempo. «Altro» non c'è più: `#/more` apre Strumenti.
- Diagnosi fuori dal menu (Home, Ctrl+K, link indietro); Spiegazioni dentro Impostazioni (pulsante) e Ctrl+K; «Prestazioni di gioco» sta nei Giochi anche per Esc e la freccia indietro.
- Progetto e piano: `docs/superpowers/specs/2026-12-21-cobalto-assistente-design.md`, `docs/superpowers/plans/2026-12-21-cobalto-assistente.md`.

### Home «Cobalto ti parla» (21-12-2026, fase 2)

- La Home è una scheda sola: Cobalto dice una frase (scritta una parola alla volta; subito intera con le animazioni calme), mostra al massimo tre punti da sistemare e propone un solo pulsante: «Controlla il PC», «Sistema tutto», «Mostrami il primo» o «Controlla di nuovo». Accanto, 4 anelli dai voti reali per categoria: Velocità (→ Diagnosi), Spazio (→ Archiviazione), Protezione (→ Controlli di Windows), Componenti (→ Hardware); «—» se la misura manca.
- Sotto: «Prossima cosa» (manutenzione in scadenza, disco quasi pieno, aggiornamenti o riavvio in attesa) e «Questo mese» (spazio liberato e interventi applicati), mostrate solo se c'è qualcosa da dire; poi la striscia «Adesso» con CPU, RAM, scheda video e temperatura (→ Monitoraggio).
- «Fammi vedere» apre un pannello dal basso con tutto quello che prima stava in Home: «Perché il PC laggia?», cosa non va e soluzioni, cosa va bene, voto per categoria, dischi e processi. Esc chiude solo il pannello più in alto.
- Lo spazio liberato è contato dall'interfaccia sui risultati di pulizia, pulizia giochi, ottimizzazione e log di LoL (chiave `cobalto.freed`, massimo 500 voci); gli interventi del mese vengono dallo storico già esistente (`optimizer_history`), esclusa la chiusura dei processi. Nessuna modifica al nucleo.
- Verifica: typecheck, 85 test, build; in Chromium con il nucleo reale via devbridge: primo avvio → «Controlla il PC» → frase e anelli → «Fammi vedere» → Esc → riapertura; tema scuro e chiaro, 1440 e 900 px; nessun errore in console.

### Tutorial dal vivo (21-12-2026, fase 3)

- Il tutorial è il primo controllo fatto davvero: «Ciao, sono Cobalto» (passa da solo dopo ~3 s) → «Do un'occhiata al tuo PC?» con «Controlla» o «Più tardi» → gli stessi passi di «Controlla il PC», spuntati quando la chiamata finisce → voto e 4 anelli veri → giro del menu con una luce sulle 4 voci reali della barra laterale → «Andiamo» porta alla Home.
- «Più tardi» chiude senza controllare: la Home resta su «Ciao! Controllo il tuo PC?». Rivisto da Impostazioni dopo un controllo salta domanda e controllo e mostra il voto di adesso. Esc chiude sempre.
- I passi del controllo stanno in un solo posto (`src/lib/scanPlan.ts`, con test) usato da Home e tutorial; a controllo finito il tutorial avvisa la Home, che rilegge i dati da sola.
- Verifica: typecheck, 91 test, build; percorso intero in Chromium col nucleo reale (animazioni vivaci e calme; 1440, 900 e 600 px), anche col tutorial aperto sopra la Home; nessun errore in console.

### Testi più corti (21-12-2026, fase 4)

- Sottotitoli di pagina in 8 parole al massimo, raccolti in `src/lib/copy.ts`; un test ne controlla la lunghezza, insieme alle descrizioni del menu e dei riquadri.
- Sottotitoli delle schede e avvisi lunghi accorciati; le frasi tolte non spariscono: stanno nel pannello «?» della pagina (`help.ts`, sezione note). Le avvertenze di sicurezza (Cestino, file non toccati, chiudere il gioco, salvare prima di chiudere un programma) restano dove servono.
- Il «?» della Home descrive la Home nuova (frase, «Sistema tutto», anelli, «Fammi vedere», «Prossima cosa», «Questo mese», «Adesso»).
- Verifica: typecheck, 96 test, build; giro di tutte le pagine in Chromium senza errori in console.

### Le pagine parlano, il tutorial si anima (22-12-2026)

- Gaming, Ottimizzazione e Monitoraggio aprono con la voce di Cobalto (`PageVoice`): nome della pagina in piccolo, una frase dai dati veri, al più un pulsante che fa una cosa vera («Termina e analizza», «Apri l'ultima», «Misura una partita», «Mostrami il primo», «Chi la usa?»). Le frasi stanno in `src/lib/pageVoice.ts`, con test; il Monitoraggio non rimbalza attorno alle soglie (resta in avviso finché il valore non scende di 5 punti).
- Pulizia profonda e pulizia del singolo gioco: in testa «Posso liberare circa X» con «Pulisci…», che apre la stessa conferma di sempre.
- Monitoraggio: rete, dischi, minimi/massimi e sensori restano tutti, piegati sotto «Altri grafici e sensori».
- Dopo una pulizia o un intervento riuscito: spunta che si disegna, scintille e numero che sale («Ho liberato 2,1 GB»).
- Tutorial: luci di sfondo in movimento, scintille attorno al cristallo, anello che si riempie durante il controllo con una cometa, anelli del voto in sequenza coi numeri che salgono e un'onda, impulso sulla voce del giro, uscite delle scene e chiusura con zoom. Tutto spento con «Sobrie» e con «riduci movimento».
- Verifica: typecheck, 120 test, build; Chromium col nucleo reale e con dati Windows simulati solo nel browser di prova (pulizia fino all'esito, «Mostrami il primo» fino all'intervento applicato); tutorial a 1440, 900 e 600 px, vivaci e sobrie; nessun errore in console. Non provato su Windows.

### Revisione del codice (22-12-2026)
- **Corretto:** processi rimasti attivi dopo il tempo scaduto; scansione «in corso» per sempre se il salvataggio falliva; due lavori lunghi avviabili insieme; script sostituibili quando Cobalto è amministratore; errori nascosti (impostazioni non salvate, registro, avvio fallito senza messaggio); finestra vuota se una pagina si rompeva. Dettagli in `ARCHITETTURA.md` e `SICUREZZA.md`.
- **Difetto trovato generando i tipi:** il nucleo inviava il tipo dell'aggiornamento come `type`, l'interfaccia leggeva `kind`. Quindi **i driver risultavano preselezionati** nella guida agli arresti e in Driver la colonna «Tipo» era vuota. Le prove precedenti usavano risposte simulate con il nome giusto e non lo vedevano. Ora c'è un test da entrambe le parti.
- **Dipendenze:** Vite 8, Vitest 5, ESLint 10; `npm audit` senza segnalazioni. Serve Node 22.22.2 o successivo.
- **Verifiche fatte (Linux):** 297 test del nucleo, 60 dell'interfaccia, rustfmt, Clippy ed ESLint senza avvisi; 21 pagine aperte in un browser con il nucleo reale, senza errori; nucleo e guscio Tauri controllati dal compilatore per Windows (`x86_64-pc-windows-gnu`).
- **NON eseguito su Windows reale:** Job Object, cartella protetta e suoi permessi, messaggio di avvio fallito, apertura del client Riot senza privilegi. I test dedicati a Windows girano solo nella CI.
- **Unione con il ramo della grafica (22-12-2026):** 125 test dell'interfaccia, ESLint e build puliti; in Chromium col nucleo reale tutorial, primo controllo, «Fammi vedere», ricerca e 21 pagine senza errori in console.

### «Cosa ho fatto per te», colore a scelta, altre pagine che parlano (22-12-2026)

- Home: la scheda «Cosa ho fatto per te» apre la cronologia giorno per giorno (Oggi, Ieri, …) con pulizie e interventi veri, lo spazio liberato e quelli non riusciti segnati (`doneTimeline` in `src/lib/savings.ts`, con test). Le pulizie da ora annotano anche il tipo; quelle annotate prima restano come «Pulizia».
- Impostazioni → Aspetto: tema «Segui Windows» e colore d'accento (Cobalto, Viola, Acqua, Rosa). Restano in questo PC (localStorage): il nucleo accetta per il tema solo scuro o chiaro.
- Voce di Cobalto anche in Archiviazione (con «Fai pulizia» quando il disco si riempie), Aggiornamenti, Manutenzione e NVIDIA; se le versioni non si leggono lo dice invece di dire «tutto aggiornato».
- Chieste all'altra chat (nucleo): icona nell'area di notifica con avvisi, indicatore in gioco, modalità gioco con un clic, controllo automatico settimanale. La grafica arriva quando ci sono i comandi.
- Verifica: typecheck, lint, 139 test; Chromium col nucleo reale, tema chiaro/scuro e «Segui Windows» col cambio di Windows simulato.

### Icona, avvisi, indicatore in gioco, modalità gioco, controllo settimanale: nucleo e guscio (22-12-2026)
- Richiesta dell'utente dalla chat della grafica («Fai tutto»); le schermate le fa quella chat. Comandi: `gamemode_preview/start/stop/status`, `auto_check_get/set`, `overlay_set/status`, `notify_test`. Impostazioni: `tray_enabled`, `close_to_tray`, `notify_enabled`, `overlay_hotkey`, `overlay_corner`.
- Una sola copia aperta per eseguibile: riaprire Cobalto mostra quella già attiva; la copia da amministratore prende il posto di quella normale.
- **Verifiche fatte:** 307 test del nucleo, 2 del guscio; il guscio vero avviato su Linux con schermo virtuale: indicatore acceso e spento da comando e da scorciatoia, angolo giusto, comandi di modifica rifiutati alla sua finestra, chiusura che nasconde o esce secondo la scelta.
- **NON verificato su Windows reale:** icona e menu, notifiche e clic, trasparenza e mouse sopra un gioco, cambio di piano, istanza unica. L'indicatore non si vede nei giochi a schermo intero **esclusivo**: serve «finestra senza bordi».

### Interfaccia per icona, avvisi, indicatore in gioco, modalità gioco e controllo settimanale (22-12-2026)

- Impostazioni → «Icona e avvisi» (`src/components/BackgroundSettings.tsx`): icona vicino all'orologio, «resta lì alla chiusura» (spento e bloccato se l'icona è spenta), avvisi di Windows con «Prova un avviso», controllo settimanale (giorno e ora, riassunto dell'ultimo con «cose da guardare»), indicatore in gioco con scelta dell'angolo su uno schermo in miniatura e scorciatoia Ctrl+Shift+O (spenta di base, con l'errore del guscio se non si registra). Si apre anche da `#/settings/background` e dalla ricerca.
- Indicatore (`src/pages/Overlay.tsx`, rotta `#/overlay`): montato fuori da `AppProvider`, sfondo trasparente, solo letture consentite alla finestra (live, session_status, overlay_status); FPS durante una registrazione, CPU, GPU, RAM, temperature alte in arancione; niente pulsanti né animazioni.
- Modalità gioco in «Prestazioni di gioco» (`src/components/GameMode.tsx`): anteprima con spuntate solo le voci suggerite e l'avvertenza accanto alle altre, piano energetico, avviso di chiusura forzata prima della conferma; mentre è attiva dice cosa ha chiuso e «Termina» mostra il messaggio del nucleo.
- Navigazione dall'icona: evento `cobalto://navigate` ascoltato in App; `#/dashboard?scan=1` avvia il controllo una volta sola e poi l'indirizzo torna `#/dashboard`; `#/storage/clean` apre la pulizia anche a pagina già aperta.
- Testi in funzioni pure con test: `overlay.ts`, `gamemode.ts`, `background.ts`. Verifica: typecheck, lint, 151 test; Chromium col nucleo reale e risposte di Windows simulate (il ponte di sviluppo non ha icona, avvisi né indicatore). Niente è ancora provato su Windows.

### Home: riquadri con dati veri (22-12-2026)

- Richiesta dell'utente: sotto il riquadro principale la Home sembrava vuota. Scelta la strada A (nota in `docs/superpowers/specs/2026-12-22-home-riquadri-design.md`).
- `src/components/HomeTiles.tsx`: quattro riquadri cliccabili sotto il riquadro principale, visibili anche prima del primo controllo. **Il tuo PC** (scheda video, processore, RAM, sistema e da quanto è acceso → Hardware), **Dischi** (fino a 3 volumi fissi con barra, spazio libero totale → Archiviazione; segue «Personalizza»), **Giochi** (FPS medi dell'ultima partita registrata, oppure giochi trovati e negozi, oppure l'invito a registrare → Prestazioni di gioco), **Controllo settimanale** (giorno e ora e riepilogo dell'ultimo, oppure «Spento» con «Attivalo» → Icona e avvisi). Un PC importato mostra solo i primi due.
- Logica e testi in `src/lib/homeTiles.ts` con test: nomi accorciati, scelta della scheda dedicata con più memoria, adattatore di base ignorato, soglie dei dischi uguali alla scheda esistente, nessun FPS inventato.
- Griglia di tanti riquadri quanti sono (2 colonne sotto 1100 px, 1 sotto 640). Sopra 1600 px di finestra pagina, barra in alto e piè di pagina passano da 1180 a 1360 px.
- Nessun comando nuovo: `inventory_get`, `games_list`, `session_list`, `auto_check_get`. Verifica: typecheck, lint, test; Chromium con risposte simulate, tema scuro e chiaro, 1920/1280/1000 px. Non provato su Windows.
