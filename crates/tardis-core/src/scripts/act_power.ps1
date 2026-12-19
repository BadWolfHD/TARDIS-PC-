# TARDIS PC - cambia il piano di alimentazione attivo tra quelli GIA' esistenti.
$p = $env:TARDIS_PARAMS | ConvertFrom-Json
$guid = ([string]$p.guid).ToLower()
if ($guid -notmatch '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$') { throw 'GUID non valido' }
$cur = (powercfg /getactivescheme | Out-String)
$prev = ''
if ($cur -match '([0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12})') { $prev = $Matches[1].ToLower() }
if ([string]$p.mode -eq 'read') { Emit @{ previous_guid=$prev; guid=$guid }; exit 0 }
$out = & powercfg /setactive $guid 2>&1
if ($LASTEXITCODE -ne 0) { throw ('powercfg: ' + ($out -join ' ')) }
Emit @{ previous_guid=$prev; guid=$guid }
