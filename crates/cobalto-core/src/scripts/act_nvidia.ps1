# Cobalto - interfaccia con NVIDIA Profile Inspector (strumento di terze parti, MIT, incorporato in Cobalto).
# op = export  : esporta i profili PERSONALIZZATI del driver in un file .nip (sola lettura del driver)
# op = import  : importa un file .nip in modalità «sostituisci» (MODIFICA il database dei profili del driver)
# Lo strumento richiede l'amministratore: Windows mostra la sua richiesta (UAC) e l'utente può rifiutare.
# Cobalto verifica l'impronta SHA-256 dell'eseguibile PRIMA di chiamare questo script.
$p = $env:COBALTO_PARAMS | ConvertFrom-Json
$exe = [string]$p.exe
if (-not [System.IO.Path]::IsPathRooted($exe) -or -not $exe.EndsWith('nvidiaProfileInspector.exe') -or -not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'percorso dello strumento non valido' }

function Run-Tool([string[]]$toolArgs) {
  try {
    $proc = Start-Process -FilePath $exe -ArgumentList $toolArgs -Verb RunAs -WindowStyle Hidden -PassThru -ErrorAction Stop
  } catch {
    if ($_.Exception.Message -match 'annullat|cancel|1223') { return @{ cancelled = $true } }
    throw
  }
  if (-not $proc.WaitForExit(120000)) { try { $proc.Kill() } catch {}; return @{ timeout = $true } }
  return @{ done = $true }
}

switch ([string]$p.op) {
  'export' {
    $dest = [string]$p.dest
    if (-not [System.IO.Path]::IsPathRooted($dest) -or -not $dest.EndsWith('.nip') -or (Test-Path -LiteralPath $dest) -or -not (Test-Path -LiteralPath (Split-Path -Parent $dest) -PathType Container)) { throw 'destinazione del backup non valida' }
    $dir = Split-Path -Parent $exe
    $start = Get-Date
    $r = Run-Tool @('-exportCustomized')
    if ($r.cancelled) { Emit @{ ok = $false; cancelled = $true }; exit 0 }
    if ($r.timeout) { Emit @{ ok = $false; message = 'Lo strumento non ha finito entro 2 minuti ed è stato chiuso. Se una sua finestra era già aperta, chiudila e riprova.' }; exit 0 }
    $f = Get-ChildItem -LiteralPath $dir -Filter 'CustomProfiles_*.nip' -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -ge $start.AddSeconds(-2) } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $f) { Emit @{ ok = $false; message = 'Lo strumento non ha prodotto il file di backup (driver NVIDIA assente o scheda disattivata?).' }; exit 0 }
    try { Move-Item -LiteralPath $f.FullName -Destination $dest -Force -ErrorAction Stop }
    catch { Copy-Item -LiteralPath $f.FullName -Destination $dest -Force; try { Remove-Item -LiteralPath $f.FullName -Force } catch {} }
    Emit @{ ok = $true }
  }
  'import' {
    $nip = [string]$p.nip
    if (-not [System.IO.Path]::IsPathRooted($nip) -or -not $nip.EndsWith('.nip') -or -not (Test-Path -LiteralPath $nip -PathType Leaf)) { throw 'file di profilo non valido' }
    $r = Run-Tool @('-silentImport', '-replaceImport', ('"' + $nip + '"'))
    if ($r.cancelled) { Emit @{ ok = $false; cancelled = $true }; exit 0 }
    if ($r.timeout) { Emit @{ ok = $false; message = 'Lo strumento non ha finito entro 2 minuti ed è stato chiuso: il risultato non è certo, verifica e se serve ripristina.' }; exit 0 }
    Emit @{ ok = $true }
  }
  default { throw 'operazione sconosciuta' }
}
