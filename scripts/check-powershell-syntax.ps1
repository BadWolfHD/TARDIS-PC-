<# Verifica la sintassi di TUTTI gli script PowerShell incorporati nell'app con il parser di PowerShell.
   Va eseguito su Windows (in CI lo è). Esce con codice 1 se trova errori. #>
param([string]$Dir = (Join-Path $PSScriptRoot "..\crates\cobalto-core\src\scripts"))
$common = Get-Content -Raw -Encoding UTF8 (Join-Path $Dir "_common.ps1")
$bad = 0
foreach ($f in Get-ChildItem $Dir -Filter *.ps1) {
  $text = Get-Content -Raw -Encoding UTF8 $f.FullName
  if ($f.Name -ne "_common.ps1") { $text = $common + "`n" + $text }
  $errs = $null; $tok = $null
  [void][System.Management.Automation.Language.Parser]::ParseInput($text, [ref]$tok, [ref]$errs)
  if ($errs.Count -gt 0) { $bad++; foreach ($e in $errs) { Write-Host ("{0} riga {1}: {2}" -f $f.Name, $e.Extent.StartLineNumber, $e.Message) } }
  else { Write-Host ("{0}: sintassi corretta" -f $f.Name) }
}
if ($bad -gt 0) { Write-Host "Script con errori: $bad"; exit 1 }
