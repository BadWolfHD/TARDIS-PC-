# TARDIS PC - requisiti di sistema di un gioco Steam (rete: invia a Steam SOLO il numero dell'app).
# Eseguito unicamente dopo un consenso esplicito dell'utente.
$p = $env:TARDIS_PARAMS | ConvertFrom-Json
$id = [string]$p.app_id
if ($id -notmatch '^[0-9]{1,10}$') { throw 'app id non valido' }
$url = 'https://store.steampowered.com/api/appdetails?appids=' + $id + '&filters=pc_requirements&l=italian'
$r = Invoke-RestMethod -Uri $url -TimeoutSec 15 -UseBasicParsing
Emit @{ raw = $r }
