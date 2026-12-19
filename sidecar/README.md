# TardisSensors (componente opzionale)

Legge le temperature della CPU, i consumi e le frequenze reali tramite **LibreHardwareMonitorLib** (MPL-2.0) e le
pubblica su una named pipe locale in sola lettura. Senza questo componente TARDIS PC funziona comunque: la
temperatura della CPU risulta «non disponibile» (e non viene mai inventata).

- Richiede il permesso di amministratore (manifest `requireAdministrator`); l'app lo avvia solo se è già stata
  riavviata come amministratore dall'utente (Impostazioni → Sensori).
- Nessuna rete, nessun file scritto, nessuna telemetria. Si chiude da solo quando l'app termina.
- **Stato**: scritto ma NON compilato né provato su hardware reale in questa sessione (ambiente Linux senza .NET).
  La CI (`.github/workflows/build-windows.yml`) lo compila su Windows con `continue-on-error`.

Compilazione manuale (Windows, .NET SDK): `dotnet build -c Release sidecar/TardisSensors` e copiare l'output in
`src-tauri/resources/sensors/`.
