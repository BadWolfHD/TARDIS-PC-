# TARDIS PC - eventi di stabilita' degli ultimi N giorni (sola lettura).
# Cerca nel registro eventi di sistema segnali concreti di problemi hardware/driver.
$p = $null
try { $p = $env:TARDIS_PARAMS | ConvertFrom-Json } catch {}
$days = 30
if ($p -and $p.days) { $days = [int]$p.days }
$start = (Get-Date).AddDays(-$days)
$res = [ordered]@{}
$errs = [ordered]@{}
function Count-Events([string]$key, [hashtable]$filter) {
  try {
    $f = $filter.Clone(); $f['StartTime'] = $start
    $ev = @(Get-WinEvent -FilterHashtable $f -MaxEvents 200 -ErrorAction Stop)
    $last = $null
    if ($ev.Count -gt 0) { $last = Ms $ev[0].TimeCreated }
    $sample = ''
    if ($ev.Count -gt 0) { $sample = ([string]$ev[0].Message).Split("`n")[0].Trim(); if ($sample.Length -gt 220) { $sample = $sample.Substring(0,220) } }
    $res[$key] = @{ count=$ev.Count; last_ms=$last; sample=$sample }
  } catch {
    if ($_.FullyQualifiedErrorId -like '*NoMatchingEventsFound*') { $res[$key] = @{ count=0; last_ms=$null; sample='' } }
    else { $errs[$key] = $_.Exception.Message }
  }
}
Count-Events 'whea' @{ LogName='System'; ProviderName='Microsoft-Windows-WHEA-Logger' }
Count-Events 'disk' @{ LogName='System'; ProviderName='disk'; Level=1,2,3 }
Count-Events 'ntfs' @{ LogName='System'; ProviderName='Ntfs'; Level=1,2 }
Count-Events 'kernel_power' @{ LogName='System'; ProviderName='Microsoft-Windows-Kernel-Power'; Id=41 }
Count-Events 'bugcheck' @{ LogName='System'; ProviderName='Microsoft-Windows-WER-SystemErrorReporting'; Id=1001 }
Count-Events 'display_tdr' @{ LogName='System'; ProviderName='Display'; Id=4101 }
$res['days'] = $days
$res['errors'] = $errs
Emit $res
