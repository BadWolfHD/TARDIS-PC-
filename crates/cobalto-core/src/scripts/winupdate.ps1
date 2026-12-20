# Cobalto - ricerca aggiornamenti tramite Windows Update (Microsoft). Sola lettura:
# NON scarica ne' installa nulla. Richiede rete e puo' impiegare diversi secondi.
$out = [ordered]@{}
try {
  $session = New-Object -ComObject Microsoft.Update.Session
  $searcher = $session.CreateUpdateSearcher()
  $r = $searcher.Search("IsInstalled=0 and IsHidden=0")
  $items = @()
  foreach ($u in $r.Updates) {
    $type = 'software'
    if ($u.Type -eq 2) { $type = 'driver' }
    $cats = @(); foreach ($c in $u.Categories) { $cats += [string]$c.Name }
    $items += @{ id=[string]$u.Identity.UpdateID; title=[string]$u.Title; type=$type; categories=($cats -join ', '); reboot=[bool]$u.RebootRequired;
                 kb=((@($u.KBArticleIDs) | ForEach-Object { 'KB' + $_ }) -join ', ');
                 driver_manufacturer=[string]$u.DriverManufacturer; driver_model=[string]$u.DriverModel;
                 driver_version=[string]$u.DriverVerDate; severity=[string]$u.MsrcSeverity }
  }
  $out.updates = $items
  $out.count = $items.Count
} catch { $out.error = $_.Exception.Message }
Emit $out
