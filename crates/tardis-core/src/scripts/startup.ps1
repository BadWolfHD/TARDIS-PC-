# TARDIS PC - programmi all'avvio (sola lettura): chiavi Run e cartelle Esecuzione automatica,
# con lo stato abilitato/disabilitato scelto in Gestione attivita' (StartupApproved).
$items = @()
function Exe-Of([string]$cmd) {
  if (-not $cmd) { return '' }
  $c = $cmd.Trim()
  if ($c.StartsWith('"')) { $i = $c.IndexOf('"', 1); if ($i -gt 0) { return $c.Substring(1, $i - 1) } }
  $m = [regex]::Match($c, '^(.+?\.(exe|bat|cmd|lnk|com))', 'IgnoreCase')
  if ($m.Success) { return $m.Groups[1].Value }
  return $c
}
function Approved([string]$approvedPath, [string]$name) {
  try {
    $v = (Get-ItemProperty -Path $approvedPath -Name $name -ErrorAction Stop).$name
    if ($v -is [byte[]] -and $v.Length -gt 0) { if (($v[0] -band 1) -eq 1) { return $false } else { return $true } }
  } catch {}
  return $true
}
$locs = @(
  @{ run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; ap='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'; scope='user'; id='hkcu_run' },
  @{ run='HKLM:\Software\Microsoft\Windows\CurrentVersion\Run'; ap='HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'; scope='machine'; id='hklm_run' },
  @{ run='HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run'; ap='HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32'; scope='machine'; id='hklm_run32' }
)
foreach ($l in $locs) {
  try {
    $k = Get-Item -Path $l.run -ErrorAction Stop
    foreach ($n in $k.GetValueNames()) {
      if (-not $n) { continue }
      $cmd = [string]$k.GetValue($n)
      $exe = Exe-Of $cmd
      $pub = ''; $exists = $false; $size = $null
      try { if ($exe -and (Test-Path -LiteralPath $exe)) { $exists = $true; $fi = Get-Item -LiteralPath $exe; $size = $fi.Length; $pub = [string]$fi.VersionInfo.CompanyName } } catch {}
      $items += @{ id=$l.id; name=$n; command=$cmd; exe=$exe; scope=$l.scope; location=$l.run; approved_path=$l.ap;
                   enabled=(Approved $l.ap $n); publisher=$pub; exists=$exists; size=$size; kind='registry' }
    }
  } catch {}
}
$folders = @(
  @{ path=[Environment]::GetFolderPath('Startup'); ap='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder'; scope='user'; id='startup_user' },
  @{ path=[Environment]::GetFolderPath('CommonStartup'); ap='HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder'; scope='machine'; id='startup_common' }
)
foreach ($f in $folders) {
  try {
    foreach ($fi in @(Get-ChildItem -LiteralPath $f.path -File -ErrorAction Stop)) {
      if ($fi.Name -eq 'desktop.ini') { continue }
      $items += @{ id=$f.id; name=$fi.Name; command=$fi.FullName; exe=$fi.FullName; scope=$f.scope; location=$f.path; approved_path=$f.ap;
                   enabled=(Approved $f.ap $fi.Name); publisher=''; exists=$true; size=$fi.Length; kind='folder' }
    }
  } catch {}
}
Emit @{ items=$items }
