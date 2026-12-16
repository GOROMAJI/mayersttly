param([Parameter(Mandatory)][string]$FilePath,[Parameter(Mandatory)][string]$SavedAcl,[switch]$Restore)
if($PSVersionTable.PSEdition -eq "Desktop"){$env:PSModulePath="$PSHOME\Modules"}
$ErrorActionPreference='Stop'
$file=(Resolve-Path -LiteralPath $FilePath).Path
$root=Split-Path -Parent $PSScriptRoot
if (!(Split-Path -Leaf $file).Equals('velocity_cef.exe') -or !$file.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase) -or (Split-Path -Leaf (Split-Path -Parent $file)) -notmatch '^runtime-'){throw 'Only a project test runtime executable may be changed'}
$acl=Get-Acl -LiteralPath $file
if($Restore){$acl.SetSecurityDescriptorSddlForm([IO.File]::ReadAllText($SavedAcl));Set-Acl -LiteralPath $file -AclObject $acl;exit 0}
[IO.File]::WriteAllText($SavedAcl,$acl.Sddl)
$acl.SetAccessRuleProtection($true,$true)
Set-Acl -LiteralPath $file -AclObject $acl
$acl=Get-Acl -LiteralPath $file
foreach($rule in @($acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier]))){
    $sid=$rule.IdentityReference.Value
    if($sid -in @('S-1-15-2-1','S-1-15-2-2')){$acl.RemoveAccessRuleSpecific($rule)}
}
Set-Acl -LiteralPath $file -AclObject $acl
