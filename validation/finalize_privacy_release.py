import json,hashlib,statistics
from pathlib import Path
P=Path(__file__).resolve().parents[1];R=P/'reports/stage4-0.9.0'
def read(n):return json.loads((R/n).read_text(encoding='utf-8'))
u=read('ui-checks.json');p=read('privacy-checks.json');q=read('permission-checks.json');m=read('memory-checks.json');sha=hashlib.sha256((P/'runtime-0.9.0/velocity_cef.dll').read_bytes()).hexdigest()
assert u['passed']and len(u['runs'])==4 and len(u['checks'])==129
assert p['passed']and len(p['checks'])==33 and p['dll_sha256']==sha
assert q['passed']and len(q['checks'])==3
assert m['passed']and len(m['runs'])==6
assert all(r['dll_sha256']==sha for r in m['runs']if r['version']=='0.9.0')
for n in ['graphics_check','library_check','site_check']:assert read('final-'+n+'/summary.json')['passed'],n
text='\n## Итог проверки выпуска\n\nПройдено 33 проверки приватности/очистки, 3 дополнительные проверки разрешений, 129 проверок интерфейса (семь разделов, четыре масштаба) и 4 проверки Rust. Регрессии видео/fullscreen, загрузок/истории/закладок и сайтов прошли.\n\n'
text+='| Версия, новая вкладка | Working set, MiB | Private commit, MiB | CPU, % одного ядра |\n|---|---:|---:|---:|\n'
for v in ['0.8.0','0.9.0']:
 d=m['medians'][v];text+=f"| {v} | {d['working_set_mib']} | {d['private_commit_mib']} | {d['cpu_one_core_percent']} |\n"
text+='\n| 0.9.0, состояние | Working set, MiB | Private commit, MiB |\n|---|---:|---:|\n'
for key,label in [('normal','Обычное окно'),('with_private_window','Обычное + приватное окно'),('after_private_close','После закрытия приватного')]:
 rows=[r[key]for r in m['runs']if r['version']=='0.9.0'];a=round(statistics.median(r['working_set_mib']for r in rows),2);b=round(statistics.median(r['private_commit_mib']for r in rows),2);text+=f'| {label} | {a} | {b} |\n'
text+='\nЭто медианы трёх чистых запусков на версию с тёплым файловым кешем, одинаковым CEF и отдельными профилями. После готовности страницы и двух секунд ожидания суммируются процессы браузера за три секунды. Working set повторно учитывает общие страницы; private commit приведён отдельно. CPU 100% — одно логическое ядро. Автоматизация включена для обеих версий и вносит накладные расходы. Замер дополнительного приватного окна включает его реальную стоимость; закрытие не обязано немедленно вернуть все кеши и выделения процесса. Небольшие различия не доказывают ускорения. Большие сайты, 30 вкладок и физическая смена DPI в этом новом измерении не сравнивались.\n'
doc=P/'STAGE4-RESULTS.md';s=doc.read_text().split('\n## Итог проверки выпуска')[0];doc.write_text(s+text,encoding='utf-8')
(R/'release-summary.json').write_text(json.dumps({'version':'0.9.0','scope':'stage 4A only: private windows and cookie/cache/site permission controls','dll_sha256':sha,'passed':True,'ui_checks':129,'privacy_checks':33,'permission_checks':3,'rust_tests':4,'memory_medians':m['medians'],'remaining_stage4':['local password vault and autofill','bookmark and password import']},ensure_ascii=False,indent=2),encoding='utf-8')
print('Stage 4A release checks passed');print(json.dumps(m['medians']))
