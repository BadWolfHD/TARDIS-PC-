# Cobalto - punto di ripristino di Windows.
# 'status' legge soltanto. 'create' crea un punto (serve amministratore e «Protezione sistema» attiva sul disco di Windows).
$p = $env:COBALTO_PARAMS | ConvertFrom-Json
function Last-Point {
  $pts = @(Get-ComputerRestorePoint -ErrorAction Stop)
  if ($pts.Count -eq 0) { return $null }
  $l = $pts | Sort-Object SequenceNumber | Select-Object -Last 1
  return @{ seq = [int64]$l.SequenceNumber; desc = [string]$l.Description; ms = (Ms ([Management.ManagementDateTimeConverter]::ToDateTime($l.CreationTime))); count = $pts.Count }
}
$mode = [string]$p.mode
if ($mode -eq 'status') {
  try { $l = Last-Point; Emit @{ readable = $true; last = $l } }
  catch { Emit @{ readable = $false; error = $_.Exception.Message } }
  exit 0
}
if ($mode -eq 'create') {
  $desc = [string]$p.description
  $before = $null
  try { $before = Last-Point } catch {}
  $maxBefore = [int64]0
  if ($before) { $maxBefore = [int64]$before.seq }
  $warn = @()
  try {
    Checkpoint-Computer -Description $desc -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop -WarningVariable warn -WarningAction SilentlyContinue
  } catch {
    Emit @{ created = $false; error = $_.Exception.Message }
    exit 0
  }
  $after = $null
  try { $after = Last-Point } catch {}
  if ($after -and ([int64]$after.seq) -gt $maxBefore) { Emit @{ created = $true; last = $after } }
  else { Emit @{ created = $false; throttled = $true; warning = (($warn | ForEach-Object { [string]$_ }) -join ' '); last = $after } }
  exit 0
}
throw 'modalita sconosciuta'
