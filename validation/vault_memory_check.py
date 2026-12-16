"""Paired idle measurements; fixture vault prepared outside the measured process."""
import sys,time,json,hashlib,statistics
from pathlib import Path
P=Path(__file__).resolve().parents[1];R=P.parent.parent;sys.path.insert(0,str(P/'validation'))
from performance_check import Browser,metrics
from site_check import wait
out=P/'reports/stage5-0.10.0';runs=[]
class HomeBrowser(Browser):
 def page(self,url):
  p=super().page(url)
  if url.startswith('file:'):wait(lambda:p.js("document.readyState==='complete'"));p.js('window.fixtureReady=true')
  return p
seed=R/'work'/f'vault-memory-seed-{time.time_ns()}';app=P/'runtime-0.10.0/velocity_cef.exe';b=HomeBrowser(app,seed/'launch',seed/'profile',extra_args=('--velocity-ui-check=1',))
try:
 b.start();b.command('native_action',command=66);b.command('native_action',command=67)
 fixture=seed/'dummy-passwords.csv';fixture.write_text('url,username,password\n'+''.join(f'https://fixture-{j}.test,user-{j},Dummy-test-pass-{j}\n'for j in range(100)),encoding='utf-8')
 b.command('vault_import',path=str(fixture),passwords=True);wait(lambda:b.state()['vault']['dialog']);b.command('native_action',command=77);wait(lambda:b.state()['vault']['count']==100)
 envelope=(seed/'profile/password-vault.dat').read_bytes()
finally:b.close()
for i in range(3):
 for version in (['0.9.0','0.10.0']if i%2==0 else ['0.10.0','0.9.0']):
  d=R/'work'/f'vault-memory-{time.time_ns()}';profile=d/'profile';profile.mkdir(parents=True);(profile/'password-vault.dat').write_bytes(envelope)
  app=P/f'runtime-{version}/velocity_cef.exe';b=HomeBrowser(app,d/'launch',profile)
  try:
   p=b.start();wait(lambda:p.js('[...document.images].every(i=>i.complete&&i.naturalWidth>0)'));time.sleep(2)
   row={'version':version,'repeat':i+1,'automation_ready_ms':round(b.startup_ms,2),'normal':metrics(b.process,3),'dll_sha256':hashlib.sha256(app.with_name('velocity_cef.dll').read_bytes()).hexdigest()}
   if version=='0.10.0':
    b.command('native_action',command=66);b.command('native_action',command=67);time.sleep(2);row['with_password_manager']=metrics(b.process,3);row['manager_resident_views']=b.state()['resident_views']
    b.command('native_action',command=68);time.sleep(2);row['after_vault_lock']=metrics(b.process,3)
   runs.append(row);print(version,i+1,row['normal']['working_set_mib'],flush=True)
  finally:b.close()
result={'method':'3 fresh isolated CEF profiles/version, alternating order, warm OS cache; same engine. Identical encrypted vault with 100 generated dummy records placed in both profiles; seed process ended before measurement. 0.9 does not read it; 0.10 starts locked. Automation-ready is not first paint. Sum process working sets double-count shared pages. CPU 100%=one logical core. 3s samples after 2s settle; test-only state polling enabled for both, detailed UI diagnostics OFF. Native manager is measured after explicit unlock of the seeded file, then locked. Showing native settings hides the web page, so occlusion may affect memory.','runs':runs,'medians':{v:{k:round(statistics.median(r['normal'][k] for r in runs if r['version']==v),2)for k in ['working_set_mib','private_commit_mib','cpu_one_core_percent']}for v in ['0.9.0','0.10.0']},'passed':len(runs)==6}
(out/'memory-checks.json').write_text(json.dumps(result,ensure_ascii=False,indent=2));print(json.dumps(result['medians']))
