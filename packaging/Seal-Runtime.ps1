param([Parameter(Mandatory)][string]$RuntimePath,[Parameter(Mandatory)][string]$Version)
if($PSVersionTable.PSEdition -eq "Desktop"){$env:PSModulePath="$PSHOME\Modules"}
$ErrorActionPreference='Stop'
$runtime=(Resolve-Path -LiteralPath $RuntimePath).Path
if ($Version -notmatch '^\d+\.\d+\.\d+$'){throw 'Expected a semantic version'}
$items=@(Get-Item -LiteralPath $runtime)+@(Get-ChildItem -LiteralPath $runtime -Force -Recurse)
if ($items | Where-Object {($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0}){throw 'Runtime links are not allowed'}
$files=@($items | Where-Object {!$_.PSIsContainer -and $_.FullName -ne (Join-Path $runtime 'release-manifest.json')})
$entries=@($files | Sort-Object FullName | ForEach-Object {
    [ordered]@{path=$_.FullName.Substring($runtime.Length+1).Replace('\','/');bytes=$_.Length;sha256=(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
})
$engine=Get-Content -LiteralPath (Join-Path $runtime 'ENGINE.json') -Raw | ConvertFrom-Json
$manifest=[ordered]@{format=1;version=$Version;engine=$engine;files=$entries}
$json=$manifest | ConvertTo-Json -Depth 15
[IO.File]::WriteAllText((Join-Path $runtime 'release-manifest.json'),$json,[Text.UTF8Encoding]::new($false))
Write-Output "Sealed $Version : $($entries.Count) files"
