#requires -Version 5.1
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2

function Assert-ReleaseFile([string]$Path) {
    if (!(Test-Path -LiteralPath $Path -PathType Leaf) -or (Get-Item -LiteralPath $Path).Length -eq 0) {
        throw "Missing or empty release file: $Path"
    }
}
function Assert-PlainTree([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Link refused: $Path" }
    if ($item.PSIsContainer) {
        if ($item.Name -in 'user-data','User Data','Default','profile') { throw "Profile refused: $Path" }
        foreach ($child in Get-ChildItem -LiteralPath $Path -Force) { Assert-PlainTree $child.FullName }
    }
}
function Set-ReleaseIcon([string]$Bootstrap, [string]$Icon) {
    Assert-ReleaseFile $Icon
    $tool = Join-Path $dist 'tools\rcedit-2.0.0-x64.exe'
    $expected = '3E7801DB1A5EDBEC91B49A24A094AAD776CB4515488EA5A4CA2289C400EADE2A'
    $url = 'https://github.com/electron/rcedit/releases/download/v2.0.0/rcedit-x64.exe'
    if (!(Test-Path -LiteralPath $tool -PathType Leaf)) {
        New-Item -ItemType Directory -Force -Path (Split-Path $tool -Parent) | Out-Null
        $tmp = "$tool.$([guid]::NewGuid()).tmp"
        try {
            Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $tmp
            if ((Get-FileHash -LiteralPath $tmp -Algorithm SHA256).Hash -ne $expected) {
                throw 'Unexpected rcedit download. Aborting.'
            }
            Move-Item -LiteralPath $tmp -Destination $tool
        } finally {
            if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Force }
        }
    }
    if ((Get-FileHash -LiteralPath $tool -Algorithm SHA256).Hash -ne $expected) {
        throw "Unexpected rcedit SHA-256. Check $tool"
    }
    $original = (Get-FileHash -LiteralPath $Bootstrap).Hash
    & $tool $Bootstrap --set-icon $Icon
    if ($LASTEXITCODE -ne 0) { throw "rcedit failed (exit $LASTEXITCODE)." }
    if ((Get-FileHash -LiteralPath $Bootstrap).Hash -eq $original) {
        throw 'Bootstrap icon update did not change the EXE.'
    }
}

function Show-Artifact([string]$Path) {
    Assert-ReleaseFile $Path
    Write-Host "$Path  $((Get-Item -LiteralPath $Path).Length) bytes  SHA-256 $((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash)"
}
function Find-CefDistribution([string]$OutDir, [string]$Release, [string]$CefVersion) {
    $locations = @()
    if ($OutDir) {
        $output = Join-Path (Split-Path $OutDir -Parent) 'output'
        if (Test-Path -LiteralPath $output) {
            foreach ($line in Get-Content -LiteralPath $output -Encoding UTF8) {
                if ($line -match '^cargo::metadata=CEF_DIR=(.+)$') { $locations += $Matches[1] }
            }
        }
        $locations += Join-Path $OutDir 'cef_windows_x86_64'
    }
    if ($env:CEF_PATH) {
        $locations += Join-Path $env:CEF_PATH "$CefVersion\cef_windows_x86_64"
        $locations += Join-Path $env:CEF_PATH 'cef_windows_x86_64'
        $locations += $env:CEF_PATH
    }
    if (!$OutDir -and !$env:CEF_PATH) {
        $found = @(Get-ChildItem -Path "$Release\build\cef-dll-sys-*\out\cef_windows_x86_64","$Release\build\cef-dll-sys\*\out\cef_windows_x86_64" -Directory -ErrorAction SilentlyContinue)
        if ($found.Count -gt 1) { throw 'Ambiguous CEF distribution. Set CEF_PATH.' }
        if ($found.Count) { $locations += $found[0].FullName }
    }
    foreach ($path in $locations) {
        foreach ($dir in @($path,(Join-Path $path 'Release'))) {
            if ((Test-Path -LiteralPath "$dir\libcef.dll") -and (Test-Path -LiteralPath "$dir\bootstrap.exe")) {
                return (Resolve-Path -LiteralPath $dir).Path
            }
        }
    }
    throw 'CEF distro not found. Run cargo build first or check CEF_PATH (libcef.dll and bootstrap.exe required).'
}
function Copy-DistributionFile([string]$Name, [bool]$Required) {
    foreach ($dir in $sources) {
        $file = Join-Path $dir $Name
        if (Test-Path -LiteralPath $file -PathType Leaf) {
            Assert-ReleaseFile $file
            Copy-Item -LiteralPath $file -Destination $staging
            return
        }
    }
    if ($Required) { throw "Missing CEF file: $Name" }
}

Push-Location -LiteralPath $PSScriptRoot
try {
    foreach ($path in 'Cargo.toml','Cargo.lock','examples\cefsimple\Cargo.toml','ENGINE.json','assets\home.html','installer.iss','Start-Portable.cmd') {
        Assert-ReleaseFile $path
    }
    $toml = Get-Content -LiteralPath 'examples\cefsimple\Cargo.toml' -Raw
    if ($toml -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"') { throw 'Missing app version' }
    $version = $Matches[1]
    $label = $version -replace '^(\d+\.\d+)\.0$','$1'
    $engine = Get-Content -LiteralPath ENGINE.json -Raw | ConvertFrom-Json
    if (!(Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Install Rust MSVC x64 and put cargo in PATH.' }
    $dll = $null
    $cefOut = $null
    $previousEncoding = [Console]::OutputEncoding
    try {
        [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
        & cargo build --release --locked -p velocity_cef --message-format=json-render-diagnostics | ForEach-Object {
            $eventData = $_ | ConvertFrom-Json
            if ($eventData.reason -eq 'build-script-executed' -and $eventData.package_id -match 'cef-dll-sys') {
                $cefOut = $eventData.out_dir
            }
            if ($eventData.reason -eq 'compiler-artifact' -and $eventData.target.name -eq 'velocity_cef') {
                foreach ($file in $eventData.filenames) {
                    if ([IO.Path]::GetFileName($file) -eq 'velocity_cef.dll') { $dll = $file }
                }
            }
        }
        if ($LASTEXITCODE -ne 0) { throw "Cargo build failed (exit $LASTEXITCODE)." }
    } finally { [Console]::OutputEncoding = $previousEncoding }
    if (!$dll) { throw 'Cargo did not produce velocity_cef.dll (expected x64 Windows cdylib).' }
    Assert-ReleaseFile $dll
    $cef = Find-CefDistribution $cefOut (Split-Path $dll -Parent) $engine.cef
    Write-Host "CEF: $cef"
    $sources = @($cef)
    if ((Split-Path $cef -Leaf) -eq 'Release') {
        $parent = Split-Path $cef -Parent
        $sources += Join-Path $parent 'Resources'
        $sources += $parent
    }
    $dist = Join-Path $PSScriptRoot 'dist'
    if (Test-Path -LiteralPath $dist) {
        if ((Get-Item -LiteralPath $dist -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Refusing linked dist' }
    } else { New-Item -ItemType Directory -Path $dist | Out-Null }
    $staging = Join-Path $dist 'staging'
    if (Test-Path -LiteralPath $staging) {
        Assert-PlainTree $staging
        if ((Resolve-Path -LiteralPath $staging).Path -ne "$PSScriptRoot\dist\staging") { throw 'Unexpected staging path' }
        Remove-Item -LiteralPath $staging -Force -Recurse
    }
    New-Item -ItemType Directory -Path $staging | Out-Null
    Copy-Item -LiteralPath $dll -Destination $staging
    Copy-Item -LiteralPath "$cef\bootstrap.exe" -Destination "$staging\velocity_cef.exe"
    if (Test-Path -LiteralPath "$cef\bootstrap.exe.manifest") {
        Copy-Item -LiteralPath "$cef\bootstrap.exe.manifest" -Destination "$staging\velocity_cef.exe.manifest"
    }
    foreach ($name in 'libcef.dll','chrome_elf.dll','icudtl.dat','resources.pak','v8_context_snapshot.bin','chrome_100_percent.pak','chrome_200_percent.pak','LICENSE.txt') {
        Copy-DistributionFile $name $true
    }
    foreach ($name in 'snapshot_blob.bin','d3dcompiler_47.dll','dxcompiler.dll','dxil.dll','vulkan-1.dll','vk_swiftshader.dll','vk_swiftshader_icd.json','CREDITS.html','libEGL.dll','libGLESv2.dll','chrome.dll','chrome_crashpad_handler.exe') {
        Copy-DistributionFile $name $false
    }
    foreach ($name in 'locales','swiftshader') {
        foreach ($dir in $sources) {
            if (Test-Path -LiteralPath "$dir\$name" -PathType Container) {
                Assert-PlainTree "$dir\$name"
                Copy-Item -LiteralPath "$dir\$name" -Destination $staging -Recurse -Force
                break
            }
        }
    }
    Assert-PlainTree "$PSScriptRoot\assets"
    Copy-Item -LiteralPath 'assets' -Destination $staging -Recurse -Force
    Copy-Item -LiteralPath 'ENGINE.json','VELOCITY-LICENSE','LICENSE-APACHE','LICENSE-MIT','NOTICE-RU.txt','Import-Optional.ps1' -Destination $staging
    & "$PSScriptRoot\packaging\Stage-Guides.ps1" -Runtime $staging -Version $version
    foreach ($name in 'velocity_cef.exe','velocity_cef.dll','libcef.dll','assets\home.html','assets\dashboard.js','assets\player.js','assets\home-lite.html','assets\quicklinks.js','locales\en-US.pak') {
        Assert-ReleaseFile "$staging\$name"
    }
    foreach ($name in 'velocity_cef.exe','velocity_cef.dll','libcef.dll') {
        $reader = [IO.BinaryReader]::new([IO.File]::OpenRead("$staging\$name"))
        try {
            $reader.BaseStream.Position = 60
            $reader.BaseStream.Position = $reader.ReadUInt32()
            if ($reader.ReadUInt32() -ne 17744 -or $reader.ReadUInt16() -ne 0x8664) { throw "Invalid x64 PE: $name" }
        } finally { $reader.Dispose() }
    }
    if ((Get-FileHash -LiteralPath "$cef\bootstrap.exe").Hash -ne (Get-FileHash -LiteralPath "$staging\velocity_cef.exe").Hash) { throw 'Bootstrap mismatch' }
    Set-ReleaseIcon "$staging\velocity_cef.exe" "$staging\assets\mayersttly.ico"
    Assert-PlainTree $staging
    $files = @(Get-ChildItem -LiteralPath $staging -File -Force -Recurse | Sort-Object FullName)
    $inventory = foreach ($item in $files) {
        $relative = $item.FullName.Substring($staging.Length+1)
        Write-Host ('{0,12}  {1}' -f $item.Length,$relative)
        [pscustomobject]@{Path=$relative; Bytes=$item.Length}
    }
    $inventory | Export-Csv -LiteralPath "$dist\staging.csv" -NoTypeInformation -Encoding UTF8
    Write-Host "$($files.Count) files, $(($files | Measure-Object Length -Sum).Sum) bytes"
    $zip = "$dist\MayerSttly-$label-portable-x64.zip"
    $setup = "$dist\MayerSttly-$label-setup.exe"
    foreach ($artifact in $zip,$setup) {
        if (Test-Path -LiteralPath $artifact) {
            Assert-PlainTree $artifact
            if (!(Test-Path -LiteralPath $artifact -PathType Leaf)) { throw "Expected file: $artifact" }
            Remove-Item -LiteralPath $artifact -Force
        }
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::Open($zip,'Create')
    try {
        foreach ($item in $files) {
            $entry = 'runtime/' + $item.FullName.Substring($staging.Length+1).Replace('\','/')
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$item.FullName,$entry) | Out-Null
        }
        foreach ($name in 'Start-Portable.cmd','INSTALL.md') {
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,"$PSScriptRoot\$name",$name) | Out-Null
        }
    } finally { $archive.Dispose() }
    $archive = [IO.Compression.ZipFile]::OpenRead($zip)
    try {
        if ($archive.Entries.Count -ne ($files.Count+2)) { throw 'Incomplete portable ZIP' }
        foreach ($item in $files) {
            $entry = $archive.GetEntry('runtime/' + $item.FullName.Substring($staging.Length+1).Replace('\','/'))
            if (!$entry -or $entry.Length -ne $item.Length) { throw "ZIP mismatch: $item" }
        }
    } finally { $archive.Dispose() }
    Write-Host "MayerSttly $version | staging $staging"
    Show-Artifact $zip
    $compiler = Get-Command ISCC.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    $iscc = if ($compiler) { $compiler.Source } else {
        @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe","${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe","$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
            Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    }
    if ($iscc) {
        & $iscc "/DAppVersion=$label" "/DProductVersion=$version" "$PSScriptRoot\installer.iss"
        if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed (exit $LASTEXITCODE)." }
        Show-Artifact $setup
    } else { Write-Warning 'Install Inno Setup 6 to create setup installer. Portable zip ready.' }
    Write-Host "Manual test: Expand-Archive -LiteralPath '$zip' -DestinationPath .\test-022"
    Write-Host 'Run .\test-022\Start-Portable.cmd and follow INSTALL.md.'
} catch {
    [Console]::Error.WriteLine("MayerSttly release failed: $($_.Exception.Message)")
    exit 1
} finally { Pop-Location }
