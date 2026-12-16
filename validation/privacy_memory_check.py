import sys,time,json,hashlib,statistics
from pathlib import Path
P=Path(__file__).resolve().parents[1];R=P.parent.parent;sys.path.insert(0,str(P/'validation'))
from performance_check import Browser,metrics
from site_check import wait
out=P/'reports/stage4-0.9.0';runs=[]
class HomeBrowser(Browser):
 def page(self,url):
  p=super().page(url)
  if url.startswith('file:'):wait(lambda:p.js("document.readyState==='complete'"));p.js('window.fixtureReady=true')
  return p
for i in range(3):
 for version in (['0.8.0','0.9.0']if i%2==0 else ['0.9.0','0.8.0']):
  d=R/'work'/f'privacy-memory-{time.time_ns()}';app=P/f'runtime-{version}/velocity_cef.exe';b=HomeBrowser(app,d,d/'profile')
  try:
   p=b.start();wait(lambda:p.js('[...document.images].every(i=>i.complete&&i.naturalWidth>0)'));time.sleep(2);row={'version':version,'repeat':i+1,'automation_ready_ms':round(b.startup_ms,2),'normal':metrics(b.process,3),'dll_sha256':hashlib.sha256(app.with_name('velocity_cef.dll').read_bytes()).hexdigest()}
   if version=='0.9.0':
    b.command('native_action',command=53);wait(lambda:(b.control/'window-2/state.json').exists());time.sleep(2);row['with_private_window']=metrics(b.process,3)
    t=b.control/'window-2/command.json';t.write_text(json.dumps({'action':'close','seq':1}));time.sleep(2);row['after_private_close']=metrics(b.process,3)
   runs.append(row);print(version,i+1,row['normal']['working_set_mib'],flush=True)
  finally:b.close()
result={'method':'3 fresh isolated profiles/version, alternating order, warm OS cache; same engine. Automation-ready is not first paint. Sum process working sets double-count shared pages. CPU 100%=one logical core. 3s samples after 2s settle; test-only state polling enabled for both. Added private window is measured as extra total process-tree resources.','runs':runs,'medians':{v:{k:round(statistics.median(r['normal'][k] for r in runs if r['version']==v),2)for k in ['working_set_mib','private_commit_mib','cpu_one_core_percent']}for v in ['0.8.0','0.9.0']},'passed':len(runs)==6}
(out/'memory-checks.json').write_text(json.dumps(result,ensure_ascii=False,indent=2));print(json.dumps(result['medians']))
