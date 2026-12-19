# TARDIS PC - servizi Windows (sola lettura).
$svc = @(Get-CimInstance Win32_Service | ForEach-Object {
  @{ name=$_.Name; display=$_.DisplayName; state=$_.State; start_mode=$_.StartMode; path=$_.PathName; account=$_.StartName; pid=$_.ProcessId; delayed=[bool]$_.DelayedAutoStart }
})
Emit @{ services=$svc }
