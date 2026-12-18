#requires -Version 5.1
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Archive)
$ErrorActionPreference = 'Stop'
$source = (Resolve-Path -LiteralPath $Archive).Path
$target = Join-Path $PSScriptRoot 'zapret'
if (Test-Path -LiteralPath $target) { throw 'Папка zapret уже существует. Файлы не изменены.' }
if (Get-Process velocity_cef,winws -ErrorAction SilentlyContinue) { throw 'Сначала закройте браузер и WinWS.' }
$expected = '06332278C5A4C450C1E5D738E6DEB5D692F646CC139C68953267EC7F8A3D8CC8'
if ((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash -ne $expected) { throw 'Архив отличается от проверенной версии 1.10.3. Импорт отменён.' }
$stage = Join-Path $PSScriptRoot ('.optional-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null
$copy = Join-Path $stage 'bundle.zip'
Copy-Item -LiteralPath $source -Destination $copy
if ((Get-FileHash -LiteralPath $copy).Hash -ne $expected) { throw 'Архив изменился при копировании.' }
Expand-Archive -LiteralPath $copy -DestinationPath $stage
$folder = Join-Path $stage 'zapret-discord-youtube-1.10.3'
if (!(Test-Path -LiteralPath "$folder\bin\winws.exe" -PathType Leaf)) { throw 'Неполный пакет.' }
[IO.Directory]::Move($folder,$target)
Remove-Item -LiteralPath $copy
[IO.Directory]::Delete($stage,$false)
Write-Output 'Файлы подключены. Программы и драйверы не запущены.'
