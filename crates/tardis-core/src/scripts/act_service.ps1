# TARDIS PC - tipo di avvio di UN servizio scelto da un elenco predefinito. Non ferma il servizio.
$p = $env:TARDIS_PARAMS | ConvertFrom-Json
$name = [string]$p.name
if ($name -notmatch '^[A-Za-z0-9_\.\-]+$') { throw 'nome servizio non valido' }
$svc = Get-CimInstance Win32_Service -Filter ("Name='" + $name + "'")
if (-not $svc) { throw 'servizio non trovato' }
$prevMode = [string]$svc.StartMode
$prevDelayed = [bool]$svc.DelayedAutoStart
if ([string]$p.mode -eq 'read') { Emit @{ previous_mode=$prevMode; previous_delayed=$prevDelayed; name=$name }; exit 0 }
$target = [string]$p.start_mode   # auto | delayed-auto | demand | disabled
if (@('auto','delayed-auto','demand','disabled') -notcontains $target) { throw 'modalita non valida' }
$out = & sc.exe config $name start= $target 2>&1
if ($LASTEXITCODE -ne 0) { throw ('sc.exe: ' + ($out -join ' ')) }
Emit @{ previous_mode=$prevMode; previous_delayed=$prevDelayed; name=$name }
