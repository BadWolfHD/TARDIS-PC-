# Cobalto - app NVIDIA. La cerca tra le app del menu Start di Windows e, SOLO se l'utente lo chiede, la apre.
# op = find (sola lettura) | open. Non legge né cambia impostazioni dell'app o del driver.
# L'identificativo dell'app viene sempre letto qui da Windows (Get-StartApps), mai dai parametri.
$p = $env:COBALTO_PARAMS | ConvertFrom-Json
$app = $null
try {
  $app = @(Get-StartApps | Where-Object { $_.Name -eq 'NVIDIA app' }) | Select-Object -First 1
} catch { $app = $null }
switch ([string]$p.op) {
  'find' { Emit @{ found = [bool]($null -ne $app) } }
  'open' {
    if ($null -eq $app) { throw 'app NVIDIA non trovata' }
    Start-Process -FilePath 'explorer.exe' -ArgumentList ('shell:AppsFolder\' + [string]$app.AppID)
    Emit @{ ok = $true }
  }
  default { throw 'operazione sconosciuta' }
}
