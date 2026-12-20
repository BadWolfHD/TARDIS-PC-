# Cobalto - durata degli ultimi avvii di Windows, come li ha misurati Windows stesso (registro eventi, sola lettura).
# Evento 100 di Diagnostics-Performance: il dato «BootTime» è in millisecondi.
$res = @()
try {
  $ev = @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Diagnostics-Performance/Operational'; Id = 100 } -MaxEvents 40 -ErrorAction Stop)
  foreach ($e in $ev) {
    $x = [xml]$e.ToXml()
    $bt = $null
    foreach ($d in @($x.Event.EventData.Data)) { if ($d.Name -eq 'BootTime') { $bt = [double]$d.'#text' } }
    if ($null -ne $bt) { $res += @{ ts = (Ms $e.TimeCreated); boot_ms = $bt } }
  }
  Emit @{ ok = $true; boots = $res }
} catch {
  # Nessun evento (o registro non leggibile): non è un errore, semplicemente non c'è nulla da registrare.
  Emit @{ ok = $false; boots = @() }
}
