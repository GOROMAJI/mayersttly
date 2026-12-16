import json,statistics
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def median(values):return round(statistics.median(values),1)
def main():
    data=json.loads((ROOT/'reports/migration-final/results.json').read_text(encoding='utf-8'))
    old=json.loads((ROOT.parent/'velocity-browser/reports/baseline-servo-final/results.json').read_text(encoding='utf-8'))
    runs=[r for r in data['runs'] if r.get('status')=='completed']
    servo=[r['controlled'] for r in old['runs'] if r.get('status')=='completed']
    def api_ok(r):return all(v.get('passed') is True or v.get('status')=='passed' for v in r['probes'].values()) and len(r['probes'])==6
    def sandbox_ok(r):
        renderers=[p for p in r['sandbox_before'] if p['kind']=='renderer']
        return bool(renderers) and all(not p['no_sandbox_switch'] and p['token'].get('restricted') and p['token'].get('integrity_rid',99999)<=4096 for p in renderers)
    gates={'three_runs_completed':len(runs)==3,'web_api_probes':len(runs)==3 and all(api_ok(r) for r in runs),'renderer_restricted_low_integrity':len(runs)==3 and all(sandbox_ok(r) for r in runs),'profile_survives_restart':all(data.get('persistence',{}).get(k) is True for k in ('local_storage','cookie')),'graceful_shutdown':len(runs)==3 and all(r.get('shutdown_graceful') for r in runs)}
    decision=all(gates.values())
    summary={'gates':gates,'continue_browser_development':decision,'release_ready':False}
    (ROOT/'reports/migration-final/decision.json').write_text(json.dumps(summary,ensure_ascii=False,indent=2),encoding='utf-8')
    lines=['# Перенос Velocity на Chromium / CEF — результаты', '',
    ('**Решение: можно продолжать разработку браузера на CEF.** Основные блокеры Servo в этой проверке не воспроизвелись. Это допуск к следующему этапу разработки, не готовность к публичному релизу.' if decision else '**Решение: есть незакрытые проверки.** Подробности ниже; результат пока не является допуском к следующему этапу.'),
    '', '## Что перенесено', '',
    '- Собрано Windows x64 приложение на Rust с CEF 158.0.7 / Chromium 158.0.8127.108.',
    '- Sandbox включён через CEF bootstrap; не применялись no-sandbox, single-process или отключение GPU.',
    '- Стартовая страница Google / Яндекс перенесена. CEF Chrome runtime предоставляет адресную строку, вкладки и навигацию; собственный интерфейс ещё предстоит сделать.',
    '- Постоянный локальный профиль app/profile/Default. Нет собственного сервера или аккаунта браузера. Парольная синхронизация не реализована.',
    '- Servo и исходные результаты сохранены отдельно; старая сборка не заменена.',
    '', '## Условия и ограничения сравнения', '',
    '- Тот же компьютер: Windows 10 Pro, Xeon E5-2670 v3, 24 потока, около 16 ГиБ RAM.',
    '- GUI, внутренний viewport 1280×720, отдельный профиль на каждый повтор. 500 DOM-карточек и заполненный массив 4 МиБ в каждой вкладке.',
    '- Три последовательные серии CEF. Память суммируется по дереву собственных процессов; работающий отдельно пользовательский Servo не включён.',
    '- Working set — сумма resident memory, с возможным повторным учётом общих страниц. Private commit — отдельная метрика, не физическая RAM.',
    '- Перед состоянием «1 вкладка» выполняются переходы и принудительный layout. Это не число памяти сразу после запуска и не сравнение с пользовательскими 119 МБ.',
    '- У Servo и CEF разные драйверы и архитектура изоляции. Время готовности через драйвер не равно времени первого кадра. Кеш ОС не очищался. Общая победа в скорости не установлена.',
    '', '## Память: медиана трёх повторений', '',
    '| Состояние | Servo working set, МиБ | CEF working set, МиБ | Servo private commit, МиБ | CEF private commit, МиБ |',
    '|---|---:|---:|---:|---:|']
    for key,label in [('1_tab','1 вкладка после нагрузки'),('10_tabs','10 вкладок'),('30_tabs','30 вкладок'),('after_close_29','После закрытия 29 вкладок')]:
        if runs:lines.append(f"| {label} | {median([r['memory'][key]['median_working_set_mib'] for r in servo])} | {median([r['controlled']['memory'][key]['median_working_set_mib'] for r in runs])} | {median([r['memory'][key]['median_private_commit_mib'] for r in servo])} | {median([r['controlled']['memory'][key]['median_private_commit_mib'] for r in runs])} |")
    if runs:
        layout_new=median([v for r in runs for v in r['controlled']['layout_forced_ms']]);layout_old=median([v for r in servo for v in r['layout_forced_ms']])
        lines+=['', '## Синтетическая отзывчивость', '',f"Принудительный layout (500 изменений ширины с синхронным чтением геометрии): Servo — {layout_old} мс, CEF — {layout_new} мс на проход, медиана 15 проходов у каждого. Это узкий стресс-тест движка, не результат всего браузера или реальных сайтов.",f"CEF: медиана старта до доступности локального документа через CDP — {median([r['details']['startup_automation_ready_ms'] for r in runs])} мс. Разницу с WebDriver Servo нельзя трактовать как чистую разницу запуска движков."]
    lines+=['','## Функциональные проверки', '', '| Проверка | Успешные повторы CEF |', '|---|---:|']
    for name in ['fetch','worker','indexeddb','serviceworker','offline_audio','webrtc_loopback']:
        passed=sum(r['probes'][name].get('passed') is True or r['probes'][name].get('status')=='passed' for r in runs)
        lines.append(f'| {name} | {passed}/3 |')
    lines+=['', 'IndexedDB проверяется записью и чтением; Service Worker — перехватом fetch; WebRTC — передачей сообщения через локальный DataChannel без внешнего STUN и без камеры/микрофона. Это не проверка реального видеозвонка. Worker и offline audio также проверяются операциями, а не только наличием API.', '', '## Изоляция Windows', '']
    for r in runs:
        renderers=[p for p in r['sandbox_before'] if p['kind']=='renderer']
        lines.append(f"- Повтор {r['repeat']}: renderer tokens — "+json.dumps([p['token'] for p in renderers],ensure_ascii=False)+'.')
    lines+=['', 'Состояние chrome://sandbox и скриншоты сохранены отдельно. Ограниченный токен с низким/недоверенным integrity level подтверждает наличие OS-ограничений renderer в этой сборке. При этом Network Service отмечен Not Sandboxed, NetworkServiceSandbox и RendererAppContainer выключены. Поэтому нельзя утверждать, что все процессы изолированы или что конфигурация равна защищённости Chrome. Проверка и усиление изоляции сетевого сервиса — отдельная задача перед публичным выпуском. Это не полноценный аудит всех границ безопасности, всех типов процессов или всех будущих интеграций.', '', '## Локальный профиль', '', 'Проверка после закрытия и нового запуска: '+json.dumps(data.get('persistence',{}),ensure_ascii=False)+'.','', '## Публичные сайты', '']
    for r in runs[:1]:
        for site in r.get('sites',[]):lines.append(f"- {site['site']}: {site.get('state',{}).get('title','нет состояния')}; навигация {site.get('navigation_status')}. Скриншот: {site.get('screenshot','не получен')}.")
    lines+=['', 'Это только публичные страницы без личных аккаунтов. CAPTCHA, страницы входа и сетевые ошибки не считаются успешной проверкой полного приложения. Не подтверждены авторизация Google/Яндекс, редактирование документов, реальное видео/аудио, DRM, камера/микрофон и видеоконференции. Наличие codec API не доказывает H.264/AAC/DRM; официальная CEF-сборка может отличаться от Chrome по медиакодекам.', '', '## Критерии решения', '']
    for name,value in gates.items():lines.append(f"- {name}: {'PASS' if value else 'FAIL'}.")
    lines+=['', '## Можно ли продолжать план', '',
    ('Да — можно переходить к собственной оболочке и управлению локальным профилем. Основание: повторяемый запуск, рабочие базовые веб-API, реальная изоляция renderer и сохранение данных после перезапуска.' if decision else 'Не все критерии пройдены; сначала закрыть отмеченные FAIL.'),
    '', 'Ближайшие задачи:', '',
    '1. Собственная адресная строка с единым выбором Google / Яндекс, обработкой URL и горячими клавишами.',
    '2. Вкладки и новая вкладка Velocity, восстановление сессии, история и закладки.',
    '3. Настройки локальных профилей, очистка данных и разрешения сайтов.',
    '4. Загрузки, поиск по странице и тесты реальных авторизованных приложений и медиасценариев.',
    '5. Производительность оптимизировать по зафиксированным сценариям; не отключать изоляцию ради памяти. До релиза нужны подписанные обновления, проверка лицензий и отдельные проверки безопасности.',
    '', '## Запуск и воспроизведение', '',
    '- Приложение: app/velocity_cef.exe; рядом должны оставаться все файлы runtime.',
    '- Исходники и сборка: README.md, Cargo.lock, examples/cefsimple/.',
    '- Проверки: validation/run.py; requirements.txt фиксирует зависимости тестов.',
    '- Сырые данные: reports/migration-final/results.json; итоговые критерии: decision.json.',
    '- Основа Rust bindings: https://github.com/tauri-apps/cef-rs/tree/da1a10e485f12e3dd8af978bdfdfe1af0f850057 .']
    (ROOT/'MIGRATION-RESULTS.md').write_text('\n'.join(lines)+'\n',encoding='utf-8');print(json.dumps(summary,ensure_ascii=False,indent=2))
if __name__=='__main__':main()

