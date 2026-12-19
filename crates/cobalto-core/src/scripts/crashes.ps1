# Cobalto - dettaglio degli arresti anomali degli ultimi N giorni (sola lettura).
# Schermate blu (evento 1001), riavvii senza spegnimento (Kernel-Power 41), reset del driver video e file di dump presenti.
$p = $null
try { $p = $env:COBALTO_PARAMS | ConvertFrom-Json } catch {}
$days = 90
if ($p -and $p.days) { $days = [int]$p.days }
$start = (Get-Date).AddDays(-$days)
$res = [ordered]@{}
$errs = [ordered]@{}
function Read-Events([string]$key, [hashtable]$filter, [int]$max, [scriptblock]$map) {
  try {
    $f = $filter.Clone(); $f['StartTime'] = $start
    $ev = @(Get-WinEvent -FilterHashtable $f -MaxEvents $max -ErrorAction Stop)
    $res[$key] = @($ev | ForEach-Object { & $map $_ })
  } catch {
    if ($_.FullyQualifiedErrorId -like '*NoMatchingEventsFound*') { $res[$key] = @() }
    else { $res[$key] = @(); $errs[$key] = $_.Exception.Message }
  }
}
Read-Events 'bugchecks' @{ LogName='System'; ProviderName='Microsoft-Windows-WER-SystemErrorReporting'; Id=1001 } 50 {
  param($e)
  $code = ''; $dump = ''
  try { $code = [string]$e.Properties[0].Value } catch {}
  try { $dump = [string]$e.Properties[1].Value } catch {}
  if (-not $code) { $m = [regex]::Match([string]$e.Message, '0x[0-9a-fA-F]{1,8}'); if ($m.Success) { $code = $m.Value } }
  @{ ms = (Ms $e.TimeCreated); code = $code; dump = $dump }
}
Read-Events 'kernel_power' @{ LogName='System'; ProviderName='Microsoft-Windows-Kernel-Power'; Id=41 } 100 {
  param($e)
  $bc = $null
  try { $bc = [int64]$e.Properties[0].Value } catch {}
  @{ ms = (Ms $e.TimeCreated); bugcheck = $bc }
}
Read-Events 'display_resets' @{ LogName='System'; ProviderName='Display'; Id=4101 } 50 {
  param($e)
  @{ ms = (Ms $e.TimeCreated) }
}
$dumps = @()
$dir = Join-Path $env:windir 'Minidump'
if (Test-Path $dir) {
  try {
    $dumps = @(Get-ChildItem -Path $dir -Filter *.dmp -ErrorAction Stop | Sort-Object LastWriteTime -Descending | Select-Object -First 30 | ForEach-Object { @{ name = $_.Name; size = [int64]$_.Length; ms = (Ms $_.LastWriteTime) } })
  } catch { $errs['minidump'] = $_.Exception.Message }
}
$res['minidumps'] = $dumps
$res['days'] = $days
$res['errors'] = $errs
Emit $res
