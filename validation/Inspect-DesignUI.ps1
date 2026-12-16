param([int]$TargetProcess,[string]$OutputPath,[string]$InvokeName='')
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$process=Get-Process -Id $TargetProcess
if(!$process.MainWindowHandle){throw 'Owned test window not found'}
$root=[Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
$elements=$root.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
$rows=@(foreach($element in $elements){$c=$element.Current;if(!$c.IsOffscreen -and $c.Name){[ordered]@{name=$c.Name;type=$c.ControlType.ProgrammaticName;focusable=$c.IsKeyboardFocusable;enabled=$c.IsEnabled;rect=@($c.BoundingRectangle.X,$c.BoundingRectangle.Y,$c.BoundingRectangle.Width,$c.BoundingRectangle.Height)}}})
[IO.File]::WriteAllText($OutputPath,($rows|ConvertTo-Json -Depth 5),[Text.UTF8Encoding]::new($false))
if($InvokeName){
 $target=$elements|Where-Object {!$_.Current.IsOffscreen -and $_.Current.Name -eq $InvokeName -and $_.Current.ControlType -eq [Windows.Automation.ControlType]::Button}|Select-Object -First 1
 if(!$target){throw "Visible owned button not found: $InvokeName"}
 $pattern=$target.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
 $pattern.Invoke()
}
Write-Output 'Owned UI inspected'
