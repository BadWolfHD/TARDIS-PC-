# Cobalto – Sicurezza e privacy

## Privacy
- Nessuna telemetria, nessun invio di dati a server esterni. Il nucleo non contiene un client di rete; l'unico script che accede a Internet è `steamreq.ps1` (verificato con una ricerca di `Invoke-WebRequest`/`Invoke-RestMethod`/download in tutti gli script).
- L'unica uscita verso Internet è opzionale e **richiede consenso esplicito**: la lettura dei requisiti di un gioco dal
  catalogo pubblico di Steam (si invia solo l'ID del gioco) (Impostazioni → Privacy e trasparenza). Disattivata di default.
- `open_url` apre nel browser solo indirizzi https di un elenco chiuso di domini (siti ufficiali dei produttori,
  Microsoft, Riot, e due percorsi GitHub per PresentMon/LibreHardwareMonitor).
- Impostazioni → Privacy e trasparenza mostra **ogni comando eseguito dall'app** e permette di leggere il testo degli script.

## Modifiche al sistema
- Le modifiche passano solo dall'Optimizer, da un elenco chiuso di azioni. Ognuna: spiega problema, motivo, cosa cambia,
  rischi e come ripristinare; richiede conferma; crea un backup prima; viene annullata se fallisce.
- Livello D e azioni non reversibili richiedono una seconda conferma («ho capito»).
- La pulizia profonda agisce solo su un catalogo chiuso di cartelle temporanee e cache note (Windows, cache dei browser,
  cache delle schede video, launcher) e, per i giochi, solo su log, rapporti di crash e cache dentro la cartella del gioco.
  Non tocca documenti, password, cookie, cronologia, account, salvataggi, configurazioni, mod o screenshot dei giochi
  (elenco nero di nomi di cartella, controllato a ogni livello). Non segue collegamenti, salta i file in uso, non pulisce
  un gioco aperto, e chiede sempre conferma mostrando le dimensioni reali. Sono preselezionate solo le voci a rischio
  nullo; le altre (cache che si rigenerano, Cestino, archivio componenti) le sceglie l'utente leggendo l'avvertenza.
  I file eliminati NON passano dal Cestino: l'app lo dice prima. Una pulizia non è annullabile; per questo si può
  chiedere prima un punto di ripristino di Windows (che però ripristina il sistema, non i file eliminati).
- Il rapporto di diagnostica resta sul PC: lo copia l'utente. Nome utente e nome del PC sono oscurati anche dentro
  percorsi e messaggi di errore. Non c'è invio automatico.
- I processi vengono terminati solo su richiesta esplicita dell'utente e mai se classificati come di sistema, di
  sicurezza o driver.
- Nessun aggiornamento automatico del BIOS; nessun driver scaricato o installato dall'app; per i driver si rimanda al
  sito ufficiale del produttore o a Windows Update.

## Componenti incorporati nell'eseguibile
PresentMon e il sensore delle temperature sono dentro `Cobalto.exe` e vengono estratti in `Cobalto-dati\tools` al primo
avvio: percorsi solo relativi (niente `..`), scrittura atomica, nessuna rete. PresentMon è verificato con il suo SHA-256
prima dell'uso. Alcuni antivirus possono segnalare con più sospetto un eseguibile che estrae altri eseguibili: se succede,
i componenti si possono togliere dalla compilazione (cartella `src-tauri/resources` vuota) e l'app funziona lo stesso,
dichiarando cosa manca.

**Driver dei sensori (aggiornato il 20-12-2026).** Fino alla versione 0.9.4 di LibreHardwareMonitorLib il sensore estraeva e
caricava il driver WinRing0, che ha una vulnerabilità nota (CVE-2020-14979) e viene segnalato da Windows Defender. Dalla 0.9.6
la libreria usa invece **PawnIO** (driver firmato, di terzi), che **non è incluso in Cobalto: lo installa l'utente, se vuole**
(`winget install namazso.PawnIO` o la pagina ufficiale). Cobalto non scarica né installa driver dai siti dei produttori (vedi sotto l'unica installazione possibile, da Windows Update): senza PawnIO la temperatura, i
consumi e la frequenza della CPU e i sensori della scheda madre restano «non disponibili», dichiarandolo. Il sensore si limita a dire
se PawnIO è presente (cerca il servizio `PawnIO` o il file in `Programmi\PawnIO`; **non verificato su un PC reale**). Alcuni
anti-cheat (segnalato per FACEIT) hanno avuto problemi con PawnIO: l'interfaccia lo avverte. La CI controlla che nel componente non ci siano
file `.sys` e conta i riferimenti a WinRing0 nella libreria.

## Impostazioni per gioco e driver NVIDIA
- **File dei giochi**: Cobalto cambia soltanto il *valore* di chiavi che esistono già in `GameUserSettings.ini` (Unreal),
  `game.cfg` (League of Legends) e `cs2_video.txt` (CS2), cercati in posizioni fisse (cartella del gioco, `%LOCALAPPDATA%`,
  `Steam\userdata`). Prima di scrivere salva l'originale nell'archivio dei backup, scrive in modo atomico, rilegge il file
  e, se una riga diversa da quelle previste è cambiata, rimette l'originale. Rifiuta file di sola lettura, collegamenti e
  percorsi fuori dalle cartelle ammesse. Il gioco deve essere chiuso. Non scrive chiavi di cui non è verificato il significato
  (es. qualità di CS2, `PersistedSettings.json` di LoL) e non tocca salvataggi, account o altre impostazioni.
- **Scheda video di Windows**: scrive un solo valore (`GpuPreference=2;`) in
  `HKCU\Software\Microsoft\DirectX\UserGpuPreferences` per gli eseguibili del gioco (come Impostazioni → Schermo → Grafica),
  salva il valore precedente, lo rilegge e lo ripristina da Cronologia. Solo con almeno due schede video.
- **Driver NVIDIA: Cobalto NON scrive nel driver.** Una versione precedente creava un profilo «Cobalto - <gioco>» con
  NVIDIA Profile Inspector (strumento di terze parti, MIT, non di NVIDIA). È stata **rimossa** (decisione dell'utente, 20-12-2026):
  l'app NVIDIA fa già le stesse modifiche in modo ufficiale, anche per i giochi con un profilo predefinito, e richiedeva
  uno strumento di terze parti e richieste UAC. Nel programma non c'è più nessun eseguibile di terzi per il driver.
  Cobalto mostra solo, per il singolo gioco, due voci da cambiare a mano nell'app NVIDIA (Grafica → Impostazioni programma →
  Impostazioni driver): gestione dell'alimentazione e bassa latenza (questa vale solo per DirectX 11).
- **Tasto «Apri app NVIDIA»**: compare solo se Windows elenca un'app chiamata «NVIDIA app» tra le app del menu Start
  (`Get-StartApps`, sola lettura) e la apre solo su richiesta; l'identificativo lo legge Windows, non arriva mai dall'interfaccia.
  Non legge né cambia le impostazioni dell'app o del driver. **Mai provato su Windows reale.**
- **Vecchi profili NVIDIA** creati da versioni precedenti: Cobalto non li ripristina più né li cancella; lo dice (nel ripristino
  del gioco e se si prova a ripristinare quella voce) e indica che le copie `.nip` di prima restano nella cartella dei backup.
- **«Ottimizza per questo PC»** orchestra due passaggi (file del gioco, scheda video di Windows), ognuno con il suo backup e il suo
  esito (un errore in uno non nasconde l'altro). Se nessun passaggio riesce il risultato dice «Non è cambiato nulla».
- **«Ripristina com'era prima»** non cancella nulla: riporta il contenuto originale salvato da Cobalto; se il file è stato cambiato
  dopo, prima ne salva una copia (backup `rescue`) che resta ripristinabile. Richiede conferma e il gioco chiuso.
- **Tecnologie NVIDIA**: sola lettura. Cobalto legge i nomi e le versioni delle librerie nella cartella del gioco e li confronta
  con requisiti e elenchi ufficiali; non scarica, non sostituisce e non modifica DLL, e non scrive chiavi DLSS non verificate.
  Gli elenchi sono parziali e datati: l'assenza di un gioco o di una libreria non viene mai presentata come «non supportato».
- Nessuna promessa di FPS: i valori sono prudenti e derivati da regole semplici visibili all'utente.

## Sicurezza dichiarata, non simulata
L'app **non** offre antivirus, firewall o scansioni proprie. Legge lo stato reale di Microsoft Defender, firewall, UAC,
Secure Boot e Windows Update e lo spiega; se non riesce a leggerlo dice «non disponibile».

## Privilegi
- L'app parte con i privilegi dell'utente. Le funzioni che li richiedono (azioni di sistema, sensori avanzati, FPS con
  PresentMon) lo dicono in anticipo e propongono «Riavvia come amministratore» (richiesta UAC di Windows).
- Il sensore avanzato (sidecar) è avviato solo se l'app è già amministratore; espone i dati su una named pipe locale in
  **sola lettura** per gli utenti interattivi, non accetta comandi e si chiude con l'app. Per CPU e scheda madre serve PawnIO,
  installato dall'utente (vedi «Driver dei sensori» sopra).
- **Cartella protetta da amministratore** (`secure.rs`): quando Cobalto è elevato, script PowerShell e componenti opzionali non
  si eseguono dalla cartella dati, dove un altro programma dell'utente potrebbe sostituirli, ma da una cartella nuova in
  `ProgramData` scrivibile solo da SYSTEM e Administrators; si cancella all'uscita. I programmi di Windows si avviano con il
  percorso completo, ricavato dalle API e non dalle variabili d'ambiente, e i moduli PowerShell si caricano solo da quelli di Windows.
- **Rischio che resta**: `Cobalto.exe` e la sua cartella sono modificabili dall'utente. Un programma malevolo già attivo nel suo
  account può sostituire l'exe prima che venga avviato come amministratore. Lo riduce solo un'installazione in Program Files o
  la firma del codice.
- **Indicatore in gioco**: è una normale finestra trasparente sempre in primo piano, che il mouse attraversa. Non entra nel gioco e
  non ne legge la memoria. Può usare solo i comandi di lettura elencati in `desktop.rs`. La scorciatoia globale è spenta di base.
- **Modalità gioco**: chiude solo programmi di classi note scelti dall'utente (mai Windows, sicurezza, driver, browser, giochi o
  programmi sconosciuti), con conferma. La chiusura è forzata: ciò che non è salvato si perde, e l'interfaccia deve dirlo.
- **Avvisi**: locali, senza rete. Per mostrarne il nome Cobalto scrive `HKCU\Software\Classes\AppUserModelId\app.cobalto.desktop`
  al primo avviso e lo cancella all'uscita normale.

## Aree ancora da verificare
Vedi `STATO_PROGETTO.md` §2: gli script PowerShell, il sidecar e l'installer non sono stati eseguiti su Windows.
Prima di una distribuzione ampia: revisione degli script da parte di una seconda persona, firma del codice e test su
Windows 10 e 11 con utente standard e amministratore.

## Interventi che Cobalto esegue dalla guida agli arresti anomali (20-12-2026)

Tre interventi partono solo con un clic dell'utente e una conferma, mai da soli:
- **Aggiornamenti di Windows Update** (`updates_install`, script `act_winupdate.ps1`): installa solo gli aggiornamenti che l'utente ha spuntato e che compaiono
  nell'ultima ricerca (il nucleo rifiuta identificatori non validi, non mostrati o più di 20). La fonte è l'API di Windows Update (server Microsoft): nessun altro sito.
  **Firmware, BIOS/UEFI e microcodice sono esclusi** (controllo nel nucleo, nell'interfaccia e nello script). I driver non sono preselezionati. Il PC non viene mai riavviato
  da Cobalto. Serve l'amministratore; si può creare prima un punto di ripristino (se non riesce, l'installazione non parte).
- **Riparazione dei file di sistema** (`integrity_start` con `sfc_repair`): solo dopo un controllo che l'ha proposta, con conferma e punto di ripristino opzionale.
- **Piano di alimentazione «Prestazioni elevate»**: tramite l'Ottimizzazione (backup e ripristino), solo se esiste già in Windows e il PC non è un portatile.
**Non verificato su Windows reale**: l'installazione con l'API Windows Update (`act_winupdate.ps1`), la creazione del punto di ripristino prima di una riparazione e l'esito di SFC su un sistema danneggiato.
