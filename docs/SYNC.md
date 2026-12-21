# Перенос профиля и синхронизация

**Сейчас работает локальный импорт отдельных данных.** Единого экспорта профиля, облачного аккаунта и автоматической синхронизации в этой версии нет. Ниже описан проект ручного переноса для Task 46.

## Что можно сделать сегодня

В Chrome или Edge экспортируйте закладки в HTML. В MayerSttly откройте управление паролями и выберите «Импорт закладок HTML…». Для совместимого CSV UTF-8 отдельно разблокируйте хранилище и выберите «Импорт паролей CSV…». Входной файл ограничен 8 МиБ. CSV содержит открытые пароли. Храните его локально, не пересылайте в чат и удалите после проверки. Реализация находится в [vault.rs](../examples/cefsimple/src/shared/vault.rs).

## Локальные данные

| Источник в каталоге профиля | Содержимое | Предлагаемый перенос |
| --- | --- | --- |
| [library.json](../examples/cefsimple/src/shared/library.rs) | bookmarks и history содержат url, title и visited в секундах Unix. downloads хранит сведения о загрузках | Закладки по умолчанию, история по согласию. До 2000 записей каждого вида. Загрузки и пути исключены |
| [appearance.json](../examples/cefsimple/src/shared/lite_home.rs) | light, mascots, decor, lite_home, theme, proxy и необязательные zapret_strategy, zapret_enabled | Оформление по выбору. Прокси отдельным блоком по согласию, всегда выключен. Стратегии и запуск сторонних программ исключены |
| [profiles.json](../examples/cefsimple/src/shared/resource_profiles.rs) | Версия 1, размер до 4096 байт включительно, активный профиль, бюджет в десятичных МБ, параметры рендереров, BFCache и Eco | Настройки ресурсов по выбору. Нулевой бюджет возвращает пороги профиля |
| [session.json](../examples/cefsimple/src/shared/group_data.rs) | version, engine, active, tabs, необязательные groups и active_group. У вкладки url, title, pinned и необязательный group_id | Не переносится. Вкладки назначения остаются на месте |

## Проект экспорта v1

Предлагается один файл profile.json в UTF-8 без ZIP. Для переноса достаточно одного документа, распаковка не нужна. Файл не зашифрован. Адреса могут содержать поисковые запросы и временные ключи. Исключайте конфиденциальные ссылки, cookies, токены, пароли, ключи хранилища, платёжные данные и кэш. Передавайте файл по защищённому каналу.

**Пример** с явно выбранной темой и отключённым прокси. Отсутствие history сохраняет историю на устройстве назначения.

```json
{
  "format": "mayersttly-profile",
  "version": 1,
  "bookmarks": [{"url":"https://example.org/","title":"Пример","visited":1700000000}],
  "appearance": {"lite_home":true,"theme":{"base":"dark","accent":"#89E2C2"}},
  "profiles": {"version":1,"active":"balanced","memory_budget_mb":1536},
  "proxy": {"type":"socks5","host":"127.0.0.1","port":1080,"enabled":false}
}
```

## Предлагаемая JSON Schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "format":{"const":"mayersttly-profile"},
    "version":{"const":1},
    "bookmarks":{"type":"array","maxItems":2000,"items":{"type":"object","additionalProperties":false,"properties":{"url":{"type":"string","pattern":"^https?://","format":"uri"},
    "title":{"type":"string"},
    "visited":{"type":"integer","minimum":0,"maximum":9007199254740991}},
    "required":["url","title","visited"]}},
    "history":{"type":"array","maxItems":2000,"items":{"type":"object","additionalProperties":false,"properties":{"url":{"type":"string","pattern":"^https?://","format":"uri"},
    "title":{"type":"string"},
    "visited":{"type":"integer","minimum":0,"maximum":9007199254740991}},
    "required":["url","title","visited"]}},
    "appearance":{"type":"object","additionalProperties":false,"properties":{"light":{"type":"boolean"},
    "decor":{"type":"boolean"},
    "mascots":{"type":"integer","minimum":0,"maximum":255},
    "lite_home":{"type":"boolean"},
    "theme":{"type":"object","additionalProperties":false,"properties":{"base":{"enum":["dark","light","system"]},
    "accent":{"type":"string","pattern":"^#[0-9A-Fa-f]{6}$"},
    "tab_shape":{"enum":["rounded","square","pill"]},
    "tab_border_width":{"type":"integer","minimum":0,"maximum":2},
    "tab_border_color":{"anyOf":[{"type":"string","pattern":"^#[0-9A-Fa-f]{6}$"},{"type":"null"}]},
    "tab_active_fill":{"enum":["surface","accent","custom"]},
    "custom_fill":{"type":"string","pattern":"^#[0-9A-Fa-f]{6}$"},
    "panel_border_width":{"type":"integer","minimum":0,"maximum":2},
    "panel_border_color":{"anyOf":[{"type":"string","pattern":"^#[0-9A-Fa-f]{6}$"},{"type":"null"}]},
    "panel_radius":{"type":"integer","minimum":0,"maximum":12},
    "density":{"enum":["normal","compact","comfortable"]},
    "render_style":{"enum":["smooth","pixel_art"]},
    "high_contrast":{"type":"boolean"}}}}},
    "profiles":{"type":"object","additionalProperties":false,"properties":{"version":{"const":1},
    "active":{"enum":["balanced","minimal","game","work"]},
    "auto_eco_on_battery":{"type":"boolean"},
    "memory_budget_mb":{"type":"integer","minimum":0,"maximum":4294967295},
    "disable_bfcache":{"type":"boolean"},
    "renderer_process_limit":{"type":"integer","minimum":0,"maximum":4294967295}},
    "required":["version","active"]},
    "proxy":{"type":"object","additionalProperties":false,"properties":{"type":{"const":"socks5"},
    "host":{"type":"string","minLength":1},
    "port":{"type":"integer","minimum":1,"maximum":65535},
    "enabled":{"const":false}},
    "required":["type","host","port","enabled"]}},
  "required": ["format","version","bookmarks"]
}
```

## Как должен работать перенос в Task 46

1. На исходном устройстве в будущем разделе «Экспорт профиля» выбрать категории, проверить список доменов и сохранить JSON. Настройки сети и история выключены по умолчанию.
2. На целевом устройстве сохранить резервную копию закрытого профиля. В будущем разделе «Импорт профиля» выбрать файл и просмотреть изменения до записи.
3. Отклонить неизвестные версии и поля, повторяющиеся ключи и ошибочные типы. Дополнительно разобрать HTTP(S) URL, запретить логин и пароль в адресе. Проверить host и port правилами [ProxyConfig](../examples/cefsimple/src/shared/proxy_config.rs), значения ресурсов правилами целевой версии и размер итогового appearance.json менее 4096 байт. Схема не заменяет эти проверки.
4. Предлагается объединять закладки по URL с сохранением локального названия, историю по паре URL и visited. При переполнении показать конфликт до записи. Пропущенные поля оставить без изменения. Пустые массивы ничего не удаляют. Подтверждённый proxy записать в appearance.proxy с enabled=false.
5. Подготовить временные файлы, проверить повторным чтением и применить после подтверждения. При частичной ошибке восстановить весь набор из резервной копии. Проверить число записей, тему и профиль после перезапуска.

[Инструкция для ИИ](../skills/mayersttly-profile-sync.md) · [К README](../README.md)
