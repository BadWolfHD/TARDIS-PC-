<#
 Scarica NVIDIA Profile Inspector (Orbmu2k, licenza MIT; NON è un prodotto NVIDIA) dalla release ufficiale su GitHub e lo
 mette in src-tauri/resources/nvidiaprofileinspector, da dove la compilazione lo incorpora in Cobalto.exe.
 - Versione FISSATA (parametro -Version). Il file scaricato è sempre «nvidiaProfileInspector.zip» (così lo pubblica il
   flusso di rilascio del progetto, letto nel suo repository alla versione indicata).
 - Se esiste scripts/npi.expected.sha256 l'impronta SHA-256 del file .zip DEVE coincidere; altrimenti viene solo calcolata
   e stampata (fissala nel file per build riproducibili e confrontala con una fonte indipendente).
 - Scrive npi.sha256 (impronta dell'eseguibile): Cobalto la incorpora e la usa per rifiutare un eseguibile manomesso.
 - Aggiunge il testo della licenza MIT accanto all'eseguibile.
#>
param(
  [string]$Version = "3.0.2.3",
  [string]$Out = (Join-Path $PSScriptRoot "..\src-tauri\resources\nvidiaprofileinspector")
)
$ErrorActionPreference = "Stop"
$url = "https://github.com/Orbmu2k/nvidiaProfileInspector/releases/download/v$Version/nvidiaProfileInspector.zip"
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("npi-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $work | Out-Null
$zip = Join-Path $work "npi.zip"
Write-Host "Scarico $url"
Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
$zipHash = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLower()
$expectedFile = Join-Path $PSScriptRoot "npi.expected.sha256"
if (Test-Path $expectedFile) {
  $expected = (Get-Content $expectedFile -Raw).Trim().ToLower()
  if ($expected -ne $zipHash) { throw "Impronta SHA-256 del file .zip diversa da quella attesa ($zipHash)." }
  Write-Host "Impronta del .zip verificata: $zipHash"
} else {
  Write-Host "Impronta SHA-256 del .zip calcolata (non ancora fissata): $zipHash"
}
$ex = Join-Path $work "x"
Expand-Archive -Path $zip -DestinationPath $ex -Force
$exe = Get-ChildItem -Path $ex -Recurse -Filter "nvidiaProfileInspector.exe" | Select-Object -First 1
if (-not $exe) { throw "nvidiaProfileInspector.exe non è nell'archivio." }
if (Test-Path $Out) { Remove-Item -Recurse -Force $Out }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
# Si copiano tutti i file che stanno accanto all'eseguibile (l'archivio ufficiale contiene quelli necessari per avviarlo).
Copy-Item -Path (Join-Path $exe.Directory.FullName "*") -Destination $Out -Recurse -Force
$exeHash = (Get-FileHash -Algorithm SHA256 -Path (Join-Path $Out "nvidiaProfileInspector.exe")).Hash.ToLower()
Set-Content -Path (Join-Path $Out "npi.sha256") -Value $exeHash -NoNewline -Encoding ascii
Copy-Item -Path (Join-Path $PSScriptRoot "..\third-party\nvidiaProfileInspector-LICENSE.txt") -Destination (Join-Path $Out "LICENZA-NVIDIA-Profile-Inspector.txt") -Force
Write-Host "Versione: $Version  | SHA-256 eseguibile: $exeHash"
Get-ChildItem $Out -Recurse | ForEach-Object { Write-Host ("  " + $_.FullName.Substring($Out.Length) + "  " + $_.Length) }
Remove-Item -Recurse -Force $work
