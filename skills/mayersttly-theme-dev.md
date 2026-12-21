# ИИ · Создание темы

Попросите пользователя указать фон, акцент, форму вкладок и плотность. Верните только объект theme и короткую таблицу контраста. Используйте [Theme](../examples/cefsimple/src/shared/theme.rs) и [Preferences](../examples/cefsimple/src/shared/lite_home.rs) целевой версии. Встроенный редактор — предпочтительный способ настройки.

## Пример «Мята»

```json
{
  "base": "dark",
  "accent": "#89E2C2",
  "tab_shape": "rounded",
  "tab_border_width": 1,
  "tab_border_color": null,
  "tab_active_fill": "custom",
  "custom_fill": "#203E44",
  "panel_border_width": 1,
  "panel_border_color": "#89E2C2",
  "panel_radius": 8,
  "density": "normal",
  "render_style": "smooth",
  "high_contrast": false
}
```

## JSON Schema для поля appearance.json → theme

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "base":{"enum":["dark","light","system"]},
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
    "high_contrast":{"type":"boolean"}}
}
```

Это строгий профиль для генерации. Serde подставляет значения по умолчанию для отсутствующих полей, а resolve ограничивает толщину рамок и радиус. Для цвета требуется # и шесть шестнадцатеричных цифр. null означает отсутствие явно заданного цвета рамки. system_light вычисляется во время работы и не сериализуется. Для заливки custom задайте custom_fill. Поле light на верхнем уровне не заменяет theme.base.

## Проверка

1. На копии закрытого профиля замените только theme. Сохраните прочие поля, включая proxy. Не просите прислать весь файл. Размер итогового appearance.json в UTF-8 должен быть меньше 4096 байт, иначе загрузятся значения по умолчанию.
2. Для каждого канала возьмите v = значение / 255. При v ≤ 0.04045 используйте v / 12.92, иначе ((v + 0.055) / 1.055)^2.4. Яркость L = 0.2126R + 0.7152G + 0.0722B. Контраст равен (Lсветлая + 0.05) / (Lтёмная + 0.05).
3. Ориентир для обычного текста — 4.5:1. Сравните белый текст с #203E44 и чёрный с #89E2C2. Функция contrast выбирает чёрный при L > 0.1791288, иначе белый. Это не гарантирует читаемость всех элементов.
4. Проверьте активную вкладку, наведение, фокус, панели, высокий контраст и оба варианта system. При ошибке верните копию при закрытом браузере.

[Все инструкции](README.md)
