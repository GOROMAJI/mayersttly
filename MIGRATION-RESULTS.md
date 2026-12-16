# Перенос Velocity на Chromium / CEF — результаты

**Решение: можно продолжать разработку браузера на CEF.** Основные блокеры Servo в этой проверке не воспроизвелись. Это допуск к следующему этапу разработки, не готовность к публичному релизу.

## Что перенесено

- Собрано Windows x64 приложение на Rust с CEF 158.0.7 / Chromium 158.0.8127.108.
- Sandbox включён через CEF bootstrap; не применялись no-sandbox, single-process или отключение GPU.
- Стартовая страница Google / Яндекс перенесена. CEF Chrome runtime предоставляет адресную строку, вкладки и навигацию; собственный интерфейс ещё предстоит сделать.
- Постоянный локальный профиль app/profile/Default. Нет собственного сервера или аккаунта браузера. Парольная синхронизация не реализована.
- Servo и исходные результаты сохранены отдельно; старая сборка не заменена.

## Условия и ограничения сравнения

- Тот же компьютер: Windows 10 Pro, Xeon E5-2670 v3, 24 потока, около 16 ГиБ RAM.
- GUI, внутренний viewport 1280×720, отдельный профиль на каждый повтор. 500 DOM-карточек и заполненный массив 4 МиБ в каждой вкладке.
- Три последовательные серии CEF. Память суммируется по дереву собственных процессов; работающий отдельно пользовательский Servo не включён.
- Working set — сумма resident memory, с возможным повторным учётом общих страниц. Private commit — отдельная метрика, не физическая RAM.
- Перед состоянием «1 вкладка» выполняются переходы и принудительный layout. Это не число памяти сразу после запуска и не сравнение с пользовательскими 119 МБ.
- У Servo и CEF разные драйверы и архитектура изоляции. Время готовности через драйвер не равно времени первого кадра. Кеш ОС не очищался. Общая победа в скорости не установлена.

## Память: медиана трёх повторений

| Состояние | Servo working set, МиБ | CEF working set, МиБ | Servo private commit, МиБ | CEF private commit, МиБ |
|---|---:|---:|---:|---:|
| 1 вкладка после нагрузки | 335.6 | 741.4 | 442.7 | 605.0 |
| 10 вкладок | 563.0 | 1337.6 | 787.9 | 943.2 |
| 30 вкладок | 1065.0 | 2639.9 | 1554.6 | 1592.2 |
| После закрытия 29 вкладок | 430.5 | 790.4 | 565.1 | 618.1 |

## Синтетическая отзывчивость

Принудительный layout (500 изменений ширины с синхронным чтением геометрии): Servo — 1747.2 мс, CEF — 637.2 мс на проход, медиана 15 проходов у каждого. Это узкий стресс-тест движка, не результат всего браузера или реальных сайтов.
CEF: медиана старта до доступности локального документа через CDP — 928.8 мс. Разницу с WebDriver Servo нельзя трактовать как чистую разницу запуска движков.

## Функциональные проверки

| Проверка | Успешные повторы CEF |
|---|---:|
| fetch | 3/3 |
| worker | 3/3 |
| indexeddb | 3/3 |
| serviceworker | 3/3 |
| offline_audio | 3/3 |
| webrtc_loopback | 3/3 |

IndexedDB проверяется записью и чтением; Service Worker — перехватом fetch; WebRTC — передачей сообщения через локальный DataChannel без внешнего STUN и без камеры/микрофона. Это не проверка реального видеозвонка. Worker и offline audio также проверяются операциями, а не только наличием API.

## Изоляция Windows

- Повтор 1: renderer tokens — [{"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}, {"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}, {"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}, {"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}].
- Повтор 2: renderer tokens — [{"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}, {"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}, {"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}, {"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}].
- Повтор 3: renderer tokens — [{"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}, {"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}, {"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}, {"integrity_rid": 0, "integrity": "untrusted", "restricted": true, "app_container": false}].

Состояние chrome://sandbox и скриншоты сохранены отдельно. Ограниченный токен с низким/недоверенным integrity level подтверждает наличие OS-ограничений renderer в этой сборке. При этом Network Service отмечен Not Sandboxed, NetworkServiceSandbox и RendererAppContainer выключены. Поэтому нельзя утверждать, что все процессы изолированы или что конфигурация равна защищённости Chrome. Проверка и усиление изоляции сетевого сервиса — отдельная задача перед публичным выпуском. Это не полноценный аудит всех границ безопасности, всех типов процессов или всех будущих интеграций.

## Локальный профиль

Проверка после закрытия и нового запуска: {"local_storage": true, "cookie": true, "read_shutdown_graceful": true}.

## Публичные сайты

- google: servo browser - Поиск в Google; навигация driver_returned. Скриншот: reports\migration-final\run-1\google.png.
- yandex: Are you not a robot?; навигация driver_returned. Скриншот: reports\migration-final\run-1\yandex.png.
- youtube: YouTube; навигация error_or_timeout. Скриншот: reports\migration-final\run-1\youtube.png.
- gmail: Gmail: Secure, AI-Powered Email for Everyone | Google Workspace; навигация error_or_timeout. Скриншот: reports\migration-final\run-1\gmail.png.
- yandex-mail: Почта Яндекс 360 — бесплатная электронная почта: регистрация, вход, создание почтового ящика; навигация driver_returned. Скриншот: reports\migration-final\run-1\yandex-mail.png.
- google-docs: Sign in - Google Accounts; навигация error_or_timeout. Скриншот: reports\migration-final\run-1\google-docs.png.

Это только публичные страницы без личных аккаунтов. CAPTCHA, страницы входа и сетевые ошибки не считаются успешной проверкой полного приложения. Не подтверждены авторизация Google/Яндекс, редактирование документов, реальное видео/аудио, DRM, камера/микрофон и видеоконференции. Наличие codec API не доказывает H.264/AAC/DRM; официальная CEF-сборка может отличаться от Chrome по медиакодекам.

## Критерии решения

- three_runs_completed: PASS.
- web_api_probes: PASS.
- renderer_restricted_low_integrity: PASS.
- profile_survives_restart: PASS.
- graceful_shutdown: PASS.

## Можно ли продолжать план

Да — можно переходить к собственной оболочке и управлению локальным профилем. Основание: повторяемый запуск, рабочие базовые веб-API, реальная изоляция renderer и сохранение данных после перезапуска.

Ближайшие задачи:

1. Собственная адресная строка с единым выбором Google / Яндекс, обработкой URL и горячими клавишами.
2. Вкладки и новая вкладка Velocity, восстановление сессии, история и закладки.
3. Настройки локальных профилей, очистка данных и разрешения сайтов.
4. Загрузки, поиск по странице и тесты реальных авторизованных приложений и медиасценариев.
5. Производительность оптимизировать по зафиксированным сценариям; не отключать изоляцию ради памяти. До релиза нужны подписанные обновления, проверка лицензий и отдельные проверки безопасности.

## Запуск и воспроизведение

- Приложение: app/velocity_cef.exe; рядом должны оставаться все файлы runtime.
- Исходники и сборка: README.md, Cargo.lock, examples/cefsimple/.
- Проверки: validation/run.py; requirements.txt фиксирует зависимости тестов.
- Сырые данные: reports/migration-final/results.json; итоговые критерии: decision.json.
- Основа Rust bindings: https://github.com/tauri-apps/cef-rs/tree/da1a10e485f12e3dd8af978bdfdfe1af0f850057 .
