param([int]$TargetProcess,[ValidateSet('discard','confirm','cancel','disabled')][string]$Operation,[int]$X,[int]$Y)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Stage2Owned {
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd,uint m,IntPtr wp,IntPtr lp);
 [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr w);
 [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w,out uint pid);
 [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
 [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a,uint b,bool enable);
 [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
 public static bool Focus(IntPtr w,uint pid) {
   try { SetThreadDpiAwarenessContext(new IntPtr(-4)); } catch(EntryPointNotFoundException) {}
   uint owner;
   if(GetWindowThreadProcessId(w,out owner)==0 || owner!=pid) return false;
   if(GetForegroundWindow()==w) return true;
   uint a=GetCurrentThreadId(), b=GetWindowThreadProcessId(GetForegroundWindow(),out owner);
   bool attached=a!=b && b!=0 && AttachThreadInput(a,b,true);
   try { SetForegroundWindow(w); }
   finally { if(attached) AttachThreadInput(a,b,false); }
   return GetForegroundWindow()==w;
 }
}
'@
$proc=Get-Process -Id $TargetProcess
$main=$proc.MainWindowHandle
if (!$main) {throw 'No test window'}
$kind=[Windows.Automation.ControlType]::MenuItem
$name='Выгрузить'
$menu=$Operation -in 'discard','disabled'
if (!$menu) {
 $kind=[Windows.Automation.ControlType]::Button
 $name=if($Operation -eq 'confirm'){'Всё равно выгрузить'}else{'Отмена'}
}
$ae=[Windows.Automation.AutomationElement]
$scope=[Windows.Automation.TreeScope]
$owned=[Windows.Automation.PropertyCondition]::new($ae::ProcessIdProperty,$TargetProcess)
$named=[Windows.Automation.PropertyCondition]::new($ae::NameProperty,$name)
$typed=[Windows.Automation.PropertyCondition]::new($ae::ControlTypeProperty,$kind)
$match=[Windows.Automation.AndCondition]::new($named,$typed)
for($attempt=1;$attempt -le 3;$attempt++){
 $proc.Refresh()
 $main=$proc.MainWindowHandle
 if (!$main) {throw 'No test window'}
 Write-Verbose "PID=$TargetProcess HWND=$main operation=$Operation x=$X y=$Y attempt=$attempt" -Verbose
 if ($menu) {
  if (![Stage2Owned]::Focus($main,$TargetProcess)) {Start-Sleep -Seconds 1;continue}
  # tabs.rs compares WM_RBUTTONUP directly with CEF bounds, without DPI conversion.
  if (![Stage2Owned]::PostMessage($main,0x205,[IntPtr]::Zero,[IntPtr](($Y -shl 16) -bor $X))) {
   throw 'Menu request failed'
  }
 }
 $until=[datetime]::UtcNow.AddSeconds(5)
 do {
  Start-Sleep -Milliseconds 150
  foreach($win in $ae::RootElement.FindAll($scope::Children,$owned)){
   try {
    $el=$win.FindFirst($scope::Descendants,$match)
    if (!$el) {continue}
    $c=$el.Current
    if($c.ProcessId -ne $TargetProcess -or $c.IsOffscreen){continue}
   } catch [Windows.Automation.ElementNotAvailableException] {continue}
   if($Operation -eq 'disabled'){
    if($c.IsEnabled){throw 'Discard unexpectedly enabled'}
    [void][Stage2Owned]::PostMessage($main,0x1F,[IntPtr]::Zero,[IntPtr]::Zero)
    return
   }
   if(!$c.IsEnabled){throw 'Control disabled'}
   $el.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
   return
  }
 }while([datetime]::UtcNow -lt $until)
 if($menu){
  [void][Stage2Owned]::PostMessage($main,0x1F,[IntPtr]::Zero,[IntPtr]::Zero)
  Start-Sleep -Milliseconds 200
 }
}
throw "UIA unavailable: $name PID=$TargetProcess HWND=$main ($X,$Y). Retry with --interactive"
