param([Parameter(Mandatory)][int]$TargetProcess,[Parameter(Mandatory)][string]$OutputPath)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class OwnWindowCapture {
 [StructLayout(LayoutKind.Sequential)] public struct RECT {public int Left,Top,Right,Bottom;}
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
}
'@
$process=Get-Process -Id $TargetProcess
if(!$process.MainWindowHandle){throw 'Owned test window missing'}
$rect=New-Object OwnWindowCapture+RECT
if(![OwnWindowCapture]::GetWindowRect($process.MainWindowHandle,[ref]$rect)){throw 'Window bounds unavailable'}
$bitmap=New-Object Drawing.Bitmap ($rect.Right-$rect.Left),($rect.Bottom-$rect.Top)
$graphics=[Drawing.Graphics]::FromImage($bitmap)
$dc=$graphics.GetHdc()
try {if(![OwnWindowCapture]::PrintWindow($process.MainWindowHandle,$dc,2)){throw 'PrintWindow failed'}}
finally {$graphics.ReleaseHdc($dc)}
try {$bitmap.Save($OutputPath,[Drawing.Imaging.ImageFormat]::Png)}
finally {$graphics.Dispose();$bitmap.Dispose()}
