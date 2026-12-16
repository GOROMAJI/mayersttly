"""Combine completed campaigns using the same fixture and runtime."""
import argparse,hashlib,json,statistics
from pathlib import Path
def main():
    p=argparse.ArgumentParser();p.add_argument('--sources',type=Path,nargs='+',required=True);p.add_argument('--app',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    runs=[];fixture=None;environment=None;foreground=None
    for source in a.sources:
        data=json.loads((source/'results.json').read_text());assert data.get('passed') is True
        if fixture is not None:assert fixture==data['fixture_sha256'] and environment==data['environment'] and foreground==data.get('controlled_foreground',False)
        fixture=data['fixture_sha256'];environment=data['environment'];foreground=data.get('controlled_foreground',False)
        for r in data['runs']:
            assert r['passed'] and len(r['visibility_to_raf_ms'])==10
            v=r['local_video'];assert v['quality_after']['visible']=='visible' and not v['quality_after']['paused'] and v['quality_after']['frames']-v['quality_before']['frames']>30
            runs.append(dict(r,source=source.name,source_repeat=r['repeat'],repeat=len(runs)+1))
    median=lambda xs:round(statistics.median(xs),2)
    scenarios=['1_tab','10_tabs','30_tabs','after_close_29','restored_30_lazy']
    summary={k:{m:median([r['memory'][k][m]for r in runs])for m in ['working_set_mib','private_commit_mib','cpu_one_core_percent','processes']}for k in scenarios}
    switches=[v for r in runs for v in r['visibility_to_raf_ms']]
    record={'passed':True,'repeats':len(runs),'fixture_sha256':fixture,'velocity_dll_sha256':hashlib.sha256(a.app.with_name('velocity_cef.dll').read_bytes()).hexdigest(),'environment':environment,'median_memory':summary,'startup_automation_ready_ms':median([r['startup_automation_ready_ms']for r in runs]),'switch_proxy_median_ms':median(switches),'switch_proxy_max_ms':max(switches),'runs':runs}
    record['controlled_foreground']=foreground
    output=a.output;output.mkdir(parents=True,exist_ok=False);(output/'summary.json').write_text(json.dumps(record,indent=2),encoding='utf-8')
    labels=['1 загруженная вкладка','10 загруженных','30 загруженных','После закрытия 29','Сессия 30, загружена 1']
    lines=['# Производительность Velocity 0.6.0','','Медианы '+str(len(runs))+' полных прогонов одной DLL. Windows 10 Pro 19045, Intel Xeon E5-2670 v3, 24 логических CPU, '+str(environment['ram_mib'])+' MiB RAM. Свежий профиль для каждого прогона, кеш ОС прогрет. Сайты локальные: 500 DOM-карточек и явный буфер 4 MiB на вкладку. Размер содержимого 1280×720.','','| Сценарий | Сумма working set, MiB | Private commit, MiB | CPU, % одного ядра | Процессы |','|---|---:|---:|---:|---:|']
    if foreground:
        lines[2]+=' Для воспроизводимости foreground-сценария только в тестовом запуске отключён CalculateNativeWinOcclusion: перекрытие окна инструментами не останавливает rAF/video. Sandbox включён; фоновые вкладки остаются скрытыми. В обычной сборке этот параметр не задаётся. Поэтому эти числа нельзя выдавать за замер поведения полностью перекрытого окна с настройками по умолчанию.'
    lines[2]+=' На первой вкладке до замера выполнены пять проходов принудительной layout; на остальных загружается базовая страница без этих проходов. Поэтому первая и оставшаяся после закрытия вкладки имеют разную историю нагрузки.'
    for label,k in zip(labels,scenarios):
        s=summary[k];lines.append(f"| {label} | {s['working_set_mib']} | {s['private_commit_mib']} | {s['cpu_one_core_percent']} | {s['processes']} |")
    reduction=100*(1-summary['restored_30_lazy']['private_commit_mib']/summary['30_tabs']['private_commit_mib'])
    lines+=['',f"Готовность автоматизации при запуске: {record['startup_automation_ready_ms']} ms (медиана). Это ожидание CDP, контрольного файла, фокуса и страницы, не первый нарисованный кадр и не холодный запуск ОС.",'',f"Переключение: {record['switch_proxy_median_ms']} ms медиана, {record['switch_proxy_max_ms']} ms максимум по {len(switches)} измерениям от входа в activate до visibilitychange+rAF. Это прокси планирования кадра, не время до изображения на мониторе. Вкладки создавались и выбирались командами собственной оболочки.",'',f'Отложенное восстановление использует на {reduction:.1f}% меньше private commit, чем 30 уже загруженных вкладок в этом сценарии. Во всех прогонах восстановлены 30 записей, создан один BrowserView/одна page target, cookies и localStorage сохранены.','', '## Локальное видео','', '| Прогон | Кадры за выборку | Потерянные кадры | Длительность, с | CPU, % одного ядра |','|---|---:|---:|---:|---:|']
    for i,r in enumerate(runs,1):
        v=r['local_video'];before=v['quality_before'];after=v['quality_after'];lines.append(f"| {i} | {after['frames']-before['frames']} | {after['dropped']-before['dropped']} | {v['sample_seconds']} | {v['metrics']['cpu_one_core_percent']} |")
    lines+=['','Источник — зацикленный VP8 WebM из canvas 1920×1080, номинально 30 fps. Запись и кодирование завершены до замера; измеряется последующее воспроизведение. Файл короткий и синтетический: это не YouTube, DRM, проверка аппаратного декодера или длительная проверка стабильности.','','## Как читать результаты','','Working set суммируется по всему дереву процессов и повторно считает общие страницы. Private commit — отдельная метрика, а не физическая RAM. CPU 100% означает одно логическое ядро; нулевой короткий замер не означает полного отсутствия фоновой работы. Выборки памяти/CPU идут около 3 секунд после 5 секунд успокоения (после закрытия — 3 секунды), видео — около 5 секунд. Тестовый опрос состояния каждые 500 ms добавляет накладные расходы. Значение 119 MB из прежнего ручного теста напрямую несопоставимо с этим деревом процессов и нагрузкой.','','## Решение','','Можно продолжать разработку на CEF: восстановление экономит ресурсы, закрытые вкладки освобождаются, локальный сценарий и видео проходят. Максимальная скорость относительно других браузеров не доказана: сравнения на одинаковых профилях, сайтах и оборудовании ещё нет. 30 загруженных вкладок всё ещё требуют заметной памяти. Автоматическую заморозку/выгрузку не включаем без отдельной политики сохранения форм, загрузок, аудио и звонков. Следующий шаг оптимизации — воспроизводимая нагрузка на реальных сайтах и сравнение с Chrome/Edge.','','Неуспешные исследовательские запуски сохранены отдельно и не входят в эти медианы. Итоговые данные и SHA-256 DLL: `reports/performance-summary/summary.json`.']
    (output.parent.parent/'PERFORMANCE-RESULTS.md').write_text('\n'.join(lines)+'\n',encoding='utf-8');print(json.dumps({k:v for k,v in record.items()if k!='runs'},indent=2))
if __name__=='__main__':main()
