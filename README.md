![Mayersttly](docs/media/banner.svg)

<div align="center">

# MayerSttly

**Браузер с открытым исходным кодом, терминальным интерфейсом и живыми пиксельными сценами.**  
Оболочка на Rust, веб-страницы обрабатывает Chromium через CEF.

[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6?style=for-the-badge&logo=windows)](https://github.com/GOROMAJI/mayersttly/releases/latest)
[![Language](https://img.shields.io/badge/language-Rust-000000?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Engine](https://img.shields.io/badge/engine-CEF%20158%20%2F%20Chromium%20158-4285F4?style=for-the-badge&logo=chromium)](https://bitbucket.org/chromiumembedded/cef)
[![License](https://img.shields.io/badge/license-MIT-3DA639?style=for-the-badge)](VELOCITY-LICENSE)
[![Tests](https://img.shields.io/badge/tests-216%20passed-brightgreen?style=for-the-badge)]()
[![Regression](https://img.shields.io/badge/windows%20regression-6%2F6%20PASS-brightgreen?style=for-the-badge)]()

**MayerSttly 0.22.1 · Windows x64 · CEF 158.0.7**

**[⬇ Скачать последний релиз](https://github.com/GOROMAJI/mayersttly/releases/latest)** ·
[Установка](INSTALL.md) ·
[Сборка](docs/BUILD.md) ·
[Roadmap](ROADMAP.md) ·
[Changelog](CHANGELOG.md)

</div>

---

## Выпуск 0.22.1

[Обзор функций со скриншотами](docs/0.22.1/RELEASE.md) · [Ответственность и сетевые функции](NOTICE-RU.txt)

## Скачать и установить

Готовые сборки — на странице [**последнего релиза**](https://github.com/GOROMAJI/mayersttly/releases/latest):

| Файл | Что это |
|---|---|
| `MayerSttly-0.22.1-setup.exe` | Установщик (per-user, **без прав администратора**). Создаёт ярлык в меню «Пуск». |
| `MayerSttly-0.22.1-portable-x64.zip` | Portable-версия. Распакуй куда угодно, запусти `Start-Portable.cmd`. |

> ⚠️ **SmartScreen**: установщик не подписан цифровой подписью, поэтому Windows может показать предупреждение. Нажми **More info → Run anyway**.

Полная инструкция — [INSTALL.md](INSTALL.md). Сборка из исходников — [docs/BUILD.md](docs/BUILD.md) и [INSTALL.md](INSTALL.md).

Оформление главной, сцены и фото/GIF: **Настройки → Оформление → Сцены и виджеты**.  
Мини-плеер показывает музыку из открытых совместимых вкладок (обложка, исполнитель, пауза, переключение треков — если сервис передал Media Session). Видео/GIF-баннер плеера сохраняется локально: «Сцены и виджеты → Твой саундтрек».

Закрепление вкладки — правой кнопкой или `Ctrl+Shift+D`; изменение порядка — перетаскиванием или `Ctrl+Shift+←/→`. До 12 своих ссылок на главной настраиваются в оформлении.

---

## Как выглядит

Начальная страница «У костра»: два анимированных маскота, огонь и случайные строки кода в небе.

![Начальная страница — костёр](docs/media/camp.png)

Собственные иконки и нативные настройки:

![Настройки браузера](docs/media/settings-dark.png)

Статичная терминальная сцена:

![Начальная страница — терминал](docs/media/terminal.png)

Скриншоты показывают содержимое новой вкладки. Маскоты и огонь используют по восемь кадров. Главная оформлена матовым стеклом. Движение можно отключить; учитывается системное предпочтение уменьшенной анимации.

---

## Первый запуск и личная главная

![Знакомство с браузером](docs/media/welcome.png)

Часы в трёх стилях, локальные фотокарточки, 40 вариаций названия, мастер первого запуска и встроенный короткий видеообзор. Собственной аналитики нет; правила сторонних сайтов описаны отдельно.

---

## ✨ Что нового в 0.22

**Stage 1 (0.20) — оптимизация существующего кода:**

- Диагностика (80+ счётчиков), пакетное восстановление вкладок (32 вкладки: 1088 → 64 перестановки, **17×**)
- Фоновая запись `session.json` / `library.json` — переключение вкладок больше не перезаписывает библиотеку
- Оптимизация строковых преобразований, очистка медиаданных, кэш иконок, инкрементальное обновление UI
- `refresh_full_count = 0` везде, кроме старта; `cef_set_image_count = 0` в стабильных фазах

**Stage 2 (0.21) — управление памятью:**

- `ResourceMonitor` — измерение памяти, 4 уровня давления, гистерезис 10%
- `ResourceGovernor` — планирование действий, `AutoDiscard` с rate limit 15 сек
- `TabLifecycle` — Dormant / Active / Background / Discarding / Discarded / Closing / Detached
- Ручная выгрузка (`request_discard`), восстановление прокрутки, защита WebRTC / форм / POST / загрузок
- Оптимизация импорта фото (**peak ≤ 50 МБ**, JPEG: −71% на Linux-замере)
- Ленивая библиотека: 2000 записей истории + 2000 закладок за **30 мс**

**Stage 3 (0.22) — продуктовые фичи:**

- **Memory Dashboard** — нативная панель «Ресурсы» с живыми цифрами
- **Resource Profiles** — Balanced / Minimal / Game / Work
- **Game Mode** — временный режим: всё фоновое выгружается, анимации отключены, polling 10/30 сек
- **Eco Mode** — мягче Game Mode; автоактивация при питании от батареи (опционально)
- **Command Palette** — `Ctrl+Shift+P`, 20+ команд, поиск по русским и английским ключевым словам
- **Lite Home** — облегчённая домашняя страница: **−92.6%** HTML+JS+CSS (7.3 КБ вместо 99 КБ)
- **Sleeping Tabs Indicator** — выгруженные вкладки отличаются (◌ + приглушённый цвет), tooltip с временем и причиной защиты
- **Memory Budget** — мягкий лимит RAM: пороги давления пересчитываются от бюджета
- **Tab Hibernation Groups** — группы как метаданные; переключение = выгрузка старой + восстановление выбранной
- **Fast Session Restore** — аудит подтвердил: startup ~430–500 мс на 32 вкладки

**Task 29 — иконка:** CEF `SetWindowAppIcon` + `rcedit` в `build.ps1` — правильная иконка MayerSttly в панели задач, Alt+Tab и проводнике.

---

## Что уже есть

- Вкладки, восстановление сессии и отложенная загрузка фоновых вкладок
- Адресная строка, Google, Яндекс и DuckDuckGo, поиск с префиксами `g`, `y` и `d`
- История, закладки и загрузки с выбором пути и отменой
- Приватные окна с отдельным контекстом в памяти и разрешения сайтов
- Локальное хранилище паролей Windows DPAPI с явной разблокировкой и заполнением по команде пользователя
- Импорт совместимых CSV с паролями и HTML с закладками
- Две сцены главной страницы: «Терминал» и «У костра»
- Нативный UI через CEF Views (toolbar, панели, диалоги), собственные иконки
- **Автовыгрузка фоновых вкладок** при давлении памяти (защита активной, закреплённых, недавних, медиа, форм, загрузок)
- **4 профиля ресурсов**, Game Mode, Eco Mode, Memory Budget
- **Command Palette** (`Ctrl+Shift+P`), **Lite Home**, **Tab Hibernation Groups**
- **Memory Dashboard** — нативная панель «Ресурсы»

---

## 🏗 Архитектура

```text
┌───────────────────────────────────────────────────────────────┐
│                    MayerSttly (Rust)                          │
│                                                               │
│  ┌───────────────────────────────────────────────────────┐    │
│  │              Native UI (CEF Views)                    │    │
│  │  Toolbar · Tabs · Resource Panel · Profiles · Palette │    │
│  └───────────────────────────────────────────────────────┘    │
│                                                               │
│  ┌─────────────────────┐    ┌─────────────────────────────┐   │
│  │  Memory Manager     │    │  Tab Lifecycle              │   │
│  │  · ResourceMonitor  │◄──►│  · Dormant / Active /       │   │
│  │  · Governor         │    │    Background / Discarded   │   │
│  │  · AutoDiscard      │    │  · Protections (WebRTC,     │   │
│  │  · Memory Budget    │    │    forms, POST, scroll)     │   │
│  └─────────────────────┘    └─────────────────────────────┘   │
│                                                               │
│  ┌───────────────────────────────────────────────────────┐    │
│  │           Persistence (background worker)              │    │
│  │     session.json · library.json · profiles.json        │    │
│  └───────────────────────────────────────────────────────┘    │
└───────────────────────────┬───────────────────────────────────┘
                            │
                  CEF 158 / Chromium 158
                            │
        ┌───────────────────┼───────────────────┐
        ▼                   ▼                   ▼
    Renderer            Renderer            GPU
    Blink + V8          Blink + V8
