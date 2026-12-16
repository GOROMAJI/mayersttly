import json,hashlib
from pathlib import Path
P=Path(__file__).resolve().parents[1];R=P/'reports/stage3-0.8.0'
def read(n):return json.loads((R/n).read_text(encoding='utf-8'))
u=read('ui-checks.json');b=read('boundaries.json');h=read('home-comparison.json');l=read('loaded-comparison.json')
sha=hashlib.sha256((P/'runtime-0.8.0/velocity_cef.dll').read_bytes()).hexdigest()
assert u['passed'] and len(u['runs'])==4 and len(u['checks'])==121
assert b['passed'] and len(b['checks'])==21
for name in ['graphics_check','library_check','site_check']:assert read('final-'+name+'/summary.json')['passed'],name
assert h['dll_sha256']['0.8.0']==sha and l['dll_sha256']['0.8.0']==sha
assert len(h['runs'])==6 and l['passed']
text='\n## Итоговые измерения готовой сборки\n\n'
text+='| Версия | Готовность автоматизации, мс | Working set, MiB | Private commit, MiB | CPU, % одного ядра |\n|---|---:|---:|---:|---:|\n'
for v in ['0.7.0','0.8.0']:
 m=h['medians'][v];text+=f"| {v} | {m['automation_ready_ms']} | {m['working_set_mib']} | {m['private_commit_mib']} | {m['cpu_one_core_percent']} |\n"
text+='\nМедианы трёх запусков; небольшая разница времени не доказывает ускорение. Изменение private commit нужно учитывать отдельно от рабочего набора.\n\n| Сценарий | 0.7.0 working set / private commit, MiB | 0.8.0 working set / private commit, MiB |\n|---|---:|---:|\n'
for key,label in [('1','1 загруженная вкладка'),('10','10 загруженных'),('30','30 загруженных'),('after_close_29','После закрытия 29'),('restored_30_lazy','Восстановлены 30, резидентна 1')]:
 vals=[]
 for row in l['runs']:
  m=row['memory'][key];vals.append(f"{m['working_set_mib']} / {m['private_commit_mib']}")
 text+=f'| {label} | '+ ' | '.join(vals)+' |\n'
text+='\nПройдено: 121 проверка интерфейса, 21 проверка границ и навигации, 4 проверки Rust; регрессии графики/видео, библиотеки и сайтов. Проверки выполнены на отдельных профилях. По результатам можно продолжать функциональный план; это не подтверждает готовность браузера к публичному релизу 1.0.\n'
p=P/'STAGE3-RESULTS.md';s=p.read_text();marker='\n## Итоговые измерения готовой сборки';s=s.split(marker)[0];p.write_text(s+text)
(R/'release-summary.json').write_text(json.dumps({'version':'0.8.0','dll_sha256':sha,'passed':True,'ui_checks':121,'boundary_checks':21,'rust_tests':4,'regressions':['final-graphics_check','final-library_check','final-site_check'],'home_medians':h['medians'],'activation':'separate packaging/Activate-Runtime.ps1 integrity and profile backup procedure'},ensure_ascii=False,indent=2))
print(json.dumps(h['medians']));print('Final release checks passed')
