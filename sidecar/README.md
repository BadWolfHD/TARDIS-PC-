# CobaltoSensori (componente opzionale)

Legge le temperature della CPU, i consumi e le frequenze reali tramite **LibreHardwareMonitorLib** (MPL-2.0) e le
pubblica su una named pipe locale in sola lettura. Senza questo componente Cobalto funziona comunque: la
temperatura della CPU risulta «non disponibile» (e non viene mai inventata).

- Richiede il permesso di amministratore (manifest `requireAdministrator`); l'app lo avvia solo se è già stata
  riavviata come amministratore dall'utente (Impostazioni → Sensori).
- Nessuna rete, nessun file scritto, nessuna telemetria. Si chiude da solo quando l'app termina.
- **Stato**: compila su Windows nella CI (0 errori, 19-12-2026) ma NON è stato provato su hardware reale.
  Nella build ufficiale viene incorporato in `Cobalto.exe` ed estratto in `Cobalto-dati\tools\sensors`.

Compilazione manuale (Windows, .NET SDK): `dotnet build -c Release sidecar/CobaltoSensori` e copiare l'output in
`src-tauri/resources/sensors/`.
