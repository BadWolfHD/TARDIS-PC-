# TARDIS PC - applicazioni installate dal registro di disinstallazione (sola lettura).
$paths = @('HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
           'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
           'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*')
$seen = @{}
$apps = @()
foreach ($p in $paths) {
  foreach ($e in @(Get-ItemProperty -Path $p -ErrorAction SilentlyContinue)) {
    if (-not $e.DisplayName) { continue }
    if ($e.SystemComponent -eq 1) { continue }
    if ($e.ParentKeyName) { continue }
    $key = ([string]$e.DisplayName).ToLower() + '|' + [string]$e.DisplayVersion
    if ($seen.ContainsKey($key)) { continue }
    $seen[$key] = $true
    $apps += @{ name=[string]$e.DisplayName; version=[string]$e.DisplayVersion; publisher=[string]$e.Publisher;
                install_date=[string]$e.InstallDate; size_kb=$e.EstimatedSize; location=[string]$e.InstallLocation }
  }
}
Emit @{ apps=$apps }
