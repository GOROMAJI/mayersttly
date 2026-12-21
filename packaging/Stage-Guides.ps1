param([Parameter(Mandatory)][string]$Runtime, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = (Resolve-Path -LiteralPath $Runtime).Path
$files = @('docs/EXTENSIONS.md','docs/SYNC.md',"docs/RELEASE-$Version.md",'docs/FEATURES-0.23.1.md','docs/SIGNING.md',
    'skills/README.md','skills/mayersttly-extension-dev.md','skills/mayersttly-theme-dev.md',
    'skills/mayersttly-profile-sync.md','skills/mayersttly-zapret-strategy.md')
$base = "https://github.com/GOROMAJI/mayersttly/blob/v$Version/"
foreach ($file in $files) {
    $source = Join-Path $root $file
    $dest = Join-Path $target $file
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest) | Out-Null
    $text = [IO.File]::ReadAllText($source)
    $text = $text.Replace('](../examples/', "]($($base)examples/").Replace('](../README.md)', "]($($base)README.md)")
    [IO.File]::WriteAllText($dest, $text, [Text.UTF8Encoding]::new($false))
}
Copy-Item -LiteralPath (Join-Path $root 'examples/cefsimple/src/shared/coding/NOTICE.txt') -Destination (Join-Path $target 'CodeMirror-NOTICE.txt') -Force
