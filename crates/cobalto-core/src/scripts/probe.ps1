# Cobalto - sonda live (sola lettura). Processo persistente: stampa una riga JSON ogni ciclo.
# Legge solo contatori prestazioni di Windows e, se presente, il provider WMI di
# LibreHardwareMonitor/OpenHardwareMonitor gia' in esecuzione. Non modifica nulla.
$ErrorActionPreference = 'SilentlyContinue'
$ProgressPreference = 'SilentlyContinue'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}

$have = @{}
foreach ($n in 'GPU Engine','GPU Adapter Memory','Thermal Zone Information','Processor Information') {
  $s = Get-Counter -ListSet $n -ErrorAction SilentlyContinue
  $have[$n] = [bool]$s
}

# Se Cobalto si chiude (anche in modo brusco) questa sonda non deve restare in vita: finirebbe per tenere
# occupata la cartella da cui e' stato avviato il programma. Controlla il processo padre a ogni giro.
$parentPid = 0
[void][int]::TryParse([string]$env:COBALTO_PARENT_PID, [ref]$parentPid)

while ($true) {
  if ($parentPid -gt 0 -and -not (Get-Process -Id $parentPid -ErrorAction SilentlyContinue)) { exit 0 }
  $o = @{ ts = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }
  $paths = @()
  if ($have['Processor Information']) { $paths += '\Processor Information(_Total)\% Processor Performance' }
  if ($have['GPU Engine']) { $paths += '\GPU Engine(*)\Utilization Percentage' }
  if ($have['GPU Adapter Memory']) { $paths += '\GPU Adapter Memory(*)\Dedicated Usage'; $paths += '\GPU Adapter Memory(*)\Shared Usage' }
  if ($have['Thermal Zone Information']) { $paths += '\Thermal Zone Information(*)\Temperature' }
  if ($paths.Count -gt 0) {
    $c = Get-Counter -Counter $paths -ErrorAction SilentlyContinue
    if ($c) {
      $eng = @{}; $ded = @{}; $shr = @{}; $tz = @()
      foreach ($s in $c.CounterSamples) {
        $p = $s.Path
        if ($p -match 'processor performance$') { $o.cpu_perf = [double]$s.CookedValue }
        elseif ($p -match 'gpu engine\(.*_luid_(0x[0-9a-f]+_0x[0-9a-f]+)_phys_\d+_eng_\d+_engtype_([^)]+)\)') {
          $k = $Matches[1] + '|' + $Matches[2]
          if ($eng.ContainsKey($k)) { $eng[$k] += $s.CookedValue } else { $eng[$k] = $s.CookedValue }
        }
        elseif ($p -match 'gpu adapter memory\(luid_(0x[0-9a-f]+_0x[0-9a-f]+)_phys_\d+\)\\dedicated usage') { $ded[$Matches[1]] = [double]$s.CookedValue }
        elseif ($p -match 'gpu adapter memory\(luid_(0x[0-9a-f]+_0x[0-9a-f]+)_phys_\d+\)\\shared usage') { $shr[$Matches[1]] = [double]$s.CookedValue }
        elseif ($p -match 'thermal zone information\(([^)]+)\)\\temperature') { $tz += @{ name=$s.InstanceName; kelvin=[double]$s.CookedValue } }
      }
      $luids = @{}
      foreach ($k in $eng.Keys) { $l = $k.Split('|')[0]; $luids[$l] = $true }
      foreach ($l in $ded.Keys) { $luids[$l] = $true }
      $g = @()
      foreach ($l in $luids.Keys) {
        $u = 0.0
        foreach ($k in $eng.Keys) { if ($k.StartsWith($l + '|') -and $eng[$k] -gt $u) { $u = $eng[$k] } }
        $g += @{ luid=$l; util=[Math]::Min(100.0, $u); dedicated=$ded[$l]; shared=$shr[$l] }
      }
      $o.gpu = $g
      $o.thermal = $tz
    }
  }
  foreach ($ns in 'root\LibreHardwareMonitor','root\OpenHardwareMonitor') {
    $sn = Get-CimInstance -Namespace $ns -ClassName Sensor -ErrorAction SilentlyContinue
    if ($sn) {
      $o.lhm_ns = $ns
      $o.lhm = @($sn | ForEach-Object { @{ name=$_.Name; type=[string]$_.SensorType; value=$_.Value; identifier=[string]$_.Identifier } })
      break
    }
  }
  # Se nessuno legge piu' l'uscita (Cobalto chiuso) la scrittura fallisce: si esce invece di girare a vuoto.
  $line = $o | ConvertTo-Json -Depth 6 -Compress
  $wrote = $true
  try {
    $ErrorActionPreference = 'Stop'
    [Console]::Out.WriteLine($line)
    [Console]::Out.Flush()
  } catch { $wrote = $false } finally { $ErrorActionPreference = 'SilentlyContinue' }
  if (-not $wrote) { exit 0 }
  Start-Sleep -Milliseconds 800
}
