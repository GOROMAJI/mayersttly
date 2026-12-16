# Mayersttly 0.11.0 — пиксельная главная

Обновлена главная страница. Движок и нативные панели используют проверенную DLL версии 0.10.0; это выпуск оформления, а не новый этап безопасности или релиз 1.0.

## Использование

На главной справа сверху: «Сцена» и «Анимация». Терминал — статичный фон без персонажей; у костра — пиксельный лес, сидящие существующие маскоты, четырёхкадровый огонь и появляющиеся строки кода; ночная улица — пиксельный дом, редкие вспышки и белая маска в окне. Статичный режим останавливает движение и скрывает вспышки/маску. Также учитывается prefers-reduced-motion. Скрытая вкладка приостанавливает анимации и таймер названия.

Название перепечатывается в вариантах Mayersttly, mayersttly_, ./mayersttly, MAYERSTTLY. Слэш — курсор; короткое приветствие с вращением слэша длится 650 мс и не блокирует ввод. Это оформление готовой страницы, не индикатор загрузки движка. Приветствие ограничено sessionStorage вкладки, а не глобально всем запуском браузера.

Выбор сцены и анимации хранится в localStorage главной страницы в профиле устройства. Основной системный шрифт главной заменён стеком Cascadia Code / Cascadia Mono / Consolas / monospace; собственный файл шрифта не поставляется. Иконки поиска, перехода и быстрых ссылок созданы как локальные SVG. Нативные иконки адресной строки и панелей этим выпуском не перерисованы.

## Графика

background-camp-pixel.png и background-street-pixel.png созданы встроенным image_gen по навыку imagegen. Обе картинки находятся в assets/ и пакете runtime. Существующие mascot-her.png и mascot-him.png использовались как референсы стиля; сами персонажи сохранены отдельными слоями. fire-pixel.svg — четыре вручную заданных пиксельных кадра; mask-pixel.svg — отдельная пиксельная маска. Анимации выполнены steps, без видео, canvas и внешних запросов. Это анимация слоёв окружения: персонажи не имеют новых кадров движений тела.

Промпт леса: detailed retro pixel-art browser wallpaper, 16:9, charcoal/plum limited palette, crisp square pixel clusters and dithering matching supplied mascot references; secluded midnight pine forest clearing, mountains, small upper-right crescent moon, textured earth, stones and logs at bottom; calm dark central upper 65% for UI; no characters, no fire, no text/UI, no smooth vectors or blur. Characters and animated fire are separate layers.

Промпт улицы: detailed retro pixel-art browser wallpaper, 16:9, same reference style and charcoal/plum palette; quiet spooky residential street at night, detailed old two-story wooden house lower right with clearly visible dark upper-story front window, porch, steps, bushes, telephone poles, wet pixel-reflection road, moon and storm clouds; calm central upper 65% for UI; no characters/mask, no painted lightning, no text/UI, no smooth vectors or blur. Mask and lightning are separate animated layers.

## Проверка

Пройдено 18 проверок на изолированном профиле CEF: обе поисковые системы, сохранение выбора после перезагрузки, отключение движения, reduced-motion, отсутствие горизонтального переполнения при 480/800/1280 px, пиксельные фоны, steps огня и синхронность маски/вспышки. Снимки реальной страницы: reports/terminal-0.11.0/. Визуально просмотрены костёр и дом с маской. Тесты предыдущего функционального этапа целиком не повторялись: DLL не менялась.

Одиночные трёхсекундные замеры дерева процессов ниже служат диагностикой, не доказательством скорости или отсутствия утечек. Автоматизация и тёплый кеш влияют на результат. Working set суммирует общие страницы повторно.

| Сцена | Working set, MiB | Private commit, MiB | CPU, % одного ядра |
|---|---:|---:|---:|
| terminal | 388.82 | 311.73 | 1.53 |
| camp | 387.41 | 277.69 | 0.0 |
| street | 398.07 | 280.87 | 30.5 |

Версия 0.11.0 активирована. Резервная копия профиля и переход с 0.10.0 записаны в reports/terminal-0.11.0/activation.json. Дополнительно проверено отключение маски непосредственно во время вспышки.
