# Cobalto - schermi collegati, risoluzione e frequenze di aggiornamento supportate (sola lettura, API user32 di Windows).
Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class CobaltoDisplays {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Ansi)]
  public struct DEVMODE {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
    public ushort dmSpecVersion; public ushort dmDriverVersion; public ushort dmSize; public ushort dmDriverExtra;
    public uint dmFields;
    public int dmPositionX; public int dmPositionY;
    public uint dmDisplayOrientation; public uint dmDisplayFixedOutput;
    public short dmColor; public short dmDuplex; public short dmYResolution; public short dmTTOption; public short dmCollate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
    public ushort dmLogPixels; public uint dmBitsPerPel; public uint dmPelsWidth; public uint dmPelsHeight;
    public uint dmDisplayFlags; public uint dmDisplayFrequency;
    public uint dmICMMethod; public uint dmICMIntent; public uint dmMediaType; public uint dmDitherType;
    public uint dmReserved1; public uint dmReserved2; public uint dmPanningWidth; public uint dmPanningHeight;
  }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Ansi)]
  public struct DISPLAY_DEVICE {
    public int cb;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string DeviceName;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string DeviceString;
    public int StateFlags;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string DeviceID;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string DeviceKey;
  }
  [DllImport("user32.dll", CharSet = CharSet.Ansi)] static extern bool EnumDisplayDevices(string lpDevice, uint iDevNum, ref DISPLAY_DEVICE lpDisplayDevice, uint dwFlags);
  [DllImport("user32.dll", CharSet = CharSet.Ansi)] static extern bool EnumDisplaySettings(string lpszDeviceName, int iModeNum, ref DEVMODE lpDevMode);
  public class Mon { public string Device; public string Name; public int W; public int H; public int Hz; public int[] Rates; public int MaxAny; }
  public static List<Mon> All() {
    var res = new List<Mon>();
    for (uint i = 0; i < 16; i++) {
      var dd = new DISPLAY_DEVICE(); dd.cb = Marshal.SizeOf(dd);
      if (!EnumDisplayDevices(null, i, ref dd, 0)) break;
      if ((dd.StateFlags & 1) == 0) continue;
      var m = new Mon(); m.Device = dd.DeviceName; m.Name = dd.DeviceString;
      var mon = new DISPLAY_DEVICE(); mon.cb = Marshal.SizeOf(mon);
      if (EnumDisplayDevices(dd.DeviceName, 0, ref mon, 0)) m.Name = mon.DeviceString;
      var cur = new DEVMODE(); cur.dmSize = (ushort)Marshal.SizeOf(cur);
      if (!EnumDisplaySettings(dd.DeviceName, -1, ref cur)) continue;
      m.W = (int)cur.dmPelsWidth; m.H = (int)cur.dmPelsHeight; m.Hz = (int)cur.dmDisplayFrequency;
      var rates = new List<int>(); int maxAny = 0;
      for (int k = 0; k < 4000; k++) {
        var dm = new DEVMODE(); dm.dmSize = (ushort)Marshal.SizeOf(dm);
        if (!EnumDisplaySettings(dd.DeviceName, k, ref dm)) break;
        int f = (int)dm.dmDisplayFrequency;
        if (f > maxAny) maxAny = f;
        if (dm.dmPelsWidth == cur.dmPelsWidth && dm.dmPelsHeight == cur.dmPelsHeight && f > 1 && !rates.Contains(f)) rates.Add(f);
      }
      rates.Sort();
      m.Rates = rates.ToArray(); m.MaxAny = maxAny;
      res.Add(m);
    }
    return res;
  }
}
"@
$list = @([CobaltoDisplays]::All())
Emit @{ displays = @($list | ForEach-Object { @{ device = $_.Device; name = $_.Name; w = $_.W; h = $_.H; hz = $_.Hz; rates = @($_.Rates); max_any = $_.MaxAny } }) }
