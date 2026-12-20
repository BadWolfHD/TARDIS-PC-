# Cobalto - inventario hardware e configurazione (sola lettura).
# Ogni sezione e' indipendente: se una fallisce, l'errore viene riportato e le altre proseguono.
$out = [ordered]@{}
$errs = [ordered]@{}
function Section([string]$name, [scriptblock]$sb) {
  try { $out[$name] = & $sb } catch { $errs[$name] = $_.Exception.Message }
}

Section 'os' {
  $o = Get-CimInstance Win32_OperatingSystem
  $cs = Get-CimInstance Win32_ComputerSystem
  $laptopTypes = 8,9,10,11,12,14,18,21,30,31,32
  $isLaptop = $false
  foreach ($e in @(Get-CimInstance Win32_SystemEnclosure)) {
    foreach ($t in @($e.ChassisTypes)) { if ($laptopTypes -contains [int]$t) { $isLaptop = $true } }
  }
  @{ caption=$o.Caption; version=$o.Version; build=$o.BuildNumber; arch=$o.OSArchitecture;
     hostname=$env:COMPUTERNAME; user=$env:USERNAME;
     last_boot_ms=(Ms $o.LastBootUpTime); install_ms=(Ms $o.InstallDate);
     manufacturer=$cs.Manufacturer; model=$cs.Model; is_laptop=$isLaptop }
}

Section 'cpu' {
  $all = @(Get-CimInstance Win32_Processor)
  $c = $all[0]
  $cores = ($all | Measure-Object -Property NumberOfCores -Sum).Sum
  $threads = ($all | Measure-Object -Property NumberOfLogicalProcessors -Sum).Sum
  # Revisione del microcode, solo lettura del registro: se non c'è o non è leggibile resta vuota.
  $mc = $null
  try {
    $r = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0' -ErrorAction Stop).'Update Revision'
    if ($r -is [byte[]] -and $r.Length -ge 8) {
      $lo = [BitConverter]::ToUInt32($r, 0); $hi = [BitConverter]::ToUInt32($r, 4)
      if ($hi -ne 0 -and $lo -eq 0) { $mc = ('0x{0:X}' -f $hi) }
      elseif ($lo -ne 0 -and $hi -eq 0) { $mc = ('0x{0:X}' -f $lo) }
      elseif ($lo -ne 0 -and $hi -ne 0) { $mc = ('0x{0:X8}{1:X8}' -f $hi, $lo) }
    }
  } catch {}
  @{ name=([string]$c.Name).Trim(); manufacturer=$c.Manufacturer; cores=$cores; threads=$threads;
     max_mhz=$c.MaxClockSpeed; l2_kb=$c.L2CacheSize; l3_kb=$c.L3CacheSize; socket=$c.SocketDesignation;
     arch_code=$c.Architecture; virtualization=$c.VirtualizationFirmwareEnabled; sockets=$all.Count; microcode=$mc }
}

Section 'gpus' {
  $vram = @{}
  try {
    $base = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
    foreach ($k in @(Get-ChildItem $base -ErrorAction SilentlyContinue)) {
      try {
        $p = Get-ItemProperty $k.PSPath -ErrorAction Stop
        $v = $p.'HardwareInformation.qwMemorySize'
        if ($p.DriverDesc -and $v -ne $null) {
          if ($v -is [byte[]]) { $vram[[string]$p.DriverDesc] = [BitConverter]::ToInt64($v, 0) }
          else { $vram[[string]$p.DriverDesc] = [int64]$v }
        }
      } catch {}
    }
  } catch {}
  @(Get-CimInstance Win32_VideoController | ForEach-Object {
    $mem = $null
    if ($vram.ContainsKey([string]$_.Name)) { $mem = $vram[[string]$_.Name] }
    @{ name=$_.Name; vendor=$_.AdapterCompatibility; driver_version=$_.DriverVersion;
       driver_date_ms=(Ms $_.DriverDate); vram_bytes=$mem; adapter_ram=$_.AdapterRAM;
       h_res=$_.CurrentHorizontalResolution; v_res=$_.CurrentVerticalResolution;
       refresh_hz=$_.CurrentRefreshRate; pnp=$_.PNPDeviceID; status=$_.Status }
  })
}

Section 'memory' {
  $mods = @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
    @{ slot=$_.DeviceLocator; bank=$_.BankLabel; capacity=[int64]$_.Capacity; speed=$_.Speed;
       configured=$_.ConfiguredClockSpeed; manufacturer=$_.Manufacturer; part=$_.PartNumber;
       smbios_type=$_.SMBIOSMemoryType; form=$_.FormFactor }
  })
  $arr = @(Get-CimInstance Win32_PhysicalMemoryArray)[0]
  @{ modules=$mods; slots=$arr.MemoryDevices; max_kb=$arr.MaxCapacity }
}

Section 'board' {
  $b = @(Get-CimInstance Win32_BaseBoard)[0]
  $bi = @(Get-CimInstance Win32_BIOS)[0]
  @{ manufacturer=$b.Manufacturer; product=$b.Product; version=$b.Version;
     bios_vendor=$bi.Manufacturer; bios_version=$bi.SMBIOSBIOSVersion; bios_date_ms=(Ms $bi.ReleaseDate);
     bios_name=$bi.Name; smbios=("{0}.{1}" -f $bi.SMBIOSMajorVersion, $bi.SMBIOSMinorVersion) }
}

Section 'disks' {
  $letters = @()
  try {
    foreach ($p in @(Get-Partition -ErrorAction Stop)) {
      if ($p.DriveLetter) { $letters += @{ letter=[string]$p.DriveLetter; disk=[int]$p.DiskNumber } }
    }
  } catch {}
  $phys = @()
  foreach ($d in @(Get-PhysicalDisk -ErrorAction Stop)) {
    $rel = $null; $relErr = ''
    try { $rel = $d | Get-StorageReliabilityCounter -ErrorAction Stop } catch { $relErr = $_.Exception.Message }
    $item = @{ number=[string]$d.DeviceId; name=$d.FriendlyName; media=[string]$d.MediaType; bus=[string]$d.BusType;
               size=[int64]$d.Size; health=[string]$d.HealthStatus; op=(($d.OperationalStatus | ForEach-Object { [string]$_ }) -join ',');
               firmware=$d.FirmwareVersion; reliability_error=$relErr }
    if ($rel) {
      $item.temp = $rel.Temperature; $item.temp_max = $rel.TemperatureMax; $item.wear = $rel.Wear
      $item.poh = $rel.PowerOnHours; $item.read_err = $rel.ReadErrorsTotal; $item.write_err = $rel.WriteErrorsTotal
    }
    $phys += $item
  }
  $pred = @(); $predErr = ''
  try {
    $pred = @(Get-CimInstance -Namespace root\wmi -ClassName MSStorageDriver_FailurePredictStatus -ErrorAction Stop |
      ForEach-Object { @{ instance=$_.InstanceName; predict=[bool]$_.PredictFailure } })
  } catch { $predErr = $_.Exception.Message }
  @{ physical=$phys; letters=$letters; predict=$pred; predict_error=$predErr }
}

Section 'network' {
  @(Get-NetAdapter -Physical -ErrorAction Stop | Where-Object { $_.Status -eq 'Up' } | ForEach-Object {
    @{ name=$_.Name; desc=$_.InterfaceDescription; speed_bps=[int64]$_.Speed; media=[string]$_.PhysicalMediaType; status=[string]$_.Status }
  })
}

Section 'security' {
  $r = @{}
  try {
    $m = Get-MpComputerStatus -ErrorAction Stop
    $r.defender = @{ enabled=[bool]$m.AntivirusEnabled; realtime=[bool]$m.RealTimeProtectionEnabled;
                     sig_age_days=$m.AntivirusSignatureAge; sig_updated_ms=(Ms $m.AntivirusSignatureLastUpdated);
                     tamper=[bool]$m.IsTamperProtected }
  } catch { $r.defender_error = $_.Exception.Message }
  try {
    $r.av_products = @(Get-CimInstance -Namespace root\SecurityCenter2 -ClassName AntiVirusProduct -ErrorAction Stop |
      ForEach-Object { @{ name=$_.displayName; state=[int64]$_.productState } })
  } catch {}
  try {
    $r.firewall = @(Get-NetFirewallProfile -ErrorAction Stop | ForEach-Object {
      @{ name=[string]$_.Name; enabled=([string]$_.Enabled -eq 'True') } })
  } catch {}
  $r.uac = RegVal 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' 'EnableLUA'
  try { $r.secure_boot = [bool](Confirm-SecureBootUEFI -ErrorAction Stop) } catch { $r.secure_boot_error = $_.Exception.Message }
  $r.reboot_pending = [bool]((Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired') -or
                             (Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending'))
  $lu = RegVal 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\Results\Install' 'LastSuccessTime'
  if ($lu) {
    try {
      $dt = [datetime]::Parse([string]$lu, [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::AssumeUniversal)
      $r.last_update_ms = Ms $dt
    } catch {}
  }
  $r
}

Section 'power' {
  $guidRx = '([0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12})'
  $active = (powercfg /getactivescheme 2>$null | Out-String)
  $guid = ''; $name = ''
  if ($active -match $guidRx) { $guid = $Matches[1].ToLower() }
  if ($active -match '\(([^)]+)\)') { $name = $Matches[1] }
  $plans = @()
  foreach ($line in @(powercfg /list 2>$null)) {
    if ($line -match ($guidRx + '\s+\(([^)]+)\)')) { $plans += @{ guid=$Matches[1].ToLower(); name=$Matches[2] } }
  }
  $bat = (@(Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue)).Count -gt 0
  @{ active_guid=$guid; active_name=$name; plans=$plans; has_battery=$bat }
}

Section 'gaming' {
  @{ game_mode_auto=(RegVal 'HKCU:\Software\Microsoft\GameBar' 'AutoGameModeEnabled');
     game_mode_allow=(RegVal 'HKCU:\Software\Microsoft\GameBar' 'AllowAutoGameMode');
     dvr_enabled=(RegVal 'HKCU:\System\GameConfigStore' 'GameDVR_Enabled');
     app_capture=(RegVal 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' 'AppCaptureEnabled');
     hags=(RegVal 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' 'HwSchMode') }
}

$out['errors'] = $errs
Emit $out
