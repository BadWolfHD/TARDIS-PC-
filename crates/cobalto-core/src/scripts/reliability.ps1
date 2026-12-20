# Cobalto - cronologia della stabilita' di Windows, come la tiene il Monitor affidabilita' (sola lettura).
# Legge due classi che Windows stesso compila: l'indice di stabilita' (1-10) e gli eventi di affidabilita'.
# Se Windows non le tiene (attivita' RAC spenta, criterio disattivato, PC nuovo) lo dice, senza inventare nulla.
$p = $null
try { $p = $env:COBALTO_PARAMS | ConvertFrom-Json } catch {}
$days = 30
if ($p -and $p.days) { $days = [int]$p.days }
if ($days -lt 7) { $days = 7 }
if ($days -gt 90) { $days = 90 }
$start = (Get-Date).Date.AddDays(-($days - 1))
$metrics = @()
$events = @()
$err = ''
try {
  $m = @(Get-CimInstance -ClassName Win32_ReliabilityStabilityMetrics -ErrorAction Stop)
  foreach ($r in $m) {
    $d = $r.EndMeasurementDate
    if ($null -eq $d) { $d = $r.TimeGenerated }
    if ($null -eq $d) { continue }
    if ($d -lt $start) { continue }
    $metrics += @{ day = $d.ToString('yyyy-MM-dd'); ts = (Ms $d); idx = [double]$r.SystemStabilityIndex }
  }
} catch { $err = $_.Exception.Message }
try {
  $recs = @(Get-CimInstance -ClassName Win32_ReliabilityRecords -ErrorAction Stop)
  $recs = @($recs | Where-Object { $null -ne $_.TimeGenerated -and $_.TimeGenerated -ge $start } | Sort-Object -Property TimeGenerated -Descending | Select-Object -First 1500)
  foreach ($r in $recs) {
    $msg = ''
    try { $msg = ([string]$r.Message).Split("`n")[0].Trim(); if ($msg.Length -gt 160) { $msg = $msg.Substring(0,160) } } catch {}
    $events += @{ day = $r.TimeGenerated.ToString('yyyy-MM-dd'); ts = (Ms $r.TimeGenerated); source = [string]$r.SourceName; id = [int]$r.EventIdentifier; product = [string]$r.ProductName; msg = $msg }
  }
} catch { if (-not $err) { $err = $_.Exception.Message } }
Emit @{ days = $days; metrics = $metrics; events = $events; error = $err }
