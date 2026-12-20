# Cobalto - batteria: capacità di progetto, capacità attuale e cicli di carica, come li dichiara Windows (sola lettura).
$out = @{ present = $false }
try {
  $b = @(Get-CimInstance -ClassName Win32_Battery -ErrorAction Stop)
  if ($b.Count -gt 0) {
    $out.present = $true
    $out.name = [string]$b[0].Name
    $out.charge_pct = $b[0].EstimatedChargeRemaining
  }
} catch { }
if ($out.present) {
  try {
    $d = @(Get-CimInstance -Namespace 'root\wmi' -ClassName BatteryStaticData -ErrorAction Stop)
    $out.design_mwh = ($d | Measure-Object -Property DesignedCapacity -Sum).Sum
  } catch { }
  try {
    $f = @(Get-CimInstance -Namespace 'root\wmi' -ClassName BatteryFullChargedCapacity -ErrorAction Stop)
    $out.full_mwh = ($f | Measure-Object -Property FullChargedCapacity -Sum).Sum
  } catch { }
  try {
    $c = @(Get-CimInstance -Namespace 'root\wmi' -ClassName BatteryCycleCount -ErrorAction Stop)
    $out.cycles = ($c | Measure-Object -Property CycleCount -Maximum).Maximum
  } catch { }
}
Emit $out
