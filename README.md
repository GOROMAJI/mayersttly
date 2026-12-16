<div align="center">

# MayerSttly

**Браузер на Rust + CEF 158 + Chromium 158 с экстремальной оптимизацией памяти.**

[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6?style=for-the-badge&logo=windows)](https://github.com/GOROMAJI/mayersttly/releases/latest)
[![Language](https://img.shields.io/badge/language-Rust-000000?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Engine](https://img.shields.io/badge/engine-CEF%20158%20%2F%20Chromium%20158-4285F4?style=for-the-badge&logo=chromium)](https://bitbucket.org/chromiumembedded/cef)
[![License](https://img.shields.io/badge/license-MIT-3DA639?style=for-the-badge)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-216%20passed-brightgreen?style=for-the-badge)]()
[![Regression](https://img.shields.io/badge/windows%20regression-6%2F6%20PASS-brightgreen?style=for-the-badge)]()

**[⬇ Скачать последний релиз](https://github.com/GOROMAJI/mayersttly/releases/latest)** ·
[Документация](INSTALL.md) ·
[Changelog](CHANGELOG.md)

</div>

---

## О проекте

MayerSttly — это браузер, который **по-настоящему бережёт память**. В отличие от Chrome, Firefox и Edge, здесь каждый компонент спроектирован под одну цель: минимальное потребление RAM и мгновенная отзывчивость при большом количестве открытых вкладок.

Не форк Chromium. Не Electron-обёртка. Собственный нативный интерфейс через CEF Views, собственный менеджер жизненного цикла вкладок, собственная политика управления ресурсами — всё на Rust поверх CEF 158.

---

## ✨ Ключевые особенности

| | |
|---|---|
| 🧠 **Умная выгрузка вкладок** | При нехватке памяти фоновые страницы выгружаются автоматически. Активная, закреплённые и недавние защищены. При возврате — восстановление с сохранением позиции прокрутки. |
| 🎚 **4 профиля ресурсов** | **Balanced** · **Minimal** · **Game** · **Work** — переключение порогов памяти, интервалов выгрузки и фоновой активности одной кнопкой. |
| 🎮 **Game Mode** | Временный режим для игровых сессий: мгновенно выгружает всё фоновое, отключает анимации, замедляет фоновые задачи. |
| 🔋 **Eco Mode** | Автоматически включается при переходе на питание от батареи (опционально). Мягче Game Mode, экономит энергию. |
| 📊 **Memory Dashboard** | Нативная панель с живым потреблением RAM, давлением по уровням (Normal / Elevated / High / Critical), списком вкладок с оценкой памяти и историей действий Governor. |
| ⚡ **Command Palette** | `Ctrl+Shift+P` — быстрый доступ ко всем действиям браузера: профили, Game Mode, выгрузка, навигация. |
| 🪶 **Lite Home** | Облегчённая домашняя страница: **92.6% меньше** HTML+JS+CSS (7.3 КБ вместо 99 КБ). Только поиск, быстрые ссылки, статический фон. |
| 😴 **Sleeping Tabs Indicator** | Выгруженные вкладки визуально отличаются (◌ + приглушённый цвет). Tooltip показывает, когда вкладка была выгружена и почему защищена. |
| 📉 **Memory Budget** | Мягкий пользовательский лимит RAM: пороги давления автоматически пересчитываются от бюджета. Активная вкладка не выгружается никогда. |
| 📁 **Tab Hibernation Groups** | Группы вкладок как метаданные. Переключение группы = выгрузка старой + восстановление выбранной вкладки новой. |

<details>
<summary><b>Ещё оптимизации (Stage 1–2, невидимые снаружи)</b></summary>

- **Пакетное восстановление** — 32 вкладки за 64 перестановки вместо 1088 (17×)
- **Фоновая запись** — session.json и library.json пишутся в отдельном потоке; переключение вкладок больше не перезаписывает библиотеку
- **Инкрементальное обновление UI** — `refresh_full_count = 0` везде, кроме старта
- **Кэш иконок** — `cef_set_image_count = 0` в стабильных фазах
- **Оптимизация импорта фото** — пиковое потребление renderer снижено на 71% для JPEG (Linux-замер)
- **Ленивая библиотека** — загрузка 2000 записей истории + 2000 закладок за 30 мс
- **Защита от потери данных** — WebRTC (звонки), демонстрация экрана, активные загрузки, несохранённые формы блокируют выгрузку

</details>

---

## 📸 Скриншоты

<div align="center">

<!-- Замени на реальные скриншоты, когда будут -->
<!-- ![Memory Dashboard](assets/screenshots/dashboard.png) -->
<!-- ![Command Palette](assets/screenshots/palette.png) -->
<!-- ![Resource Profiles](assets/screenshots/profiles.png) -->

*Скриншоты появятся в следующих обновлениях.*

</div>

---

## 📥 Установка

### Готовые сборки

Перейди на страницу [**последнего релиза**](https://github.com/GOROMAJI/mayersttly/releases/latest) и скачай один из двух вариантов:

| Файл | Что это |
|---|---|
| `MayerSttly-0.22-setup.exe` | Установщик (per-user, **без прав администратора**). Создаёт ярлык в меню «Пуск». |
| `MayerSttly-0.22-portable-x64.zip` | Portable-версия. Распакуй куда угодно, запусти `Start-Portable.cmd`. |

> ⚠️ **SmartScreen**: установщик не подписан цифровой подписью, поэтому Windows может показать предупреждение. Нажми **More info → Run anyway**.

### Требования

- Windows 10 / 11, x64
- ~500 МБ свободного места
- VC++ Redistributable x64 (обычно уже установлен)

Подробности, troubleshooting и удаление — в [INSTALL.md](INSTALL.md).

---

## 🔧 Сборка из исходников

```powershell
# 1. Установить Rust (rustup), CMake, Ninja, Visual Studio Build Tools (workload C++)
# 2. Установить Inno Setup 6 (для installer)
winget install Rustlang.Rustup
winget install Kitware.CMake
winget install Ninja-build.Ninja
winget install JRSoftware.InnoSetup

# 3. Собрать
git clone https://github.com/GOROMAJI/mayersttly.git
cd mayersttly
.\build.ps1
