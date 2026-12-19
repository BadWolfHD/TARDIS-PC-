<#
 Scarica PresentMon (console, MIT) dalla release ufficiale su GitHub e lo mette in src-tauri/resources.
 - Versione fissata (parametro -Version). Il nome dell'asset segue l'esempio della documentazione ufficiale
   («PresentMon-2.3.1-x64.exe»): se cambia, lo script fallisce in modo evidente e l'app funziona comunque senza FPS.
 - Se esiste scripts/presentmon.expected.sha256 il file scaricato DEVE coincidere; altrimenti l'impronta viene
   solo calcolata e stampata (fissala nel file per build riproducibili).
 - Scrive presentmon.sha256 accanto all'eseguibile: l'app rifiuta di usarlo se l'impronta non coincide.
#>
param(
  [string]$Version = "2.3.1",
  [string]$Out = (Join-Path $PSScriptRoot "..\src-tauri\resources")
)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$asset = "PresentMon-$Version-x64.exe"
$url = "https://github.com/GameTechDev/PresentMon/releases/download/v$Version/$asset"
$dest = Join-Path $Out "PresentMon.exe"
Write-Host "Scarico $url"
Invoke-WebRequest -Uri $url -OutFile $dest -UseBasicParsing
$hash = (Get-FileHash -Algorithm SHA256 -Path $dest).Hash.ToLower()
$expectedFile = Join-Path $PSScriptRoot "presentmon.expected.sha256"
if (Test-Path $expectedFile) {
  $expected = (Get-Content $expectedFile -Raw).Trim().ToLower()
  if ($expected -ne $hash) { Remove-Item $dest -Force; throw "Impronta SHA-256 diversa da quella attesa ($hash)." }
  Write-Host "Impronta verificata: $hash"
} else {
  Write-Host "Impronta SHA-256 calcolata (non ancora fissata): $hash"
}
Set-Content -Path (Join-Path $Out "presentmon.sha256") -Value $hash -NoNewline -Encoding ascii
Write-Host "PresentMon pronto in $dest"
