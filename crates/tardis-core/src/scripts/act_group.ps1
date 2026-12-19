# TARDIS PC - aggiunge/rimuove l'utente corrente dal gruppo "Performance Log Users"
# (permette la misurazione FPS senza avviare il programma come amministratore).
$p = $env:TARDIS_PARAMS | ConvertFrom-Json
$me = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
$group = 'Performance Log Users'
$was = $false
try { $was = [bool](@(Get-LocalGroupMember -Group $group -ErrorAction Stop | Where-Object { $_.Name -eq $me }).Count -gt 0) } catch {}
if ([string]$p.mode -eq 'read') { Emit @{ user=$me; was_member=$was }; exit 0 }
if ([string]$p.mode -eq 'remove') {
  Remove-LocalGroupMember -Group $group -Member $me -ErrorAction Stop
} else {
  if (-not $was) { Add-LocalGroupMember -Group $group -Member $me -ErrorAction Stop }
}
Emit @{ user=$me; was_member=$was }
