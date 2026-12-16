# Mayersttly 0.12.0 — живые пиксельные сцены

Версия активирована. Профиль резервирован при переходе с 0.11.0; запись — reports/living-0.12.0/activation.json. DLL и движок не менялись.

## Что изменилось

Костёр: оба маскота получили по четыре настоящих кадра. У девушки меняются дыхание, положение головы/руки и прикрываются глаза; у парня двигаются голова, корпус и руки. Это короткие циклы спокойного ожидания, не видео и не новая анимация ходьбы. Добавлены искры, ступенчатое мерцание света и движущаяся пиксельная дымка.

В небе случайно выбираются строка кода, свободное место и пауза до следующего появления (1.6–4.2 секунды). Строка появляется, некоторое время остаётся и исчезает за 7.5 секунды. Не более четырёх строк одновременно, после окончания узел удаляется. Текст — заранее заданные строки, он не исполняется.

Ночная улица: два слоя пиксельного дождя с разной скоростью, брызги на дороге и дымка. Вместо маленькой условной маски — детальный верх тела нашего маскота с четырёхкадровым движением головы, обрезанный по реальному окну дома. Фигура проявляется перед вспышкой, ярко видна при молнии и исчезает после неё.

Все эффекты отключаются флажком «Анимация», поддерживают prefers-reduced-motion. Скрытая вкладка приостанавливает CSS-анимации и удаляет таймер случайных строк; при возвращении планировщик возобновляется. Сцена «Терминал» остаётся вариантом без живого окружения. Архитектура дома и основная картинка леса служат статической основой, движение создают слои и спрайты.

## Графика и промпты

Встроенный image_gen, навык imagegen. Новые листы кадров сохранены в assets/mascot-her-idle.png и assets/mascot-him-idle.png, скопированы в runtime-0.12.0/assets/. Исходные mascot-her.png и mascot-him.png использовались как референсы идентичности и стиля и сохранены. Сгенерированные PNG с прозрачностью, четыре кадра в ряд; воспроизведение — CSS steps. Дождь, брызги и дымка заданы локальными SVG. Внешних запросов, canvas и видеодекодирования для эффектов нет.

Промпт девушки:

Create an animation SPRITE SHEET, transparent background, exactly FOUR equal-width cells in ONE horizontal row, no margins between cells. Each cell contains the SAME entire seated gothic girl from the reference, matching her identity, black bob haircut with red bandana, black top, tattoos, dark trousers and combat boots, same detailed pixel-art shading palette and same sitting pose. Four successive idle animation frames: 1 neutral looking toward fire to her right; 2 gently inhale chest rises and head inclines slightly; 3 blink closed eyelids, right hand subtly adjusts resting on knee; 4 eyes open, return towards neutral. Genuine local body/face motion with anchored legs and same position/scale across all four frames, seamless idle loop. Pixel art, crisp square clusters, not smooth illustration. Preserve full body boots, bandana and tattoos. Each quarter has identical framing. No campfire or scenery or floor, no shadows outside silhouette, no text, no labels, no borders. Wide landscape sheet aspect about 3.5:1. Input is character identity and pixel style reference, NOT a scene background.

Промпт парня:

Create an animation SPRITE SHEET, transparent background, exactly FOUR equal-width cells in ONE horizontal row, no margins between cells. Each cell contains the SAME entire seated masked male from the reference, matching white expressionless detailed mask, dark messy hair, black leather jacket, dark trousers and combat boots, white bandages on hands with small dark crimson marks. Same detailed pixel-art palette and same crouched/seated pose. Four successive idle animation frames: 1 neutral head turned a little left toward campfire; 2 gently inhale chest rises, left forearm moves subtly; 3 head slowly tilts down a few pixels and fingers adjust on knee; 4 return towards neutral. Genuine local head/hand/torso motion, anchored boots and same position/scale across all four frames, seamless idle loop. Pixel art crisp square clusters, not smooth illustration. Preserve full body boots, mask and jacket. Each quarter has identical framing. No campfire or scenery or floor, no shadow outside silhouette, no text/labels/borders. Wide landscape sheet aspect about 3.5:1. Input is character identity and pixel style reference, NOT a scene background.

## Проверка

26 проверок CEF на отдельном тестовом профиле: состояния и поиск, сохранение выбора, размеры 480/800/1280 px, смена кадров обоих персонажей, реальное перемещение дождя, синхронность маски и молнии, остановка посреди вспышки, ограничение/истечение случайных строк, остановка таймера в скрытой вкладке и возобновление после возврата, статичный режим и reduced-motion. Снимки реальной страницы просмотрены; они находятся в reports/living-0.12.0/. Native settings использованы для реального скрытия страницы. Проверки предыдущего функционального этапа целиком не повторялись — DLL не менялась.

Короткая диагностика дерева процессов: один трёхсекундный замер на сцену с автоматизацией и тёплым кешем. Это не сравнение скорости версий или длительный тест утечек. Working set повторно учитывает общие страницы; CPU 100% — одно логическое ядро. Живые сцены потребляют больше ресурсов, их можно отключить.

| Сцена | Working set, MiB | Private commit, MiB | CPU, % одного ядра |
|---|---:|---:|---:|
| terminal | 431.59 | 395.11 | 5.11 |
| camp | 463.62 | 367.23 | 14.8 |
| street | 468.53 | 367.09 | 11.74 |
