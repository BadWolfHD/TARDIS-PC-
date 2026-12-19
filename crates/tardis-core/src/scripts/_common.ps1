# TARDIS PC - funzioni comuni (inserite in testa a ogni script).
# Tutti gli script sono di SOLA LETTURA salvo quelli con prefisso "act_".
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}
function Ms($d) {
  if ($d -eq $null) { return $null }
  try { return ([DateTimeOffset]([datetime]$d)).ToUnixTimeMilliseconds() } catch { return $null }
}
function RegVal($path, $name) {
  try { return (Get-ItemProperty -Path $path -Name $name -ErrorAction Stop).$name } catch { return $null }
}
function Emit($obj) {
  $json = $obj | ConvertTo-Json -Depth 8 -Compress
  [Console]::Out.Write($json)
}
