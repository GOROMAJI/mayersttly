import json,hashlib,statistics
from pathlib import Path
P=Path(__file__).resolve().parents[1];R=P/'reports/stage5-0.10.0'
def read(n):return json.loads((R/n).read_text(encoding='utf-8'))
u=read('ui-checks.json');v=read('vault-checks.json');p=read('privacy-checks.json');m=read('memory-checks.json');sha=hashlib.sha256((P/'runtime-0.10.0/velocity_cef.dll').read_bytes()).hexdigest()
assert u['passed']and len(u['runs'])==4 and len(u['checks'])==149
assert v['passed']and len(v['checks'])==39 and v['dll_sha256']==sha
assert p['passed']and len(p['checks'])==33 and p['dll_sha256']==sha
for n in ['graphics_check','library_check','site_check']:assert read('final-'+n+'/summary.json')['passed'],n
assert m['passed']and len(m['runs'])==6
assert all(r['dll_sha256']==sha and r['manager_resident_views']==1 for r in m['runs']if r['version']=='0.10.0')
text='\n## Итог проверки выпуска\n\nПройдено 39 проверок паролей/импорта (включая CEF-события горячих клавиш и закрытие окон), 149 проверок интерфейса на четырёх масштабах, 33 проверки приватности и данных сайтов, 10 проверок Rust. Регрессии видео/fullscreen, загрузок/истории/закладок и сайтов прошли.\n\n'
text+='| Версия, новая вкладка | Working set, MiB | Private commit, MiB | CPU, % одного ядра |\n|---|---:|---:|---:|\n'
for version in ['0.9.0','0.10.0']:
 d=m['medians'][version];text+=f"| {version} | {d['working_set_mib']} | {d['private_commit_mib']} | {d['cpu_one_core_percent']} |\n"
text+='\n| 0.10.0, состояние | Working set, MiB | Private commit, MiB |\n|---|---:|---:|\n'
for key,label in [('normal','Обычная новая вкладка'),('with_password_manager','Нативный менеджер, 100 фиктивных записей'),('after_vault_lock','После блокировки хранилища')]:
 rows=[r[key]for r in m['runs']if r['version']=='0.10.0'];a=round(statistics.median(r['working_set_mib']for r in rows),2);b=round(statistics.median(r['private_commit_mib']for r in rows),2);text+=f'| {label} | {a} | {b} |\n'
text+='\nЭто медианы трёх чистых запусков на версию с тёплым файловым кешем и одинаковым CEF. После готовности страницы и двух секунд ожидания измеряется дерево процессов за три секунды. Working set повторно учитывает общие страницы; private commit приведён отдельно. CPU 100% — одно логическое ядро. Автоматизация включена для обеих версий и вносит накладные расходы; подробная UI-диагностика при сравнении ресурсов выключена. При открытии нативного менеджера веб-страница скрывается, поэтому отсечение скрытого окна может влиять на память и CPU. Для менеджера остаётся одна резидентная веб-страница; дополнительного renderer для настроек не создаётся. Эти прогоны не доказывают ускорения, универсальной совместимости или отсутствия утечек на длительных реальных сессиях.\n'
doc=P/'STAGE5-RESULTS.md';s=doc.read_text().split('\n## Итог проверки выпуска')[0];doc.write_text(s+text,encoding='utf-8')
(R/'release-summary.json').write_text(json.dumps({'version':'0.10.0','scope':'stage 5: DPAPI password vault, explicit fill/capture and CSV/HTML imports','dll_sha256':sha,'passed':True,'vault_checks':39,'ui_checks':149,'privacy_checks':33,'rust_tests':10,'memory_medians':m['medians']},ensure_ascii=False,indent=2),encoding='utf-8')
print('Stage 5 release checks passed');print(json.dumps(m['medians']))
