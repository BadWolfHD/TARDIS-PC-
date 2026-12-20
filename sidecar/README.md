# CobaltoSensori (componente opzionale)

Legge le temperature della CPU, i consumi e le frequenze reali tramite **LibreHardwareMonitorLib** (MPL-2.0) e le
pubblica su una named pipe locale in sola lettura. Senza questo componente Cobalto funziona comunque: la
temperatura della CPU risulta «non disponibile» (e non viene mai inventata).

- **CPU e scheda madre richiedono il driver PawnIO**, che NON è incluso e che Cobalto non installa: lo installa l'utente
  (`winget install namazso.PawnIO`). Senza, temperatura/consumi/frequenza della CPU e sensori della scheda madre restano «non
  disponibili»; GPU, dischi e memoria funzionano comunque. Il messaggio sulla pipe contiene `"pawnio": true|false` e l'interfaccia lo mostra.
  Da LibreHardwareMonitorLib 0.9.6 il vecchio driver WinRing0 (vulnerabile, CVE-2020-14979) non viene più usato.
- Richiede il permesso di amministratore (manifest `requireAdministrator`); l'app lo avvia solo se è già stata
  riavviata come amministratore dall'utente (Impostazioni → Sensori).
- Nessuna rete, nessun file scritto, nessuna telemetria. Si chiude da solo quando l'app termina.
- **Stato**: compila su Windows nella CI e `scripts/check-sidecar.ps1` lo avvia davvero (risposta sulla pipe, uscita con l'app,
  cartella cancellabile) ma NON è stato provato su hardware reale, dove le temperature della CPU con PawnIO non sono mai state lette da me.
  Nella build ufficiale viene incorporato in `Cobalto.exe` ed estratto in `Cobalto-dati\tools\sensors`.

Compilazione manuale (Windows, .NET SDK): `dotnet build -c Release sidecar/CobaltoSensori` e copiare l'output in
`src-tauri/resources/sensors/`.
