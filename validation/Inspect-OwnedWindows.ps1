param([Parameter(Mandatory)][int]$TargetProcess)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$owned=Get-Process -Id $TargetProcess
if([IO.Path]::GetFileName($owned.Path) -ne 'velocity_cef.exe'){throw 'Expected the owned browser test process'}
Add-Type @'
using System;using System.Collections.Generic;using System.Runtime.InteropServices;using System.Text;
public static class OwnedBrowserWindows {
 delegate bool Visitor(IntPtr w,IntPtr l);
 [DllImport("user32.dll")]static extern bool EnumWindows(Visitor cb,IntPtr l);
 [DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr w);
 [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr w,out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowText(IntPtr w,StringBuilder s,int n);
 public static string[] Names(uint pid){var names=new List<string>();EnumWindows((w,l)=>{uint p=0;GetWindowThreadProcessId(w,out p);if(p==pid&&IsWindowVisible(w)){var s=new StringBuilder(512);GetWindowText(w,s,512);if(s.Length>0)names.Add(s.ToString());}return true;},IntPtr.Zero);return names.ToArray();}
}
'@
[pscustomobject]@{windows=@([OwnedBrowserWindows]::Names($TargetProcess))}|ConvertTo-Json -Compress
