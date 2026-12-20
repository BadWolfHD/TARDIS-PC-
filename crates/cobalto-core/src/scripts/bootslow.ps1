# Cobalto - cosa ha rallentato l'avvio di Windows, come lo ha segnalato Windows stesso (sola lettura).
# Eventi di Diagnostics-Performance: 101 = programma, 102 = driver, 103 = servizio all'avvio.
$p = $null
try { $p = $env:COBALTO_PARAMS | ConvertFrom-Json } catch {}
$days = 60
if ($p -and $p.days) { $days = [int]$p.days }
if ($days -lt 7) { $days = 7 }
if ($days -gt 180) { $days = 180 }
function Field([string]$text, [string]$label) {
  $m = [regex]::Match($text, '(?m)^\s*' + [regex]::Escape($label) + '\s*:\s*(.+?)\s*$')
  if ($m.Success) { return $m.Groups[1].Value }
  return ''
}
function Millis([string]$s) {
  $m = [regex]::Match($s, '(\d+)')
  if ($m.Success) { return [double]$m.Groups[1].Value }
  return $null
}
$items = @()
try {
  $ev = @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Diagnostics-Performance/Operational'; Id = 101,102,103; StartTime = (Get-Date).AddDays(-$days) } -MaxEvents 400 -ErrorAction Stop)
  foreach ($e in $ev) {
    $h = @{}
    try {
      $x = [xml]$e.ToXml()
      foreach ($d in @($x.Event.EventData.Data)) { if ($d.Name) { $h[[string]$d.Name] = [string]$d.'#text' } }
    } catch {}
    $msg = [string]$e.Message
    $file = $h['FileName']; if (-not $file) { $file = $h['Name'] }; if (-not $file) { $file = Field $msg 'File Name' }
    $friendly = $h['FriendlyName']; if (-not $friendly) { $friendly = Field $msg 'Friendly Name' }
    $total = $null; if ($h['TotalTime']) { $total = Millis $h['TotalTime'] } else { $total = Millis (Field $msg 'Total Time') }
    $degr = $null; if ($h['DegradationTime']) { $degr = Millis $h['DegradationTime'] } else { $degr = Millis (Field $msg 'Degradation Time') }
    $items += @{ ts = (Ms $e.TimeCreated); id = [int]$e.Id; file = $file; name = $friendly; total_ms = $total; degr_ms = $degr }
  }
  Emit @{ ok = $true; days = $days; items = $items }
} catch {
  if ($_.FullyQualifiedErrorId -like '*NoMatchingEventsFound*') { Emit @{ ok = $true; days = $days; items = @() } }
  else { Emit @{ ok = $false; days = $days; items = @(); error = $_.Exception.Message } }
}
