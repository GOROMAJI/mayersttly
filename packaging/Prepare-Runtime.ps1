param([Parameter(Mandatory)][string]$RuntimePath,[Parameter(Mandatory)][string]$ProfilePath)
if($PSVersionTable.PSEdition -eq "Desktop"){$env:PSModulePath="$PSHOME\Modules"}
$ErrorActionPreference='Stop'
$runtime=(Resolve-Path -LiteralPath $RuntimePath).Path
if (!(Test-Path -LiteralPath (Join-Path $runtime 'velocity_cef.exe')) -or !(Test-Path -LiteralPath (Join-Path $runtime 'libcef.dll'))) {throw 'Expected a CEF runtime directory'}
$items=@(Get-Item -LiteralPath $runtime)+@(Get-ChildItem -LiteralPath $runtime -Force -Recurse)
if ($items | Where-Object {($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0}) {throw 'Runtime links are not allowed'}
if ($items | Where-Object {$_.PSIsContainer -and $_.Name -in @('profile','Default','user-data')}) {throw 'Runtime must not contain profile data'}
$profile=[IO.Path]::GetFullPath($ProfilePath)
if ($profile.Equals($runtime,[StringComparison]::OrdinalIgnoreCase) -or $profile.StartsWith($runtime+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Profile must be outside runtime'}
for($ancestor=[IO.DirectoryInfo]::new($profile);$null -ne $ancestor;$ancestor=$ancestor.Parent){
    if($ancestor.Exists -and ($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0){throw 'Profile path must not traverse directory links'}
}
New-Item -ItemType Directory -Path $profile -Force | Out-Null
# Remove inherited broad access on the data root; retain explicit per-service grants below it.
$identity=[Security.Principal.WindowsIdentity]::GetCurrent().User
$acl=Get-Acl -LiteralPath $profile
$acl.SetAccessRuleProtection($true,$false)
foreach ($rule in @($acl.Access)) {$acl.RemoveAccessRuleSpecific($rule)}
foreach ($sid in @($identity.Value,'S-1-5-18','S-1-5-32-544')) {
    $account=[Security.Principal.SecurityIdentifier]::new($sid)
    $rule=[Security.AccessControl.FileSystemAccessRule]::new($account,'FullControl','ContainerInherit,ObjectInherit','None','Allow')
    $acl.AddAccessRule($rule)
}
Set-Acl -LiteralPath $profile -AclObject $acl
# Grant only read/execute, and only under the runtime tree. Never the workspace or home root.
& icacls.exe $runtime /grant '*S-1-15-2-1:(OI)(CI)(RX)' '*S-1-15-2-2:(OI)(CI)(RX)' /T /C | Out-Null
if ($LASTEXITCODE -ne 0){throw 'Runtime ACL setup failed'}
[pscustomobject]@{runtime=$runtime;profile=$profile;runtime_items=$items.Count;package_access='ReadAndExecute';profile_inheritance='Protected'} | ConvertTo-Json
