import sys,time,json,statistics,subprocess,hashlib
from pathlib import Path
PROJECT=Path(__file__).resolve().parents[1];R=PROJECT.parent.parent;sys.path.insert(0,str(PROJECT/'validation'))
from performance_check import Browser,metrics
from site_check import wait
out=PROJECT/'reports/stage3-0.8.0'
class HomeBrowser(Browser):
 def page(self,url):
  p=super().page(url)
  if url.startswith('file:'):
   wait(lambda:p.js("document.readyState==='complete'"));p.js('window.fixtureReady=true')
  return p
result={'method':'3 fresh isolated profiles/version, warm OS file cache, same engine. Automation-ready includes control/CDP/focus; not first paint. Sum process working sets double-counts shared pages. CPU 100%=one logical core. 3s idle sample after images loaded and 2s settle. Test-only state polling enabled for both. Order alternates old/new.','dll_sha256':{v:hashlib.sha256((PROJECT/f'runtime-{v}/velocity_cef.dll').read_bytes()).hexdigest() for v in ['0.7.0','0.8.0']},'runs':[]}
for i in range(3):
 for version in ['0.7.0','0.8.0'] if i%2==0 else ['0.8.0','0.7.0']:
  d=R/'work'/f'home-compare-{time.time_ns()}';app=PROJECT/f'runtime-{version}/velocity_cef.exe';b=HomeBrowser(app,d,d/'profile')
  try:
   p=b.start();wait(lambda:p.js('[...document.images].every(i=>i.complete&&i.naturalWidth>0)'));time.sleep(2)
   row={'version':version,'repeat':i+1,'automation_ready_ms':round(b.startup_ms,2),'metrics':metrics(b.process,3),'visibility':p.js('document.visibilityState'),'native_active':b.state()['native']['active']};result['runs'].append(row)
   if version=='0.8.0' and i==0:
    b.command('focus');time.sleep(.4);subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(PROJECT/'validation/Capture-TestWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'browser-window.png')],check=True)
    b.command('native_action',command=27);time.sleep(.4);subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(PROJECT/'validation/Capture-TestWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'settings.png')],check=True)
    b.command('native_action',command=33);b.command('resize',width=1000,height=880);b.command('focus');b.command('native_action',command=20);time.sleep(.4)
    subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(PROJECT/'validation/Capture-TestWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'panel-dark.png')],check=True)
    b.command('native_action',command=29);time.sleep(.5)
    subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(PROJECT/'validation/Capture-TestWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'panel-light.png')],check=True)

   print(version,i+1,row['automation_ready_ms'],row['metrics']['working_set_mib'],flush=True)
  finally:b.close()
  (out/'home-comparison.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
result['medians']={v:{'automation_ready_ms':round(statistics.median(x['automation_ready_ms']for x in result['runs']if x['version']==v),2),**{k:round(statistics.median(x['metrics'][k]for x in result['runs']if x['version']==v),2)for k in ['working_set_mib','private_commit_mib','cpu_one_core_percent']}}for v in ['0.7.0','0.8.0']}
(out/'home-comparison.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8');print(json.dumps(result['medians']))
