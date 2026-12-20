# GitHub's Windows runners start at 1024x768, where REAPER puts the editor's window partly off the
# screen (its grip under the taskbar). Ask for 1920x1080: Set-DisplayResolution where Windows has it,
# else ChangeDisplaySettings. Whatever happens, say what the screen is now.
param([int]$Width = 1920, [int]$Height = 1080)
$ErrorActionPreference = 'Continue'
$done = $false
if (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) {
  try { Set-DisplayResolution -Width $Width -Height $Height -Force -ErrorAction Stop; $done = $true } catch { Write-Host "Set-DisplayResolution: $_" }
}
if (-not $done) {
  Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Display {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  public struct DEVMODE {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
    public short dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra;
    public int dmFields, dmPositionX, dmPositionY, dmDisplayOrientation, dmDisplayFixedOutput;
    public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
    public short dmLogPixels;
    public int dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency;
    public int dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2, dmPanningWidth, dmPanningHeight;
  }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettings(string device, int mode, ref DEVMODE dm);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettings(ref DEVMODE dm, int flags);
  public static int Set(int w, int h) {
    var dm = new DEVMODE();
    dm.dmSize = (short)Marshal.SizeOf(typeof(DEVMODE));
    if (!EnumDisplaySettings(null, -1, ref dm)) return -100;
    dm.dmPelsWidth = w;
    dm.dmPelsHeight = h;
    dm.dmFields = 0x80000 | 0x100000; // DM_PELSWIDTH | DM_PELSHEIGHT
    return ChangeDisplaySettings(ref dm, 0);
  }
}
'@
  Write-Host "ChangeDisplaySettings: $([Display]::Set($Width, $Height)) (0 is success)"
}
# The runner's own console sits over the middle of the screen, and once took a click meant for
# REAPER (into its text-select mode): out of the way.
Add-Type -Namespace Win -Name Show -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h, int cmd);'
Get-Process | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero -and $_.MainWindowTitle -like '*hosted-compute-agent*' } | ForEach-Object {
  [Win.Show]::ShowWindowAsync($_.MainWindowHandle, 6) | Out-Null # SW_MINIMIZE
  Write-Host "minimized: $($_.MainWindowTitle)"
}
Add-Type -AssemblyName System.Windows.Forms
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Write-Host "screen now: $($b.Width) x $($b.Height)"
