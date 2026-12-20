<# Prova di CobaltoSensori su Windows (in CI): parte, risponde sulla pipe, dichiara se PawnIO c'è, si ferma quando
   si ferma "l'app" e, soprattutto, la sua cartella si può cancellare subito dopo (il difetto segnalato dall'utente).
   Non installa nulla. Esce con codice 1 se una verifica fallisce. #>
param([string]$Out = (Join-Path $PSScriptRoot "..\sidecar\out"))
$ErrorActionPreference = "Stop"
$fail = 0
function Check($ok, $msg) { if ($ok) { Write-Host "OK   $msg" } else { Write-Host "ERRORE $msg"; $script:fail++ } }

$exeSrc = Join-Path $Out "CobaltoSensori.exe"
Check (Test-Path $exeSrc) "CobaltoSensori.exe è stato compilato"
if (-not (Test-Path $exeSrc)) { exit 1 }

# 1) Il driver WinRing0 (vulnerabile) non deve più essere incluso.
$dll = Join-Path $Out "LibreHardwareMonitorLib.dll"
$bytes = [System.IO.File]::ReadAllBytes($dll)
$ascii = [System.Text.Encoding]::ASCII.GetString($bytes)
$utf16 = [System.Text.Encoding]::Unicode.GetString($bytes)
$hits = ([regex]::Matches($ascii, "WinRing0")).Count + ([regex]::Matches($utf16, "WinRing0")).Count
Write-Host "Riferimenti a 'WinRing0' dentro LibreHardwareMonitorLib.dll: $hits"
$sys = @(Get-ChildItem $Out -Recurse -Filter *.sys -ErrorAction SilentlyContinue)
Check ($sys.Count -eq 0) "nessun file .sys (driver) nella cartella dei sensori"
Write-Host ("Versione della libreria: " + (Get-Item $dll).VersionInfo.FileVersion)

# 2) Copia in una cartella temporanea e avvia, con un "genitore" finto da chiudere dopo.
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("cobalto-sensori-prova-" + [guid]::NewGuid().ToString("N"))
Copy-Item $Out $work -Recurse
$parent = Start-Process -FilePath (Get-Command pwsh).Source -ArgumentList @("-NoProfile", "-Command", "Start-Sleep -Seconds 600") -PassThru -WindowStyle Hidden
$side = Start-Process -FilePath (Join-Path $work "CobaltoSensori.exe") -ArgumentList @("--parent-pid", $parent.Id) -PassThru -WindowStyle Hidden -WorkingDirectory $work

$line = $null
try {
  $pipe = New-Object System.IO.Pipes.NamedPipeClientStream(".", "cobalto-sensori", [System.IO.Pipes.PipeDirection]::In)
  $pipe.Connect(30000)
  $reader = New-Object System.IO.StreamReader($pipe, [System.Text.Encoding]::UTF8)
  $task = $reader.ReadLineAsync()
  if ($task.Wait(15000)) { $line = $task.Result }
  $pipe.Dispose()
} catch { Write-Host "Connessione alla pipe non riuscita: $($_.Exception.Message)" }
Check ($null -ne $line -and $line.Length -gt 10) "il sensore risponde sulla pipe"
if ($line) {
  $j = $line | ConvertFrom-Json
  Check ($j.PSObject.Properties.Name -contains "pawnio") "il messaggio dichiara se PawnIO c'è (pawnio = $($j.pawnio))"
  Check ($j.PSObject.Properties.Name -contains "sensors") "il messaggio contiene l'elenco dei sensori"
  $n = @($j.sensors).Count
  Write-Host "Sensori letti: $n"
  @($j.sensors) | Group-Object hw_type | ForEach-Object { Write-Host ("  {0}: {1}" -f $_.Name, $_.Count) }
  Check ($n -gt 0) "almeno un sensore reale è stato letto"
  $cpuTemp = @($j.sensors | Where-Object { $_.hw_type -eq "cpu" -and $_.type -eq "Temperature" }).Count
  Write-Host "Temperature della CPU: $cpuTemp (senza PawnIO in una macchina virtuale è normale che manchino)"
}

# 3) Si chiude il "genitore": il sensore deve uscire da solo e liberare la cartella.
Stop-Process -Id $parent.Id -Force
$exited = $side.WaitForExit(20000)
Check $exited "il sensore esce da solo quando l'app si chiude"
if (-not $exited) { Stop-Process -Id $side.Id -Force -ErrorAction SilentlyContinue }
Start-Sleep -Seconds 1
$deleted = $true
try { Remove-Item $work -Recurse -Force } catch { $deleted = $false; Write-Host $_.Exception.Message }
Check ($deleted -and -not (Test-Path $work)) "la cartella dei sensori si cancella subito dopo la chiusura"

if ($fail -gt 0) { Write-Host "Verifiche fallite: $fail"; exit 1 }
Write-Host "Prova dei sensori superata."
