# Cobalto - pulizie che non si fanno semplicemente eliminando file. MODIFICA IL SISTEMA (solo dopo conferma dell'utente).
# Le operazioni sono un elenco chiuso: qualunque altro valore viene rifiutato.
$p = $env:COBALTO_PARAMS | ConvertFrom-Json
switch ([string]$p.op) {
  'recycle_size' {
    # Sola lettura: conta gli elementi del Cestino dell'utente.
    $n = 0; $b = [int64]0
    try {
      $ns = (New-Object -ComObject Shell.Application).NameSpace(0xA)
      foreach ($i in @($ns.Items())) {
        $n++
        try { $b += [int64]($i.ExtendedProperty('System.Size')) } catch {}
      }
    } catch { Emit @{ error = $_.Exception.Message }; exit 0 }
    Emit @{ count = $n; bytes = $b }
  }
  'recycle_clear' {
    try { Clear-RecycleBin -Force -ErrorAction Stop } catch { if ($_.Exception.Message -notmatch 'vuot|empty') { throw } }
    Emit @{ ok = $true }
  }
  'delivery_opt' {
    Delete-DeliveryOptimizationCache -Force -ErrorAction Stop
    Emit @{ ok = $true }
  }
  'component_store' {
    # Pulizia ufficiale dell'archivio componenti. NON usa /ResetBase (irreversibile): gli aggiornamenti restano disinstallabili.
    $exe = Join-Path $env:windir 'System32\dism.exe'
    & $exe /Online /Cleanup-Image /StartComponentCleanup | Out-Null
    Emit @{ ok = ($LASTEXITCODE -eq 0); code = $LASTEXITCODE }
  }
  default { throw 'operazione di pulizia sconosciuta' }
}
