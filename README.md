# Cobalto – diagnostica, monitoraggio e ottimizzazione del PC

App desktop per Windows (Tauri 2 + Rust + React/TypeScript + SQLite) per capire come sta davvero il proprio PC:
hardware, prestazioni, temperature, archiviazione, driver, Windows Update, sicurezza, giochi (con analisi dedicata a
League of Legends) e ottimizzazioni sicure e reversibili. Italiano per primo, tema scuro di default, tutto locale.

> **Stato onesto:** il nucleo e l'interfaccia sono testati e la compilazione su Windows riesce (vedi
> `docs/STATO_PROGETTO.md`), ma l'app è ancora in fase di prova su PC reali. Leggi lo stato prima di usarla su un
> computer importante.

## Come si usa: un solo eseguibile, niente installazione

1. Scarica **`Cobalto-portatile`** (uno zip con `Cobalto.exe`, una guida `LEGGIMI.txt` e le licenze; vedi sotto come ottenerlo), **estrai tutto** in una cartella tua (Desktop, una cartella, una chiavetta) e non aprire l'exe da dentro lo zip.
2. Fai doppio clic. Alla **prima apertura crea da solo** accanto a sé la cartella `Cobalto-dati` con tutto ciò che
   serve (archivio, backup, report, componenti opzionali). Non servono permessi di amministratore per partire.
3. Per **rimuoverlo del tutto**: chiudi Cobalto e cancella `Cobalto.exe` e la cartella `Cobalto-dati`. Cobalto non
   installa servizi, non crea voci d'avvio e non compare nell'elenco dei programmi. Se Windows dice che la cartella è
   «in uso», un programma di Cobalto è ancora attivo: vedi `LEGGIMI.txt` (Gestione attività, oppure riavvio).

Dettagli utili:
- Se la cartella accanto all'exe non è scrivibile, oppure l'exe sta in Program Files (versione installata), i dati
  vanno in `%LOCALAPPDATA%\Cobalto`.
- Le modifiche fatte con «Ottimizzazione» restano in Windows anche se cancelli la cartella: per annullarle usa prima
  *Ottimizzazione → Cronologia → Ripristina* (il file `LEGGIMI.txt` nella cartella dati lo ricorda).
- Richiede Microsoft WebView2 (già presente su Windows 11 e sulla maggior parte dei Windows 10 aggiornati).
- Senza firma digitale Windows SmartScreen può mostrare «app non riconosciuta»: *Ulteriori informazioni → Esegui comunque*.

## Come ottenere l'eseguibile

**Dalla pagina Release** (il modo più semplice, senza account GitHub): `https://github.com/BadWolfHD/TARDIS-PC-/releases/latest` →
scarica **Cobalto-portatile.zip** (con `SHA256.txt` per controllare il file). Come si pubblica: sul sito GitHub, *Releases* → *Draft a new release*, scrivi il tag `v0.1.0` (*Create new tag on publish*) → *Publish release*
(oppure da terminale `git tag v0.1.0 && git push origin v0.1.0`). Il workflow `build-windows` parte sul tag, esegue i test, compila e **allega lo zip e le note
solo se tutto è andato bene**; ci vogliono circa 15 minuti, poi la pagina della Release mostra i file.

**Con GitHub Actions** (per le build intermedie; serve un account GitHub e i file scadono dopo un po'): nel repository apri la scheda *Actions* → l'ultima esecuzione di `build-windows` →
in fondo, sotto *Artifacts*, scarica **Cobalto-portatile** (consigliato: `Cobalto.exe` + guida + licenze) oppure **Cobalto-exe-unico** (solo `Cobalto.exe`). C'è anche
**Cobalto-installer** (`.exe`/`.msi`) per chi preferisce l'installazione.

**A mano**, su Windows con [Node 22.22.2 o successivo](https://nodejs.org), [Rust](https://rustup.rs) e gli *strumenti di compilazione
C++* di Visual Studio:

```powershell
npm ci
npx tauri icon app-icon.png -o src-tauri/icons       # icone dal logo originale
./scripts/fetch-presentmon.ps1                        # opzionale: misura degli FPS (incorporato nell'exe)
dotnet build sidecar/CobaltoSensori -c Release -o sidecar/out   # opzionale: temperature CPU (incorporato nell'exe)
mkdir src-tauri/resources/sensors; copy sidecar/out/* src-tauri/resources/sensors/
npx tauri build                                        # exe in src-tauri/target/release/cobalto.exe
```

I componenti opzionali messi in `src-tauri/resources` prima della compilazione vengono **incorporati nell'eseguibile**
ed estratti alla prima apertura in `Cobalto-dati\tools`.

## Sviluppo

```bash
cargo test -p cobalto-core --lib     # test del nucleo (anche su Linux/macOS)
npm ci && npm run typecheck && npm run lint && npm test
npm run dev                          # interfaccia su http://localhost:1420
cargo run -p cobalto-core --example devbridge   # nucleo reale via HTTP, per provare l'interfaccia nel browser
```

Nel browser (senza Tauri) l'interfaccia parla con `devbridge` sulla porta 1421; su Linux le sezioni specifiche di
Windows risultano «non disponibile».

## Cosa sa fare (in breve)
- **Sensori avanzati** (opzionali, solo da amministratore): temperatura, consumi e frequenza della CPU. Servono il driver **PawnIO**, che Cobalto non include e non installa (lo installi tu, se vuoi: Impostazioni → Sensori lo spiega); senza, quelle misure restano «non disponibili».
- **Tutorial e aiuto**: al primo avvio un tutorial di 5 schermate (si salta con «Salta» o Esc; si rivede da Impostazioni). Il pulsante **«?»** in alto (o il tasto `?`) apre un pannello che spiega la pagina in cui sei e cosa fa ogni pulsante. Tutto si usa anche **da tastiera**, come un telecomando: frecce per spostarsi, Invio per aprire, Esc per tornare indietro.
- **Interfaccia a hub** (stile Apple TV): barra in alto con quattro pulsanti a pillola (Home · Giochi · Il mio PC · Altro); la Diagnosi si apre dalla Home, NVIDIA dai Giochi. La **Home** serve a capire cosa va e cosa no nel PC e a sistemarlo da lì: una grande scheda «Stato del PC» con il voto 0–100 nel tondo (toccandolo si apre il dettaglio per categoria) e **«Controlla il PC»**, che esegue passi veri (hardware, salute, cosa rallenta, impostazioni da sistemare, spazio recuperabile, RAM e monitor, promemoria) e spunta ogni passo solo quando la chiamata è finita; se un passo non riesce, lo dice. Sotto: **«Cosa non va»** (problemi misurati e consigli, ognuno con un solo pulsante; **«Sistema»** mostra cosa cambia e parte solo dopo la tua conferma, con ripristino; **«Sistema N cose»** applica uno alla volta solo gli interventi sicuri e annullabili), **«Cosa va bene»**, i programmi più attivi, CPU/RAM/scheda video/temperatura dal vivo, lo spazio dei dischi, i riquadri di «Il mio PC» e, in fondo, i giochi. Dove da software non c'è un rimedio sicuro (un disco che si consuma) Cobalto lo spiega e non mette pulsanti. Le **animazioni** sono vivaci di default; in Impostazioni → Generale puoi sceglierle sobrie, e con «Riduci animazioni» di Windows restano quasi ferme. «Il mio PC» e «Altro» sono pagine a riquadri; nelle sotto-pagine in alto compare «‹ Il mio PC» / «‹ Altro» / «‹ Home» / «‹ Giochi» per tornare indietro. Le spiegazioni lunghe stanno dietro «ⓘ».
- **Diagnosi · «Perché il PC laggia?»**: un verdetto con le prove, che distingue tre cause: **guasto o usura** (stato e usura dei dischi, previsione SMART, errori hardware e arresti anomali di Windows), **limite della potenza** (solo da una partita registrata: scheda video, CPU o RAM al massimo; più indizi dai dati del PC come grafica integrata, poca memoria video, 8 GB di RAM o meno, pochi thread, età di CPU e scheda video ricavata dal nome del modello) e **cose che si sistemano** (temperature, driver, programmi in background, spazio, piano di alimentazione). Ogni causa è «trovata», «da verificare», «non trovata» o «non so» (con l'elenco di cosa non si è potuto misurare). Cobalto **non prevede** quanto durerà un componente: mostra i segni di usura di oggi. In Home c'è una striscia con lo stesso verdetto.
- **Cosa fare** (in Diagnosi e in Home): per ogni problema che i dati dimostrano, una soluzione concreta anche fuori dal software, con l'etichetta **Subito** (pochi minuti), **Manutenzione** (pulizia dalla polvere, pasta termica) o **Hardware** (RAM, SSD, disco da sostituire, alimentatore da controllare, scheda video o processore più potenti). Nessuna soluzione senza prova, nessun prezzo, nessuna marca, nessuna promessa di FPS. Se la prova è solo un indizio, c'è scritto «da verificare».
- **Aggiornamenti** (Il mio PC): BIOS (versione, data, età), processore (nessun driver: microcode letto da Windows, solo informazione), scheda video, chipset, audio, rete e Windows in una sola pagina, con il pulsante «Apri la pagina ufficiale del tuo modello». Cobalto non scarica driver e non aggiorna mai il BIOS: dà solo le precauzioni. Una data vecchia non è un guasto e viene giudicata solo per scheda video e Windows.
- **Manutenzione** (Il mio PC): un promemoria che compili tu (pulizia dalla polvere, pasta termica, backup, controllo di BIOS e driver). Cobalto non può sapere se l'hai fatto, quindi non lo indovina: quando segni una data, ti ricorda dopo 6 o 12 mesi. Le date restano solo su questo PC.
- **Nel tempo, Controlli di Windows, Fai spazio** (Il mio PC → riga «Per far durare il PC» della Home):
  - **Nel tempo** registra, solo mentre Cobalto è aperto e solo su questo PC, temperatura a riposo e sotto sforzo, usura dei dischi, spazio libero, salute della batteria e tempo di avvio. Dice «da guardare» solo con prove sufficienti, ricorda che la stanza fa cambiare le temperature e non prevede mai la «fine vita» di un componente.
  - **Controlli di Windows** esegue, da amministratore e in sola lettura, i controlli di Windows stesso (immagine con DISM, file di sistema con SFC, disco con chkdsk) e apre la prova della memoria di Windows. Le riparazioni si offrono solo se un controllo le ha proposte e partono con la tua conferma.
  - **Fai spazio** trova file grandi e doppioni in Download, Documenti, Desktop, Immagini, Video e Musica, e li sposta **nel Cestino** solo se li scegli tu (di ogni gruppo di doppioni resta sempre una copia); mostra anche i programmi pesanti e i pesi nascosti (Windows.old, ibernazione).
  - **Stabilità di Windows** (in «Nel tempo»): l'indice di affidabilità che Windows calcola da solo (1–10), con guasti di programmi, schermate blu e installazioni degli ultimi 30 giorni. Se Windows non tiene questi dati, la scheda dice «non disponibile».
  - **Cosa rallenta l'avvio** (in «Nel tempo»): programmi, driver e servizi che Windows stesso ha segnalato come lenti, con quante volte e quanti secondi hanno fatto perdere. Cobalto legge soltanto.
  - **Firme digitali all'avvio** (Ottimizzazione → Avvio automatico): «Firmato da…», «Non firmato», «Firma non valida». Parte solo con la tua conferma, perché Windows può contattare i server dei certificati; «non firmato» non vuol dire pericoloso.
  - **Monitor: minimo, massimo, media**, con «Azzera da adesso» e «Salva in CSV» (per Excel). I sensori mancanti non compaiono e non diventano zeri.
  - **Mappa a blocchi** dello spazio in Archiviazione e **verdetto a colori per ogni disco**, con una frase semplice e senza previsioni di durata.
  - **Guide di cura** in Manutenzione: polvere, pasta termica, batteria, ciabatta con protezione, flusso d'aria, backup, dischi, spegnimento: quando farle, come, se servono davvero (con un livello di prova dichiarato) e cosa fa o non fa Cobalto.
- **Giochi**: un gioco alla volta (rilevati da Steam, Epic Games e Riot, oppure aggiunti da te con la cartella: GOG, EA e Ubisoft non sono ancora rilevati). Nella pagina del gioco due tasti grandi:
  **«Ottimizza per questo PC»** (impostazioni video nei file del gioco, preferenza «alte prestazioni» della scheda video di Windows; le due voci del driver NVIDIA le cambi tu nell'app NVIDIA, Cobalto ti dice quali e dove) e **«Ripristina com'era prima»** (rimette il gioco come prima della prima modifica di Cobalto; se dopo avevi cambiato qualcosa ne salva prima una copia). Obiettivo: più fluidità / bilanciato / più qualità, con il motivo di ogni valore. Backup prima di scrivere, rilettura dopo, nessun file cancellato. Scrive solo nei formati che riconosce (Unreal `GameUserSettings.ini`, League of Legends `game.cfg`, CS2 `cs2_video.txt`); per gli altri mostra i valori da inserire a mano.
- **NVIDIA** (pagina e scheda nel gioco): cosa supporta la tua scheda (DLSS Super Resolution, DLAA, Ray Reconstruction, Frame Generation, Multi Frame Generation, Reflex) secondo i requisiti ufficiali, cosa Cobalto **trova davvero nei file del gioco** (librerie `nvngx_*`/`sl.*` con versione) e cosa dice l'elenco ufficiale NVIDIA Reflex (copiato il 19-12-2026, non completo), con spiegazione di ogni tecnologia e il valore consigliato da impostare nel gioco. Cobalto non sostituisce le librerie DLSS né scrive chiavi non verificate, e **non scrive nel driver NVIDIA**: l'app NVIDIA fa già queste modifiche in modo ufficiale (anche per i giochi con profilo predefinito) e non ha una riga di comando documentata. Se l'app NVIDIA è installata, un tasto la apre su tua richiesta (il tasto compare solo se Cobalto la trova nelle app del menu Start; **mai provato su Windows reale**).
- **Archiviazione → Pulizia profonda**: file temporanei, rapporti di errore, cache di Windows Update, browser (solo cache), schede video e launcher, con le dimensioni reali e conferma prima di eliminare. La pulizia di un singolo gioco (log, crash, cache) è nella scheda «Pulizia» del gioco.
- **Punto di ripristino** di Windows prima delle modifiche (serve l'amministratore), dettaglio degli **arresti anomali**, controllo della **velocità RAM (XMP/EXPO)** e della **frequenza dello schermo**.
- **Arresti anomali: «Come risolvere, passo per passo»** (da Diagnosi, da «Cosa fare» e dal controllo in Home): una guida a passi ordinata dai tuoi dati, dal più semplice e sicuro al più impegnativo (amministratore, aggiornamenti, calore, alimentazione e cavi, impostazioni del BIOS, prova della memoria, file di sistema, dischi, lettura del dump). Ogni passo dice perché è lì, cosa fare e ha un pulsante che apre uno strumento vero. Tre interventi li esegue Cobalto stesso, ognuno con conferma: **installare gli aggiornamenti di Windows Update** che spunti tu (mai firmware o BIOS, i driver non sono preselezionati, nessun riavvio automatico), **controllare e riparare i file di sistema** (con punto di ripristino se vuoi) e **usare il piano «Prestazioni elevate»** per una prova (con ritorno al piano di prima). Puoi segnare «L'ho fatto» e Cobalto conta gli arresti avvenuti dopo, senza mai dire «risolto» troppo presto. Cobalto **non sa quale componente è il colpevole**: i passi sono ordinati da indizi (codici di arresto, riavvii improvvisi, reset del driver video), non da una diagnosi.
- **Impostazioni → Privacy e trasparenza → Rapporto di diagnostica**: testo da copiare se qualcosa non funziona (senza nome utente né nome del PC).

## Documentazione
- `docs/STATO_PROGETTO.md` – cosa è fatto, cosa è verificato, cosa no, prossimi passi
- `docs/ARCHITETTURA.md` – struttura e decisioni
- `docs/SICUREZZA.md` – privacy, modifiche al sistema, privilegi
- `sidecar/README.md` – componente opzionale per le temperature

Il logo è originale (un cristallo blu cobalto con una linea di battito). PresentMon (MIT), LibreHardwareMonitor
(MPL-2.0) sono componenti di terzi, scaricati/compilati a parte e incorporati nell'eseguibile al momento della
compilazione: non sono nel repository. I testi delle loro licenze e quelli delle librerie Rust e npm usate stanno in
`scripts/portatile/Licenze/` (e nella cartella `Licenze` dello zip); `scripts/make-licenses.py` rigenera l'elenco.
