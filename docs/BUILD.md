# Сборка Windows x64

Нужны Rust stable с MSVC, Visual Studio C++ Build Tools и Windows SDK, Python, CMake и Ninja. Команды выполняются из Developer PowerShell в корне исходников. CEF скачивается во время сборки; нужны сеть и достаточно диска. `Cargo.lock` сохраняется без изменений.

Используйте короткие пути для `CARGO_TARGET_DIR` и `CEF_PATH`: длинные пути CEF могут приводить к ошибкам инструментов Windows. Выберите собственные каталоги вне профиля браузера, например `C:\m-build\target` и `C:\m-build\cef`.

```powershell
$env:CARGO_TARGET_DIR = 'C:\m-build\target'
$env:CEF_PATH = 'C:\m-build\cef'
python -m venv .buildtools
.\.buildtools\Scripts\python.exe -m pip install cmake==4.5.1 ninja==1.13.2
$env:PATH = "$PWD\.buildtools\Scripts;$env:PATH"
$env:CARGO_BUILD_JOBS = '4'
$env:CMAKE_BUILD_PARALLEL_LEVEL = '4'
cargo test -p velocity_cef --lib --release --locked
cargo run -p cef --release --locked --bin bundle-cef-app -- velocity_cef --release -o runtime-0.19.3
New-Item runtime-0.19.3/assets -ItemType Directory -Force
Copy-Item assets/* runtime-0.19.3/assets -Recurse -Force
Copy-Item ENGINE.json runtime-0.19.3/ENGINE.json -Force
.\packaging\Prepare-Runtime.ps1 -RuntimePath "$PWD\runtime-0.19.3" -ProfilePath "$PWD\user-data"
.\packaging\Seal-Runtime.ps1 -RuntimePath "$PWD\runtime-0.19.3" -Version 0.19.3
.\packaging\Activate-Runtime.ps1 -RuntimePath "$PWD\runtime-0.19.3"
.\Start-Mayersttly.cmd
```

Используйте новый каталог runtime: не собирайте поверх активного пакета. Перед активацией закройте браузер. Не отключайте sandbox для обхода ошибок. Подробнее: [пакеты и откат](../UPDATE-POLICY.md).

Это документирование существующего локального процесса. Повторная сборка из этого экспортированного архива на чистой машине при подготовке публикации не выполнялась. Версии инструментов взяты из локального проекта и не являются обещанием совместимости со всеми окружениями.

`validation` содержит исторические интеграционные сценарии. Они могут требовать отдельных runtime, профилей, Python-зависимостей и расположения исходного рабочего пространства. Не запускайте их на основном профиле; это не готовая CI-матрица. Исторические отчёты сохранены в корне; папка отчётных артефактов `reports/` в архив не включена.
