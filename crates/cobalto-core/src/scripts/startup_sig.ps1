# Cobalto - firma digitale dei programmi che partono con Windows (sola lettura, solo su richiesta dell'utente).
# Per verificare un certificato Windows puo' collegarsi ai server delle autorita' di certificazione (revoche).
# Cobalto non invia nulla di suo e non controlla altro che le firme dei percorsi indicati.
$p = $null
try { $p = $env:COBALTO_PARAMS | ConvertFrom-Json } catch {}
$res = @()
if ($p -and $p.paths) {
  foreach ($path in @($p.paths)) {
    $path = [string]$path
    $row = @{ path = $path; status = 'unknown'; signer = '' }
    try {
      if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { $row.status = 'missing' }
      else {
        $s = Get-AuthenticodeSignature -LiteralPath $path -ErrorAction Stop
        $st = [string]$s.Status
        if ($st -eq 'Valid') { $row.status = 'valid' }
        elseif ($st -eq 'NotSigned') { $row.status = 'unsigned' }
        elseif ($st -eq 'UnknownError') { $row.status = 'unknown' }
        else { $row.status = 'invalid' }
        $row.detail = $st
        if ($s.SignerCertificate) {
          $subj = [string]$s.SignerCertificate.Subject
          $m = [regex]::Match($subj, 'CN=("([^"]+)"|([^,]+))')
          if ($m.Success) { if ($m.Groups[2].Success) { $row.signer = $m.Groups[2].Value } else { $row.signer = $m.Groups[3].Value.Trim() } }
        }
      }
    } catch { $row.status = 'unknown'; $row.detail = $_.Exception.Message }
    $res += $row
  }
}
Emit @{ items = $res }
