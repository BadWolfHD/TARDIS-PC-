# Cobalto - RIPARAZIONI di Windows. Partono solo su conferma esplicita dell'utente, dopo un controllo che ha trovato un problema.
#   image_repair : Repair-WindowsImage -Online -RestoreHealth (scarica componenti da Windows Update)
#   sfc_repair   : sfc /scannow (sostituisce i file di sistema danneggiati con le copie originali)
$p = $env:COBALTO_PARAMS | ConvertFrom-Json
$op = [string]$p.op
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) { Emit @{ op = $op; need_admin = $true }; return }
function Clean([string]$t) { return ($t -replace "`0", '') }
switch ($op) {
  'image_repair' {
    $r = Repair-WindowsImage -Online -RestoreHealth
    Emit @{ op = $op; image_state = [string]$r.ImageHealthState }
  }
  'sfc_repair' {
    $out = & (Join-Path $env:SystemRoot 'System32\sfc.exe') /scannow 2>&1 | Out-String
    $code = $LASTEXITCODE
    Emit @{ op = $op; code = $code; text = (Clean $out) }
  }
  default { throw 'operazione sconosciuta' }
}
