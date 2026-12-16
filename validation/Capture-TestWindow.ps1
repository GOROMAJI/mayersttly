param([int]$TargetProcess,[string]$OutputPath,[string]$WindowTitle="")
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class TestWindowBounds {
 delegate bool Visitor(IntPtr w,IntPtr l);
 [DllImport("user32.dll")]static extern bool EnumWindows(Visitor cb,IntPtr l);
 [DllImport("user32.dll")]static extern bool EnumChildWindows(IntPtr parent,Visitor cb,IntPtr l);
 [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr w,out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowText(IntPtr w,StringBuilder s,int n);
 public static IntPtr Find(uint pid,string title,IntPtr parent){IntPtr found=IntPtr.Zero;Visitor cb=(w,l)=>{uint p=0;GetWindowThreadProcessId(w,out p);if(p==pid){var s=new StringBuilder(512);GetWindowText(w,s,512);if(s.ToString()==title){found=w;return false;}}return true;};EnumWindows(cb,IntPtr.Zero);if(found==IntPtr.Zero)EnumChildWindows(parent,cb,IntPtr.Zero);return found;}
 [StructLayout(LayoutKind.Sequential)] public struct RECT {public int Left,Top,Right,Bottom;}
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
}
'@
$process=Get-Process -Id $TargetProcess
$handle=$process.MainWindowHandle
if($WindowTitle){$handle=[TestWindowBounds]::Find($TargetProcess,$WindowTitle,$handle)}
$bounds=New-Object TestWindowBounds+RECT
if(!$handle -or ![TestWindowBounds]::GetWindowRect($handle,[ref]$bounds)){throw 'Owned test window not found'}
$bounds.Left+=8;$bounds.Right-=8;$bounds.Bottom-=8
$bitmap=New-Object Drawing.Bitmap ($bounds.Right-$bounds.Left),($bounds.Bottom-$bounds.Top)
$graphics=[Drawing.Graphics]::FromImage($bitmap)
try{$graphics.CopyFromScreen($bounds.Left,$bounds.Top,0,0,$bitmap.Size);$bitmap.Save($OutputPath,[Drawing.Imaging.ImageFormat]::Png)}finally{$graphics.Dispose();$bitmap.Dispose()}
