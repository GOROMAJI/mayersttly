# Инвентаризация validation

«Ранее» означает, что исходный номер задачи не подтверждён. Номера через / показывают связь с проверяемой функцией. Готовность означает наличие сценария или вспомогательного файла. Исполнение в Windows ещё не проверено. Скрипты подготовки релизов в раунд не входят.

| Скрипт | Задача | Назначение | Этап 2 | Синтаксис | Windows |
|---|---|---|---|---|---|
| `Capture-OwnWindow.ps1` | ранее | Утилиты Windows для окон и тестового runtime | Вспомогательные | Нет PowerShell | Отдельно |
| `Capture-TestWindow.ps1` | ранее | Утилиты Windows для окон и тестового runtime | Вспомогательные | Нет PowerShell | Отдельно |
| `Inspect-DesignUI.ps1` | ранее | Утилиты Windows для окон и тестового runtime | Вспомогательные | Нет PowerShell | Отдельно |
| `Inspect-OwnedWindows.ps1` | ранее | Утилиты Windows для окон и тестового runtime | Вспомогательные | Нет PowerShell | Отдельно |
| `Stage2-Menu.ps1` | 16 | Управление меню принадлежащего тесту процесса | A, C, D | Нет PowerShell | Для прогона |
| `Toggle-TestRuntimeAcl.ps1` | ранее | Утилиты Windows для окон и тестового runtime | Вспомогательные | Нет PowerShell | Отдельно |
| `baseline_support.py` | ранее | Сравнение производительности и агрегирование | Косвенно | py_compile OK | Отдельно |
| `collect_diagnostics.py` | 0 | Сборщик этапа 1 и его тесты | Измерения и trace | py_compile OK | Отдельно |
| `dashboard_check.py` | ранее | Виджеты, видео, домашняя страница и персонализация | E косвенно | py_compile OK | Отдельно |
| `dashboard_video_check.py` | ранее | Виджеты, видео, домашняя страница и персонализация | E косвенно | py_compile OK | Отдельно |
| `design_boundaries.py` | ранее | Оформление и граничные размеры интерфейса | Нет | py_compile OK | Отдельно |
| `design_check.py` | ранее | Оформление и граничные размеры интерфейса | Нет | py_compile OK | Отдельно |
| `design_home_benchmark.py` | ранее | Сравнение производительности и агрегирование | Косвенно | py_compile OK | Отдельно |
| `design_home_comparison.py` | ранее | Сравнение производительности и агрегирование | Косвенно | py_compile OK | Отдельно |
| `design_loaded_benchmark.py` | ранее | Сравнение производительности и агрегирование | Косвенно | py_compile OK | Отдельно |
| `design_loaded_comparison.py` | ранее | Сравнение производительности и агрегирование | Косвенно | py_compile OK | Отдельно |
| `desktop_guard.py` | ранее | Управление браузером, локальные страницы, разрешения, контроль рабочего стола | Общая инфраструктура | py_compile OK | Отдельно |
| `endurance_check.py` | ранее | Длительная работа, перезапуск, закрытие вкладок | A–B косвенно | py_compile OK | Отдельно |
| `evolution_check.py` | ранее | Оформление и граничные размеры интерфейса | Нет | py_compile OK | Отдельно |
| `evolution_music_check.py` | ранее | Воспроизведение медиа | C косвенно | py_compile OK | Отдельно |
| `evolution_performance.py` | ранее | Сравнение производительности и агрегирование | Косвенно | py_compile OK | Отдельно |
| `finalize_design_release.py` | ранее | Подготовка и проверка пакетов | Нет | py_compile OK | Отдельно |
| `finalize_privacy_release.py` | ранее | Подготовка и проверка пакетов | Нет | py_compile OK | Отдельно |
| `finalize_stage6.py` | ранее | Подготовка и проверка пакетов | Нет | py_compile OK | Отдельно |
| `finalize_vault_release.py` | ранее | Подготовка и проверка пакетов | Нет | py_compile OK | Отдельно |
| `fixtures/polish-check.js` | ранее | Вспомогательные JS-фикстуры | Нет | node --check OK | Отдельно |
| `fixtures/sw.js` | ранее | Вспомогательные JS-фикстуры | Нет | node --check OK | Отдельно |
| `graphics_check.py` | ранее | Графика, анимация и фоновые сцены | Нет | py_compile OK | Отдельно |
| `home_navigation_check.py` | ранее | Виджеты, видео, домашняя страница и персонализация | E косвенно | py_compile OK | Отдельно |
| `library_check.py` | ранее | История, закладки и загрузки | F частично | py_compile OK | Отдельно |
| `living_check.py` | ранее | Графика, анимация и фоновые сцены | Нет | py_compile OK | Отдельно |
| `motion_check.py` | ранее | Графика, анимация и фоновые сцены | Нет | py_compile OK | Отдельно |
| `music_check.py` | ранее | Воспроизведение медиа | C косвенно | py_compile OK | Отдельно |
| `packaging_check.py` | ранее | Подготовка и проверка пакетов | Нет | py_compile OK | Отдельно |
| `paused_scene_check.py` | ранее | Графика, анимация и фоновые сцены | Нет | py_compile OK | Отдельно |
| `performance_check.py` | ранее | Управление браузером, локальные страницы, разрешения, контроль рабочего стола | Общая инфраструктура | py_compile OK | Отдельно |
| `personalization_check.py` | ранее | Виджеты, видео, домашняя страница и персонализация | E косвенно | py_compile OK | Отдельно |
| `photo_import.test.cjs` | 14 | Автономные тесты алгоритма импорта | E дополнительно | node --check OK | Отдельно |
| `photo_peak.py` | 14 / 16 | Пик renderer при импорте 24 Мп и сценарий GIF | E | py_compile OK | Отдельно |
| `photos_50mb_check.py` | 14 / 16 | Пик renderer при импорте 24 Мп и сценарий GIF | E | py_compile OK | Для прогона |
| `photos_drag_check.py` | 14 | Фото, GIF и перетаскивание вкладок | E дополнительно | py_compile OK | Отдельно |
| `polish_check.py` | ранее | Оформление и граничные размеры интерфейса | Нет | py_compile OK | Отдельно |
| `polish_home_headless.py` | ранее | Оформление и граничные размеры интерфейса | Нет | py_compile OK | Отдельно |
| `privacy_check.py` | ранее | Приватность и её интерфейс, память | Нет | py_compile OK | Отдельно |
| `privacy_design_check.py` | ранее | Приватность и её интерфейс, память | Нет | py_compile OK | Отдельно |
| `privacy_memory_check.py` | ранее | Приватность и её интерфейс, память | Нет | py_compile OK | Отдельно |
| `privacy_permission_check.py` | ранее | Разрешения | C косвенно | py_compile OK | Отдельно |
| `probes_source.py` | ранее | Сайты, проверки браузера и ранних этапов | Нет | py_compile OK | Отдельно |
| `public_sites_check.py` | ранее | Сайты, проверки браузера и ранних этапов | Нет | py_compile OK | Отдельно |
| `record_dashboard_tour.py` | ранее | Прежние отчёты, запуск и запись тура | Нет | py_compile OK | Отдельно |
| `report.py` | ранее | Прежние отчёты, запуск и запись тура | Нет | py_compile OK | Отдельно |
| `restart_check.py` | ранее | Длительная работа, перезапуск, закрытие вкладок | A–B косвенно | py_compile OK | Отдельно |
| `run.py` | ранее | Прежние отчёты, запуск и запись тура | Нет | py_compile OK | Отдельно |
| `scene_endurance_check.py` | ранее | Графика, анимация и фоновые сцены | Нет | py_compile OK | Отдельно |
| `security_check.py` | ранее | Сайты, проверки браузера и ранних этапов | Нет | py_compile OK | Отдельно |
| `site_check.py` | ранее | Управление браузером, локальные страницы, разрешения, контроль рабочего стола | Общая инфраструктура | py_compile OK | Отдельно |
| `stability_check.py` | ранее | Длительная работа, перезапуск, закрытие вкладок | A–B косвенно | py_compile OK | Отдельно |
| `stage2_auto.py` | 16 / 13 | Давление и автоматическая выгрузка | B | py_compile OK | Для прогона |
| `stage2_common.py` | 16 | Оркестрация, профили, сводка и автономные тесты | A–F | py_compile OK | Для прогона |
| `stage2_library.py` | 16 / 15 | Синтетическая библиотека и время старта | F | py_compile OK | Для прогона |
| `stage2_manual.py` | 16 / 10 | Ручная выгрузка 18 из 24 | A | py_compile OK | Для прогона |
| `stage2_photo.py` | 14 / 16 | Пик renderer при импорте 24 Мп и сценарий GIF | E | py_compile OK | Для прогона |
| `stage2_protection.py` | 16 / 12 | Форма и тестовый микрофон | C | py_compile OK | Для прогона |
| `stage2_scroll.py` | 16 / 11 | Восстановление позиции | D | py_compile OK | Для прогона |
| `stage6_check.py` | ранее | Сайты, проверки браузера и ранних этапов | Нет | py_compile OK | Отдельно |
| `summarize_performance.py` | ранее | Сравнение производительности и агрегирование | Косвенно | py_compile OK | Отдельно |
| `tab_close_check.py` | ранее | Длительная работа, перезапуск, закрытие вкладок | A–B косвенно | py_compile OK | Отдельно |
| `terminal_check.py` | ранее | Сайты, проверки браузера и ранних этапов | Нет | py_compile OK | Отдельно |
| `test_collect_diagnostics.py` | 0 | Сборщик этапа 1 и его тесты | Измерения и trace | py_compile OK | Отдельно |
| `test_stage2.py` | 16 | Оркестрация, профили, сводка и автономные тесты | A–F | py_compile OK | Отдельно |
| `vault_check.py` | ранее | Хранилище, интерфейс, память и приватность | Нет | py_compile OK | Отдельно |
| `vault_design_check.py` | ранее | Хранилище, интерфейс, память и приватность | Нет | py_compile OK | Отдельно |
| `vault_memory_check.py` | ранее | Хранилище, интерфейс, память и приватность | Нет | py_compile OK | Отдельно |
| `vault_privacy_check.py` | ранее | Хранилище, интерфейс, память и приватность | Нет | py_compile OK | Отдельно |
| `verify_stage2.py` | 16 | Оркестрация, профили, сводка и автономные тесты | A–F | py_compile OK | Для прогона |
| `youtube_check.py` | ранее | Воспроизведение медиа | C косвенно | py_compile OK | Отдельно |
