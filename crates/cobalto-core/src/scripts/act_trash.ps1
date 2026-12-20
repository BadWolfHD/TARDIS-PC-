# Cobalto - sposta file nel CESTINO (non li elimina per sempre). Parte solo dopo la conferma dell'utente.
# Riceve solo percorsi già verificati dal nucleo. Rifiuta ciò che non è un file su un disco fisso.
$p = $env:COBALTO_PARAMS | ConvertFrom-Json
Add-Type -AssemblyName Microsoft.VisualBasic
$res = @()
foreach ($path in @($p.paths)) {
  $r = @{ path = [string]$path; ok = $false }
  try {
    $item = Get-Item -LiteralPath $path -Force -ErrorAction Stop
    if ($item.PSIsContainer) { throw 'non è un file' }
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'è un collegamento' }
    $drive = New-Object System.IO.DriveInfo ($item.PSDrive.Name + ':')
    if ($drive.DriveType -ne [System.IO.DriveType]::Fixed) { throw 'non è su un disco fisso: il Cestino potrebbe non essere usato' }
    # AllDialogs: se il file è troppo grande per il Cestino, Windows lo chiede invece di eliminarlo in silenzio.
    [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($path, [Microsoft.VisualBasic.FileIO.UIOption]::AllDialogs, [Microsoft.VisualBasic.FileIO.RecycleOption]::SendToRecycleBin, [Microsoft.VisualBasic.FileIO.UICancelOption]::ThrowException)
    $r.ok = -not (Test-Path -LiteralPath $path)
    if (-not $r.ok) { $r.error = 'il file è ancora al suo posto' }
  } catch { $r.error = [string]$_.Exception.Message }
  $res += $r
}
Emit @{ results = $res }
