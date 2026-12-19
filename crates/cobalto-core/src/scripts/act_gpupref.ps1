# Cobalto - preferenza della scheda video per programma (Impostazioni di Windows > Sistema > Schermo > Grafica).
# Windows la conserva in HKCU\Software\Microsoft\DirectX\UserGpuPreferences: nome del valore = percorso dell'eseguibile.
# op = get (sola lettura) | set | remove. Nessun altro valore del registro viene toccato.
$p = $env:COBALTO_PARAMS | ConvertFrom-Json
$sub = 'Software\Microsoft\DirectX\UserGpuPreferences'
function Test-Exe([string]$e) {
  return ([System.IO.Path]::IsPathRooted($e) -and $e.ToLower().EndsWith('.exe') -and $e -notmatch '[*?<>|"]')
}
switch ([string]$p.op) {
  'get' {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($sub, $false)
    $items = @()
    foreach ($e in @($p.exes)) {
      if (-not (Test-Exe ([string]$e))) { throw 'percorso non valido' }
      $v = $null
      if ($k) { $v = $k.GetValue([string]$e, $null) }
      $items += @{ exe = [string]$e; value = $v }
    }
    if ($k) { $k.Close() }
    Emit @{ items = @($items) }
  }
  'set' {
    $e = [string]$p.exe; $d = [string]$p.data
    if (-not (Test-Exe $e)) { throw 'percorso non valido' }
    if ($d -notmatch '^([A-Za-z]+=[0-9]+;)+$') { throw 'valore non valido' }
    $k = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($sub)
    $k.SetValue($e, $d, [Microsoft.Win32.RegistryValueKind]::String)
    $k.Close()
    Emit @{ ok = $true }
  }
  'remove' {
    $e = [string]$p.exe
    if (-not (Test-Exe $e)) { throw 'percorso non valido' }
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($sub, $true)
    if ($k) { $k.DeleteValue($e, $false); $k.Close() }
    Emit @{ ok = $true }
  }
  default { throw 'operazione sconosciuta' }
}
