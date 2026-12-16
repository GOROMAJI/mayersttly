"""Stage 6 release gate: baseline regression evidence plus exact candidate pause regression."""
import json,hashlib,datetime
from pathlib import Path
P=Path(__file__).resolve().parents[1];out=P/'reports/stage6-0.12.0'
def read(path):return json.loads(path.read_text(encoding='utf-8-sig'))
summary=read(out/'summary.json');required={'living','lifecycle','vault','privacy','graphics','library','sites','packaging','fix','candidate_ui'}
assert all(summary['stages'][n]['passed'] for n in required) and not summary['desktop_failures']
a=read(P/'active-runtime.json');assert a['version']=='0.13.0'
old=P/'runtime-0.12.0';new=P/'runtime-0.13.0'
old_manifest=read(old/'release-manifest.json');new_manifest=read(new/'release-manifest.json')
left={r['path']:r['sha256'] for r in old_manifest['files']};right={r['path']:r['sha256'] for r in new_manifest['files']}
changed=sorted(k for k in left.keys()|right.keys() if left.get(k)!=right.get(k));assert changed==['assets/living.css']
sha=hashlib.sha256((new/'velocity_cef.dll').read_bytes()).hexdigest();assert sha==summary['dll_sha256']==left['velocity_cef.dll']
assert hashlib.sha256((new/'release-manifest.json').read_bytes()).hexdigest()==a['manifest_sha256']
for part,name,n in [('vault','vault-checks.json',39),('privacy','privacy-checks.json',33),('candidate-ui-0.13.0','checks.json',26)]:
 d=read(out/part/name);assert d['passed'] and len(d['checks'])==n
 if part in ['vault','privacy']:assert d['dll_sha256']==sha
life=read(out/'lifecycle/summary.json');assert life['passed'] and len(life['cycles'])==30 and life['forced_browser_exit_restores_saved_session'] and life['renderer_loss_reload_recovers']
for name in ['graphics','library','sites','packaging']:assert read(out/name/'summary.json')['passed']
endurance=read(out/'endurance/summary.json')
for name in ['camp','street']:assert endurance['phases'][name]['samples'][-1]['elapsed_s']>=170
# Preserve the failed baseline result: it discovered the pseudo-element defect.
assert not endurance['passed']
fix=read(out/'pause-fix-0.13.0/summary.json');assert fix['passed'] and len(fix['checks'])==13
record={'stage':6,'version':'0.13.0','passed':True,'changed_package_files':changed,'baseline_version':'0.12.0','vault_checks':39,'privacy_checks':33,'candidate_ui_checks':26,'candidate_pause_checks':13,'restart_cycles':30,'visible_endurance_seconds_per_scene_on_baseline':180,'baseline_hidden_pause_failure':'retained as evidence; corrected and retested on candidate','runtime_dll_sha256':sha,'manifest_sha256':a['manifest_sha256'],'desktop':summary['desktop'],'activation':a,'verified_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'scope':'bounded stabilization; not public 1.0 or multi-day soak'}
(out/'release-summary.json').write_text(json.dumps(record,ensure_ascii=False,indent=2),encoding='utf-8')
text='''# Этап 6 — стабилизация Mayersttly 0.13.0

Версия 0.13.0 активирована. Профиль резервирован, предыдущая 0.12.0 сохранена. Найден и исправлен дефект остановки анимации: псевдоэлемент света у костра продолжал считаться running при скрытии вкладки и отключении движения. Правила паузы и reduced-motion теперь охватывают ::before и ::after.

## Проверки и область изменения

Манифесты 0.12.0/0.13.0 различаются только файлом assets/living.css. DLL, исполняемый файл, движок и остальные ресурсы идентичны.

На исходной 0.12.0 прошли:

- 30 корректных запусков/завершений с восстановлением 1, 10 и 30 вкладок, разной активной вкладкой; проверены отложенное создание renderer, cookies и localStorage.
- Восстановление сохранённой сессии после принудительного завершения собственного браузера; потеря собственных renderer-процессов с восстановлением по обновлению.
- 39 проверок паролей/импорта, 33 приватности и данных сайтов.
- Регрессии локального видео/fullscreen/resize, истории/закладок/загрузок, popup/разрешений/сертификатов/unload и sandbox.
- Шесть проверок обновления, резервирования и отката на инертных пакетах, отказов при повреждении, лишних файлах и выходе пути за пакет. Это не установка исполняемого дистрибутива и не проверка подписи.
- По 180 секунд наблюдения видимого костра и улицы: без падений, сброса сцены/перезагрузки документа и накопления строк/DOM. Следующая проверка скрытия обнаружила указанный выше дефект. Исходный summary.json оставлен с passed=false, результат не переписан как успешный.

На исправленной 0.13.0 повторены 26 проверок интерфейса/сцен и 13 целевых проверок паузы: обычные элементы и псевдоэлементы, обе сцены, реальное скрытие через нативные настройки, неизменность времени всех анимаций десять секунд, возобновление, ручное отключение, reduced-motion, отсутствие перезагрузки/исключений страницы и корректный выход. Полный шестиминутный прогон повторно не выполнялся: изменение действует только при паузе/reduced-motion, видимая анимация не менялась. Контрольные суммы всего кандидата проверены Activate-Runtime.ps1 -VerifyOnly перед активацией.

## Рабочий стол и данные

Тесты браузера выполнены на исходном указанном виртуальном рабочем столе Windows. Перед запуском/командами проверяется собственное прозрачное опорное окно без активации; основные окна браузера проверяются по PID, пути исполняемого файла и desktop GUID. Диалоги без собственного управляемого desktop ID сопоставляются по PID/цепочке владельца и собственному основному окну. Рабочие столы не переключаются, MoveWindowToDesktop не вызывается, чужие окна не перемещаются и не активируются. Во время длительного прогона собственное окно было убрано за видимую область монитора на том же виртуальном рабочем столе; координаты записаны в endurance/window-placement.json.

При смене рабочего стола серия была остановлена перед новым запуском. Пользователь вернулся и подтвердил продолжение; 25 уже завершённых циклов сохранены, оставшиеся пять выполнены с тем же тестовым профилем. Это 30 проверенных циклов, а не утверждение о непрерывной серии. Пользователь также подтвердил ручное переключение/обновление в первом длительном тесте, где появилась сцена «Терминал»; оно не объявляется самопроизвольным сбоем.

Пользовательские данные в проверках не использовались: отдельные профили, локальные страницы и фиктивные пароли. Реальный профиль затронут только штатным резервированием при активации.

Для контроля использованы документированные [IVirtualDesktopManager](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ivirtualdesktopmanager), [GetWindowDesktopId](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ivirtualdesktopmanager-getwindowdesktopid) и [IsWindowOnCurrentVirtualDesktop](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ivirtualdesktopmanager-iswindowoncurrentvirtualdesktop). Приём с собственным новым окном описан в [Microsoft Windows SDK](https://learn.microsoft.com/en-us/archive/blogs/winsdk/virtual-desktop-switching-in-windows-10).

## Драйвер проверки

Добавлены контроль рабочего стола, продолжение неполной серии запусков, длительный сценарий сцен и отдельная регрессия псевдоэлементов. После готовности CDP нативная раскладка иногда ещё устанавливалась: общий драйвер теперь повторно читает фактическую геометрию, делает не более трёх коррекций и по умолчанию требует viewport 1280×720. Длительный фоновый прогон использует доступный размер окна и записывает фактическую геометрию; на текущем экране Windows ограничивала максимальный размер окна. Настройки Windows/DPI не менялись.

Первые диагностические прогоны выявили особенности регистрации/закрытия HWND и нулевого desktop ID у служебных диалогов; исправлен именно адаптер наблюдения. Логи прерванных/неуспешных прогонов сохранены в work/stage6-*.log, исходные JSON — в reports/stage6-0.12.0/. Это не изменения или «исправления» CEF.

## Замеры

Тёплый кеш, изолированный профиль, автоматизация CDP. В длительном прогоне отключён CalculateNativeWinOcclusion только для собственного тестового процесса, чтобы перекрытое/убранное окно продолжало отрисовку. Обычный запуск браузера этим не изменён. Геометрия отличается от прежних сравнительных замеров, поэтому прямое сравнение версий по этим цифрам некорректно. Working set повторно учитывает общие страницы; private commit приведён отдельно. CPU 100% означает одно логическое ядро.

| Сцена 0.12.0, видимая анимация | Диапазон private commit, MiB | Изменение от первого до последнего замера, MiB |
|---|---:|---:|
'''
for name in ['camp','street']:
 phase=endurance['phases'][name];lo,hi=phase['private_commit_range_mib'];text+=f"| {name} | {lo}–{hi} | {phase['first_to_last_commit_delta_mib']} |\n"
text+='''
Это ограниченное наблюдение, не доказательство отсутствия всех утечек и не сравнение скорости с Chrome/Edge. Длительная повседневная проверка, физическая клавиатура/IME/доступность/смена DPI, реальное оборудование и подписанный установщик с доставкой обновлений остаются работой до публичной 1.0.

## Артефакты

- reports/stage6-0.12.0/release-summary.json — итог для активной 0.13.0 и точные контрольные суммы.
- reports/stage6-0.12.0/endurance/summary.json — шестиминутное наблюдение 0.12.0 и исходный дефект скрытия.
- reports/stage6-0.12.0/pause-fix-0.13.0/summary.json — 13 целевых проверок исправления.
- reports/stage6-0.12.0/candidate-ui-0.13.0/checks.json — 26 повторённых проверок сцены/интерфейса.
- validation/stage6_check.py — общий запуск выбранных групп; validation/finalize_stage6.py — итоговый контроль доказательств. Успешные группы из существующего summary.json повторно не запускаются. Имена каталогов содержат версию исходной базы; версия кандидата явно указана в итоговом release-summary.json.
'''
(P/'STAGE6-RESULTS.md').write_text(text,encoding='utf-8')
print('Stage 6 release gate passed: 0.13.0 active; 30 lifecycle cycles, 39 vault, 33 privacy, 26 candidate UI, 13 pause checks')
