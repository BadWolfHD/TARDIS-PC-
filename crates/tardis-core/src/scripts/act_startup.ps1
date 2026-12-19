# TARDIS PC - abilita/disabilita una voce di avvio nello stesso modo di Gestione attivita'
# (valore binario in StartupApproved). Non cancella nulla: la voce resta dov'e'.
$p = $env:TARDIS_PARAMS | ConvertFrom-Json
$ap = [string]$p.approved_path; $name = [string]$p.name
if (-not (Test-Path $ap)) { New-Item -Path $ap -Force | Out-Null }
$prev = $null
try { $prev = (Get-ItemProperty -Path $ap -Name $name -ErrorAction Stop).$name } catch {}
$prevInts = $null
if ($prev -is [byte[]]) { $prevInts = @($prev | ForEach-Object { [int]$_ }) }
if ([string]$p.mode -eq 'read') {
  Emit @{ previous=$prevInts; name=$name }
  exit 0
}
if ([string]$p.mode -eq 'restore') {
  if ($p.previous -ne $null) {
    $bytes = [byte[]]@($p.previous | ForEach-Object { [byte]$_ })
    New-ItemProperty -Path $ap -Name $name -Value $bytes -PropertyType Binary -Force | Out-Null
  } else {
    Remove-ItemProperty -Path $ap -Name $name -ErrorAction SilentlyContinue
  }
} else {
  if ($p.enable) { $bytes = [byte[]](2,0,0,0,0,0,0,0,0,0,0,0) } else { $bytes = [byte[]](3,0,0,0,0,0,0,0,0,0,0,0) }
  New-ItemProperty -Path $ap -Name $name -Value $bytes -PropertyType Binary -Force | Out-Null
}
Emit @{ previous=$prevInts; name=$name }
