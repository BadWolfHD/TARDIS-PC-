# TARDIS PC - driver installati e dispositivi con errori (sola lettura).
$out = [ordered]@{}
$errs = [ordered]@{}
try {
  $out.drivers = @(Get-CimInstance Win32_PnPSignedDriver | Where-Object { $_.DeviceName } | ForEach-Object {
    @{ name=$_.DeviceName; class=$_.DeviceClass; version=$_.DriverVersion; date_ms=(Ms $_.DriverDate);
       manufacturer=$_.Manufacturer; provider=$_.DriverProviderName; inf=$_.InfName; signed=$_.IsSigned; device_id=$_.DeviceID }
  })
} catch { $errs.drivers = $_.Exception.Message }
try {
  $out.problems = @(Get-CimInstance Win32_PnPEntity | Where-Object { $_.ConfigManagerErrorCode -ne 0 } | ForEach-Object {
    @{ name=$_.Name; class=$_.PNPClass; code=$_.ConfigManagerErrorCode; status=$_.Status; device_id=$_.DeviceID }
  })
} catch { $errs.problems = $_.Exception.Message }
$out.errors = $errs
Emit $out
