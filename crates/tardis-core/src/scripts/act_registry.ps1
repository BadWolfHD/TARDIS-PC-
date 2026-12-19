# TARDIS PC - valori di registro DWORD predefiniti (percorsi decisi dal programma, mai dall'utente).
# mode=read    : legge i valori correnti
# mode=apply   : scrive i nuovi valori e restituisce quelli PRECEDENTI (per il backup)
# mode=restore : rimette i valori salvati (se non esistevano, li rimuove)
$p = $env:TARDIS_PARAMS | ConvertFrom-Json
$mode = [string]$p.mode
$result = @()
foreach ($it in @($p.items)) {
  $path = [string]$it.path; $name = [string]$it.name
  $before = @{ path=$path; name=$name; existed=$false; value=$null }
  try {
    $cur = Get-ItemProperty -Path $path -Name $name -ErrorAction Stop
    $before.existed = $true
    $before.value = [int64]$cur.$name
  } catch {}
  $result += $before
  if ($mode -eq 'apply') {
    if (-not (Test-Path $path)) { New-Item -Path $path -Force | Out-Null }
    New-ItemProperty -Path $path -Name $name -Value ([int]$it.value) -PropertyType DWord -Force | Out-Null
  } elseif ($mode -eq 'restore') {
    if ($it.existed) {
      if (-not (Test-Path $path)) { New-Item -Path $path -Force | Out-Null }
      New-ItemProperty -Path $path -Name $name -Value ([int]$it.value) -PropertyType DWord -Force | Out-Null
    } else {
      Remove-ItemProperty -Path $path -Name $name -ErrorAction SilentlyContinue
    }
  }
}
Emit @{ items=$result }
