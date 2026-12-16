# Проверка Mayersttly после задач 7–15

Все команды выполняются из корня исходников. Скрипты лежат в validation. Для сравнения сохраните отдельную сборку этапа 1. Не заменяйте файлы рабочего браузера. Каждый сценарий использует отдельный тестовый профиль. Сценарий E оставляет свой диагностический каталог в work. Сценарии A–D и F удаляют временные профили после закрытия.

## Требования

Windows 10/11 x64, интерактивный рабочий стол, Windows PowerShell 5.1 с UI Automation, Rust stable x64 MSVC с поддержкой edition 2024, Visual Studio Build Tools с C++ и Windows SDK, CMake и Ninja. Версии проекта по ENGINE.json — CEF 158.0.7, Chromium 158.0.8127.108. Сборка загружает соответствующий дистрибутив CEF. Нужны сеть для зависимостей и место под кеш.

Для Stage 2 на Python 3.14 x64 из корня проекта установите зависимости одной командой. Для отдельных проверок Playwright в полном дереве есть requirements-playwright.txt.

```powershell
python -m pip install -r validation/requirements.txt
```

Закройте ресурсоёмкие приложения. Подключите питание. Для повторов сохраняйте одинаковые масштаб экрана, разрешение, режим питания и версию CEF. Во время A, C, D и E не переключайте рабочий стол и не взаимодействуйте с окнами, если сценарий не запросил действия. Для C используется тестовое устройство Chromium и локальная страница 127.0.0.1. Если появится системный запрос реального микрофона, остановите тест.

## Task 17. Обновление существующего runtime Windows x64

Для уже подготовленного runtime CEF 158 заменяйте **только velocity_cef.dll**. В runtime файл velocity_cef.exe — переименованный bootstrap.exe из дистрибутива CEF. Сохраните его при пересборке. Подмена на EXE от Cargo приводит к ошибке «Running in sandbox mode on Windows requires bootstrap.exe». Sandbox должен оставаться включённым.

Если нужно найти оригинал для восстановления той же версии CEF, проверьте `target\release\build\cef-dll-sys\*\out\cef_windows_x86_64\bootstrap.exe`. При заданном CARGO_TARGET_DIR используйте его вместо target. При внешнем CEF_PATH проверьте также путь к дистрибутиву. Размер файла сам по себе не подтверждает совместимость.

Закройте тестовый браузер. В Developer PowerShell x64 из корня mayersttly выполните сборку. Скрипт сохраняет копию исходной DLL в work и проверяет хеши. Если используется отдельный каталог артефактов, укажите его в CARGO_TARGET_DIR.

```powershell
$ErrorActionPreference = 'Stop'
cargo build --release --locked -p velocity_cef
if ($LASTEXITCODE) { throw 'Cargo build failed' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$source = Join-Path $target 'release\velocity_cef.dll'
$stage = "$HOME\Desktop\Mayersttly-Stage2"
$runtime = Join-Path $stage 'runtime-0.19.3'
$exe = Join-Path $runtime 'velocity_cef.exe'
$dll = Join-Path $runtime 'velocity_cef.dll'
$backup = Join-Path $stage 'work\velocity_cef.before17.dll'
$previous = (Get-FileHash $exe).Hash
$expected = (Get-FileHash $source).Hash
if (!(Test-Path $backup)) { Copy-Item $dll $backup }
Copy-Item $source $dll -Force
if ((Get-FileHash $dll).Hash -ne $expected -or (Get-FileHash $exe).Hash -ne $previous) { throw 'Runtime mismatch' }
Set-Location $stage
.\python\python.exe -X utf8 -u validation\verify_stage2.py --all --baseline reports\baseline-stage1.json --out reports\stage2-17
```

Требуется 6/6 PASS на новой DLL. Проверьте runtime.dll_sha256 в reports/stage2-17/combined.json. Затем в тестовом профиле откройте главное меню → Ресурсы. Проверьте тему, прокрутку, обновление памяти, защиту формы и массовую выгрузку. Для возврата к предыдущей DLL закройте тестовый браузер и скопируйте резервную DLL обратно под именем velocity_cef.dll.

## Первая упаковка с нуля


Откройте Developer PowerShell для x64. В примере требуется новый каталог app-shell. Используйте короткие пути согласно DEVELOPMENT.md. Команда cargo build --release --locked собирает проект, но для CEF требуется также упаковка. Не используйте cef/dox для исполняемой сборки.

```powershell
$env:CARGO_TARGET_DIR = 'C:\mayer-build\target'
$env:CEF_PATH = 'C:\mayer-build\cef'
$env:CARGO_BUILD_JOBS = '4'
$env:CMAKE_BUILD_PARALLEL_LEVEL = '4'
cargo build --release --locked -p velocity_cef
if ($LASTEXITCODE) { throw 'Cargo build failed' }
cargo run -p cef --release --locked --bin bundle-cef-app -- velocity_cef --release -o app-shell
if ($LASTEXITCODE) { throw 'Packaging failed' }
New-Item app-shell\assets -ItemType Directory -Force
Copy-Item assets\* app-shell\assets -Recurse -Force
Copy-Item ENGINE.json app-shell
if (Test-Path runtime-0.19.3) { throw 'Use a fresh checkout for this candidate' }
Rename-Item app-shell runtime-0.19.3
$runtime = (Resolve-Path runtime-0.19.3).Path
.\packaging\Prepare-Runtime.ps1 -RuntimePath $runtime -ProfilePath "$PWD\work\stage2-setup-profile"
Get-Item "$runtime\velocity_cef.exe","$runtime\velocity_cef.dll","$runtime\libcef.dll","$runtime\icudtl.dat","$runtime\assets\dashboard.js","$runtime\locales" | Select-Object Name,Length
```

Проверьте права и состав пакета по UPDATE-POLICY.md. Используйте только новый тестовый профиль при подготовке runtime. Комплект должен включать ресурсы CEF, локали и актуальные assets. Не отключайте sandbox. Перед запуском проверьте, что velocity_cef.exe соответствует bootstrap.exe вашего CEF. Передача --app указывает на упакованный velocity_cef.exe. По умолчанию используется runtime-0.19.3\velocity_cef.exe.

## Запуск 16d.2

--app принимает полный путь к **файлу velocity_cef.exe**. Путь к каталогу runtime не подходит. Передайте путь к упакованной сборке с соседней velocity_cef.dll. Пример для PowerShell из portable. После обратного апострофа в конце строки не должно быть пробелов.

```powershell
Set-Location "$HOME\Desktop\Mayersttly-Stage2"
$app = (Resolve-Path '.\runtime-0.19.3\velocity_cef.exe').Path
python -X utf8 -u validation\verify_stage2.py `
  --app "$app" `
  --scenario D `
  --out reports\stage2-16d2-D
if ($LASTEXITCODE -eq 0) {
  python -X utf8 -u validation\verify_stage2.py `
    --app "$app" `
    --all `
    --baseline reports\baseline-stage1.json `
    --out reports\stage2-16d2
}
```

Для встроенного Python замените python на .\python\python.exe. Проба ждёт window_ready в startup.jsonl и native, diagnostics, last_command в state.json до 30 с с шагом 500 мс. Затем до трёх запросов 84 по 5 с, каждый со своим seq. Повторяется только таймаут безопасной пробы отсутствующего ID. Время закрытия процесса учитывается дополнительно. При null смотрите runtime_compat.phase, attempts, elapsed, reason. Исходные пути временные. При ошибке до закрытия доступные логи сохраняются в --out как preflight-startup.jsonl и preflight-process.log. Проверяйте их перед передачей.

--all эквивалентен --scenario=all. Для каждого раунда выбирайте новый --out. В combined.json блок runtime показывает пути, размеры в байтах, время изменения UTC и SHA-256 EXE и DLL. discard_result_in_dll отражает только поиск байтов. Проверка 84 выполняется один раз перед серией с A/C/D в отдельном профиле с одной вкладкой. Для ID 999999999 при force=false и confirmed=false ожидается Missing. При отсутствии команды runtime_compat.native_action_84=false, A/C/D получают SKIPPED. При ошибке запуска или неожиданном ответе значение null и причина в reason. B/E/F отдельно проверку не запускают. При успешной проверке и FAIL самого D смотрите requests, checks и last_diagnostics.

B проверяет интервалы по полным тикам Governor внутри непрерывных участков High/Critical. Минимум 14 900 мс с допуском 100 мс. Elevated и Normal сбрасывают таймер. spacing_intervals_ms содержит список интервалов для каждого участка. Отдельное ограничение high_only по-прежнему исключает Critical из PASS.

## Task 16d — критерии

A/C/D требуют сборки 16c. B/E/F можно запускать на предыдущей версии по отдельности. Общий прогон делайте на одной сборке. Скрипт передаёт флаги SiteCheck, startup-check, UI-check и diagnostics. Команда native_action с command=84 передаёт tab_id из ui.tabs, force и confirmed. Ответ discard_result читается при совпавшем last_command. Пустой ответ требует проверки версии и диагностики. Команда select с index активирует вкладку. GUI-меню для A/C/D не требуется.

| Сценарий | Критерий PASS |
|---|---|
| A | 24 resident, 30 с покоя, 18 уникальных фоновых ID с force=true и confirmed=true. Все 18 приняты и завершены. Через 5 с 18 discarded, 5 background, 1 active, 6 resident. private_bytes_saved ≥ 100 000 000, без автоопераций и неполных измерений. |
| B | 32 страницы workload_v2 без ручных запросов. До 30 с до High, затем 60 с наблюдения. Минимум две принятые и две завершённые выгрузки, интервал внутри периода ≥ 14,9 с, пропуски по лимиту > 0, без Critical, stale, blocked, needs_confirm и other_errors. |
| C | Пять вкладок. После каждого действия активируются три нейтральные вкладки для исключения Recent. Для тестового getUserMedia на localhost с искусственным устройством дважды Blocked(WebRtcAudio), включая ручное подтверждение, без выгрузки. Для формы автоматически Blocked(UnsavedForms), вручную NeedsConfirmation, после подтверждения одна выгрузка. Проверяются дельты счётчиков. |
| D | Прокрутка до 1500 px, 650 мс и DeepScroll. После подтверждённой 84 дождаться исчезновения документа, select по индексу, проверить ID, готовность и через 2 с позицию 1450–1550 px и рост scroll_restored_count ≥ 1. |
| E | Успех функциональных проверок и peak − before ≤ 50 000 000 байт. criteria.baseline_comparison оценивает экономию ≥ 30% на том же фото отдельно. Без подходящего baseline статус deferred до 16e. saved_bytes — разница пиковых приростов. Спад после пика равен peak − after. |
| F, задача 15 | Холодное открытие профиля с 24 восстановленными вкладками, 2000 записей истории, 2000 закладок и 100 загрузок | Контроль количеств и порядка entry → library_loaded → window_ready. library_load_us < 100000. Интервал от entry включает и другие операции |

## Диагностика

При ошибках чтения state.json выполняются до трёх попыток с паузой 500 мс и общим пределом 5 с. В B state_read_errors считает исчерпанные серии. Пропущенные измерения не заменяются старыми. При INCONCLUSIVE проверьте доступность временной папки и повторите в новом каталоге. При ERROR смотрите error_details, last_diagnostics и requests, если они уже получены. Для E при ошибке PowerShell сохраняются оба потока. Проверяйте содержимое перед передачей отчёта, оно может содержать локальные пути.
