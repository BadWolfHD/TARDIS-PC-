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
prima dell'uso. Alcuni antivirus possono segnalare con più sospetto un eseguibile che estrae altri eseguibili, e il driver
usato da LibreHardwareMonitor per leggere i sensori è talvolta segnalato: se succede, i componenti si possono togliere
dalla compilazione (cartella `src-tauri/resources` vuota) e l'app funziona lo stesso, dichiarando cosa manca.

## Sicurezza dichiarata, non simulata
L'app **non** offre antivirus, firewall o scansioni proprie. Legge lo stato reale di Microsoft Defender, firewall, UAC,
Secure Boot e Windows Update e lo spiega; se non riesce a leggerlo dice «non disponibile».

## Privilegi
- L'app parte con i privilegi dell'utente. Le funzioni che li richiedono (azioni di sistema, sensori avanzati, FPS con
  PresentMon) lo dicono in anticipo e propongono «Riavvia come amministratore» (richiesta UAC di Windows).
- Il sensore avanzato (sidecar) è avviato solo se l'app è già amministratore; espone i dati su una named pipe locale in
  **sola lettura** per gli utenti interattivi, non accetta comandi e si chiude con l'app.

## Aree ancora da verificare
Vedi `STATO_PROGETTO.md` §2: gli script PowerShell, il sidecar e l'installer non sono stati eseguiti su Windows.
Prima di una distribuzione ampia: revisione degli script da parte di una seconda persona, firma del codice e test su
Windows 10 e 11 con utente standard e amministratore.
