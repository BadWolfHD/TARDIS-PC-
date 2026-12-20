# Cobalto - installa gli aggiornamenti di Windows Update SCELTI dall'utente, con l'API ufficiale di Windows (Microsoft.Update.Session).
# Non riavvia il PC: se serve un riavvio lo segnala e basta. Gli identificatori arrivano dall'ultima ricerca fatta da Cobalto.
$p = $env:COBALTO_PARAMS | ConvertFrom-Json
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) { Emit @{ need_admin = $true }; return }
$wanted = @(@($p.ids) | ForEach-Object { ([string]$_).ToLower() } | Where-Object { $_ -match '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$' })
if ($wanted.Count -eq 0) { throw 'nessun aggiornamento valido' }
$out = [ordered]@{ items = @(); missing = @(); blocked = @(); reboot = $false }
try {
  $session = New-Object -ComObject Microsoft.Update.Session
  $searcher = $session.CreateUpdateSearcher()
  $r = $searcher.Search('IsInstalled=0 and IsHidden=0')
  $coll = New-Object -ComObject Microsoft.Update.UpdateColl
  $found = @{}
  foreach ($u in $r.Updates) {
    $id = ([string]$u.Identity.UpdateID).ToLower()
    if ($wanted -contains $id) {
      # Firmware, BIOS/UEFI e microcodice non si installano mai da Cobalto (stessa regola del nucleo).
      $cats = @(); foreach ($c in $u.Categories) { $cats += [string]$c.Name }
      if (([string]$u.Title + ' ' + ($cats -join ' ')) -match '(?i)firmware|bios|uefi|microcode') { $out.blocked += $id; $found[$id] = ''; continue }
      if (-not $u.EulaAccepted) { $u.AcceptEula() }
      [void]$coll.Add($u)
      $found[$id] = [string]$u.Title
    }
  }
  foreach ($id in $wanted) { if (-not $found.ContainsKey($id)) { $out.missing += $id } }
  if ($coll.Count -gt 0) {
    $dl = $session.CreateUpdateDownloader()
    $dl.Updates = $coll
    [void]$dl.Download()
    $inst = $session.CreateUpdateInstaller()
    $inst.Updates = $coll
    $res = $inst.Install()
    $i = 0
    foreach ($u in $coll) {
      $ur = $res.GetUpdateResult($i)
      $out.items += @{ id = ([string]$u.Identity.UpdateID).ToLower(); title = [string]$u.Title; result_code = [int]$ur.ResultCode; hresult = [int]$ur.HResult }
      $i++
    }
    $out.reboot = [bool]$res.RebootRequired
  }
} catch { $out.error = $_.Exception.Message }
Emit $out
