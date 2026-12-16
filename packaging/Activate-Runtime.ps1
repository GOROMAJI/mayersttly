param([Parameter(Mandatory)][string]$RuntimePath,[switch]$VerifyOnly)
if($PSVersionTable.PSEdition -eq "Desktop"){$env:PSModulePath="$PSHOME\Modules"}
$ErrorActionPreference='Stop'
$runtime=(Resolve-Path -LiteralPath $RuntimePath).Path
$root=Split-Path -Parent $runtime
if ((Split-Path -Leaf $runtime) -notmatch '^runtime-\d+\.\d+\.\d+$'){throw 'Use a versioned runtime directory'}
# Reject linked directories as well as files, before resolving manifest entries.
$items=@(Get-Item -LiteralPath $runtime)+@(Get-ChildItem -LiteralPath $runtime -Force -Recurse)
if($items | Where-Object {($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0}){throw 'Package links are not allowed'}
$manifestFile=Join-Path $runtime 'release-manifest.json'
$manifest=Get-Content -LiteralPath $manifestFile -Raw | ConvertFrom-Json
if ($manifest.format -ne 1 -or (Split-Path -Leaf $runtime) -ne ('runtime-'+$manifest.version)){throw 'Invalid release manifest'}
$expected=@{}
foreach($entry in $manifest.files){
    $full=[IO.Path]::GetFullPath((Join-Path $runtime $entry.path))
    if (!$full.StartsWith($runtime+'\',[StringComparison]::OrdinalIgnoreCase) -or $expected.ContainsKey($full)){throw 'Unsafe or duplicate manifest path'}
    if (!(Test-Path -LiteralPath $full -PathType Leaf)){throw "Missing package file: $($entry.path)"}
    $item=Get-Item -LiteralPath $full
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0){throw 'Package links are not allowed'}
    if($item.Length -ne $entry.bytes -or (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash -ne $entry.sha256){throw "Checksum mismatch: $($entry.path)"}
    $expected[$full]=$true
}
$extra=@($items | Where-Object {!$_.PSIsContainer -and $_.FullName -ne $manifestFile -and !$expected.ContainsKey($_.FullName)})
if($extra.Count -ne 0){throw 'Unexpected files in runtime'}
if($VerifyOnly){Write-Output 'Package verified';exit 0}
$running=Get-CimInstance Win32_Process -Filter "Name='velocity_cef.exe'" | Where-Object {$_.ExecutablePath -and $_.ExecutablePath.StartsWith($root+'\',[StringComparison]::OrdinalIgnoreCase)}
if($running){throw 'Close Velocity before activating or rolling back a release'}
& (Join-Path $PSScriptRoot 'Prepare-Runtime.ps1') -RuntimePath $runtime -ProfilePath (Join-Path $root 'user-data') | Out-Null
$pointer=Join-Path $root 'active-runtime.json'
$old=if(Test-Path -LiteralPath $pointer){Get-Content -LiteralPath $pointer -Raw | ConvertFrom-Json}else{$null}
$previous=if($old){$old.runtime}else{$null}
$backup=$null
if($old -and $old.runtime -ne (Split-Path -Leaf $runtime)){
    $oldManifest=Get-Content -LiteralPath (Join-Path (Join-Path $root $old.runtime) 'release-manifest.json') -Raw | ConvertFrom-Json
    if([version]$manifest.engine.cef -lt [version]$oldManifest.engine.cef){throw 'CEF downgrade requires a matching profile snapshot; automatic downgrade is refused'}
    $profile=Join-Path $root 'user-data'
    if(Test-Path -LiteralPath $profile){
        if(Get-ChildItem -LiteralPath $profile -Recurse -Force | Where-Object {($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0}){throw 'Profile backup refuses links'}
        $backup='profile-backups\'+$old.version+'-'+[DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffffffZ')
        $destination=Join-Path $root $backup
        & (Join-Path $PSScriptRoot 'Prepare-Runtime.ps1') -RuntimePath $runtime -ProfilePath $destination | Out-Null
        Get-ChildItem -LiteralPath $profile -Force | Copy-Item -Destination $destination -Recurse -Force
    }
}
$record=[ordered]@{format=1;version=$manifest.version;runtime=(Split-Path -Leaf $runtime);previous=$previous;profile_backup=$backup;manifest_sha256=(Get-FileHash -LiteralPath $manifestFile -Algorithm SHA256).Hash.ToLowerInvariant()}
$temporary=$pointer+'.tmp'
[IO.File]::WriteAllText($temporary,($record | ConvertTo-Json),[Text.UTF8Encoding]::new($false))
if(Test-Path -LiteralPath $pointer){[IO.File]::Replace($temporary,$pointer,[System.Management.Automation.Language.NullString]::Value)}else{[IO.File]::Move($temporary,$pointer)}
Write-Output "Active runtime: $($manifest.version)"
