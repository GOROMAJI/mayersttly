param([string]$ProjectRoot=(Split-Path -Parent (Split-Path -Parent $PSScriptRoot)),[string]$OutputPath)
$ErrorActionPreference='Stop'
$ProjectRoot=(Resolve-Path -LiteralPath $ProjectRoot).Path
if(!$OutputPath){$OutputPath=Join-Path (Split-Path -Parent $ProjectRoot) 'Mayersttly-Setup-0.19.3-x64.exe'}
$build=Join-Path $ProjectRoot 'work\installer-build-0.19.3'
if(Test-Path -LiteralPath $build){throw 'Use a fresh work/installer-build directory'}
New-Item -ItemType Directory -Path $build | Out-Null
$payload=Join-Path $build 'payload'
New-Item -ItemType Directory -Path $payload | Out-Null
& (Join-Path $ProjectRoot 'packaging\Activate-Runtime.ps1') -RuntimePath (Join-Path $ProjectRoot 'runtime-0.19.3') -VerifyOnly
if($LASTEXITCODE -and $LASTEXITCODE -ne 0){throw 'Runtime verification failed'}
Copy-Item -LiteralPath (Join-Path $ProjectRoot 'runtime-0.19.3') -Destination $payload -Recurse
New-Item -ItemType Directory -Path (Join-Path $payload 'packaging') | Out-Null
Copy-Item -LiteralPath (Join-Path $ProjectRoot 'packaging\Prepare-Runtime.ps1') -Destination (Join-Path $payload 'packaging')
foreach($name in @('VELOCITY-LICENSE','LICENSE-MIT','LICENSE-APACHE')){Copy-Item -LiteralPath (Join-Path $ProjectRoot $name) -Destination $payload}
$csc=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
Copy-Item -LiteralPath (Join-Path $ProjectRoot 'assets\mayersttly.ico') -Destination $payload
$refs=@('/r:System.Windows.Forms.dll','/r:System.Drawing.dll','/r:System.Web.Extensions.dll','/r:System.IO.Compression.dll','/r:System.IO.Compression.FileSystem.dll')
$icon=Join-Path $ProjectRoot 'assets\mayersttly.ico'
& $csc /nologo /target:winexe /platform:x64 /optimize+ $refs ('/win32icon:'+$icon) ('/out:'+(Join-Path $payload 'Mayersttly.exe')) (Join-Path $PSScriptRoot 'Launcher.cs')
if($LASTEXITCODE -ne 0){throw 'Launcher compilation failed'}
& $csc /nologo /target:winexe /platform:x64 /optimize+ $refs ('/win32icon:'+$icon) ('/out:'+(Join-Path $payload 'Uninstall.exe')) (Join-Path $PSScriptRoot 'Setup.cs')
if($LASTEXITCODE -ne 0){throw 'Uninstaller compilation failed'}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip=Join-Path $build 'payload.zip'
[IO.Compression.ZipFile]::CreateFromDirectory($payload,$zip,[IO.Compression.CompressionLevel]::Optimal,$false)
& $csc /nologo /target:winexe /platform:x64 /optimize+ $refs ('/win32icon:'+$icon) ('/resource:'+$zip+',payload.zip') ('/out:'+$OutputPath) (Join-Path $PSScriptRoot 'Setup.cs')
if($LASTEXITCODE -ne 0){throw 'Setup compilation failed'}
Get-FileHash -LiteralPath $OutputPath -Algorithm SHA256
