# Cobalto - controlli di integrità di Windows, SOLO LETTURA: non correggono nulla.
#   image_check / image_scan : stato dell'immagine di Windows (Repair-WindowsImage -CheckHealth / -ScanHealth, senza -RestoreHealth)
#   sfc                      : sfc /verifyonly (confronta i file con le copie originali, non li sostituisce)
#   disk                     : chkdsk sul disco di Windows SENZA /f (non corregge)
# Servono i diritti di amministratore: senza, lo script lo dice e non fa altro.
$p = $env:COBALTO_PARAMS | ConvertFrom-Json
$op = [string]$p.op
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) { Emit @{ op = $op; need_admin = $true }; return }
function Clean([string]$t) { return ($t -replace "`0", '') }
switch ($op) {
  'image_check' {
    $r = Repair-WindowsImage -Online -CheckHealth
    Emit @{ op = $op; image_state = [string]$r.ImageHealthState }
  }
  'image_scan' {
    $r = Repair-WindowsImage -Online -ScanHealth
    Emit @{ op = $op; image_state = [string]$r.ImageHealthState }
  }
  'sfc' {
    $out = & (Join-Path $env:SystemRoot 'System32\sfc.exe') /verifyonly 2>&1 | Out-String
    $code = $LASTEXITCODE
    Emit @{ op = $op; code = $code; text = (Clean $out) }
  }
  'disk' {
    $out = & (Join-Path $env:SystemRoot 'System32\chkdsk.exe') $env:SystemDrive 2>&1 | Out-String
    $code = $LASTEXITCODE
    Emit @{ op = $op; code = $code; text = (Clean $out) }
  }
  default { throw 'operazione sconosciuta' }
}
