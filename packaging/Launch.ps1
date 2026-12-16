param([switch]$Diagnostics)
if($PSVersionTable.PSEdition -eq "Desktop"){$env:PSModulePath="$PSHOME\Modules"}
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$pointer=Get-Content -LiteralPath (Join-Path $root 'active-runtime.json') -Raw | ConvertFrom-Json
if($pointer.runtime -notmatch '^runtime-\d+\.\d+\.\d+$'){throw 'Invalid runtime selection'}
$runtime=Join-Path $root $pointer.runtime
$manifest=Join-Path $runtime 'release-manifest.json'
if((Get-FileHash -LiteralPath $manifest -Algorithm SHA256).Hash -ne $pointer.manifest_sha256){throw 'Active manifest changed; verify release before launch'}
# Full package hashes are checked at activation; runtime preflight checks ACLs at every start.
$arguments=@('--velocity-profile="'+(Join-Path $root 'user-data')+'"','--log-file="'+(Join-Path $root 'user-data\cef.log')+'"')
if($Diagnostics){
    $diagnosticsDirectory=Join-Path $root 'user-data\diagnostics'
    New-Item -ItemType Directory -Path $diagnosticsDirectory -Force | Out-Null
    $trace=Join-Path $diagnosticsDirectory ('startup-'+[DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffffffZ')+'.jsonl')
    $arguments+=('--velocity-startup-check="'+$trace+'"')
}
Start-Process -FilePath (Join-Path $runtime 'velocity_cef.exe') -ArgumentList $arguments -WorkingDirectory $runtime -WindowStyle Normal
