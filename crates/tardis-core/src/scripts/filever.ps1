# TARDIS PC - informazioni di versione di file eseguibili (sola lettura).
$p = $env:TARDIS_PARAMS | ConvertFrom-Json
$res = @()
foreach ($path in @($p.paths)) {
  $r = @{ path=[string]$path; exists=$false }
  try {
    if (Test-Path -LiteralPath $path) {
      $fi = Get-Item -LiteralPath $path
      $r.exists = $true; $r.size = $fi.Length; $r.modified_ms = (Ms $fi.LastWriteTime)
      $r.file_version = [string]$fi.VersionInfo.FileVersion; $r.product_version = [string]$fi.VersionInfo.ProductVersion
      $r.company = [string]$fi.VersionInfo.CompanyName
    }
  } catch { $r.error = $_.Exception.Message }
  $res += $r
}
Emit @{ files=$res }
