"""Stage 6 regression suite with read-only checks of the captured virtual desktop."""
import sys,time,json,subprocess,threading,hashlib,traceback
from pathlib import Path
from types import SimpleNamespace
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
out=P/'reports/stage6-0.12.0';out.mkdir(parents=True,exist_ok=True)
guard=DesktopGuard();failures=[];original_popen=subprocess.Popen;original_command=Browser.command
app=(P/'runtime-0.12.0/velocity_cef.exe').resolve()
class GuardedPopen(original_popen):
 def __init__(self,args,*pargs,**kwargs):
  executable=str(args[0]) if isinstance(args,(list,tuple)) and args else ''
  owned=executable.lower().endswith('velocity_cef.exe')
  if owned:guard.ensure_current()
  super().__init__(args,*pargs,**kwargs)
  if not owned:return
  subject=SimpleNamespace(process=self,app=Path(executable))
  try:
   wait(lambda:guard.check_owned(subject,startup=True),12)
  except Exception:
   self.terminate();self.wait(timeout=8);raise
  def monitor():
   try:
    local=DesktopGuard(desktop=guard.desktop)
    while self.poll() is None:
     local.check_owned(subject);time.sleep(.35)
   except Exception as e:
    if self.poll() is None:
     failures.append({'pid':self.pid,'error':str(e)});self.terminate()
  threading.Thread(target=monitor,daemon=True).start()
subprocess.Popen=GuardedPopen

def command(self,action,**kw):
 guard.ensure_current();guard.check_owned(self)
 if failures:raise AssertionError(failures)
 value=original_command(self,action,**kw);guard.check_owned(self);return value
Browser.command=command
summary_path=out/'summary.json'
result=json.loads(summary_path.read_text(encoding='utf-8')) if summary_path.exists() else {'version':'0.12.0','scope':'stage 6 stability and release-readiness validation; no claim of public 1.0','stages':{}}
if result.get('desktop') and result['desktop']!=guard.desktop:raise RuntimeError('Captured desktop differs from the original stage 6 desktop; no browser will be started')
result['desktop']=guard.desktop;result['dll_sha256']=hashlib.sha256(app.with_name('velocity_cef.dll').read_bytes()).hexdigest()

def save():
 result['desktop_failures']=failures;result['desktop_checks']=guard.observations
 summary_path.write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')

def run(name,script,args=(),changes=()):
 if result['stages'].get(name,{}).get('passed'):print('Already passed',name,flush=True);return
 print('START',name,flush=True);started=time.monotonic();result['stages'][name]={'passed':False};save()
 path=P/'validation'/script;source=path.read_text(encoding='utf-8-sig')
 for old,new in changes:source=source.replace(old,new)
 for signature in ['    def command(action,**extra):\n','    def command(action):\n']:
  source=source.replace(signature,signature+'        _stage6_guard.ensure_current()\n')
 before=sys.argv;sys.argv=[str(path),*map(str,args)]
 try:
  exec(compile(source,str(path),'exec'),{'__name__':'__main__','__file__':str(path),'_stage6_guard':guard})
  if failures:raise AssertionError(failures)
  result['stages'][name]={'passed':True,'seconds':round(time.monotonic()-started,2)};print('PASS',name,flush=True)
 except BaseException as e:
  result['stages'][name]={'passed':False,'error':repr(e)};save();raise
 finally:sys.argv=before;save()
try:
 only=sys.argv[1:] or ['living','lifecycle','vault','privacy','graphics','library','sites','packaging']
 for name in only:
  if name=='living':run(name,'living_check.py',changes=[('reports/living-0.12.0','reports/stage6-0.12.0/living')])
  elif name=='lifecycle':run(name,'stability_check.py',['--app',app,'--output',out/'lifecycle','--cycles','30','--resume'])
  elif name=='vault':run(name,'vault_check.py',changes=[('runtime-0.10.0','runtime-0.12.0'),('reports/stage5-0.10.0','reports/stage6-0.12.0/vault')])
  elif name=='privacy':run(name,'vault_privacy_check.py',changes=[('runtime-0.10.0','runtime-0.12.0'),('reports/stage5-0.10.0','reports/stage6-0.12.0/privacy')])
  elif name in ['graphics','library','sites']:
   script={'graphics':'graphics_check.py','library':'library_check.py','sites':'site_check.py'}[name];run(name,script,['--app',app,'--output',out/name])
  elif name=='packaging':run(name,'packaging_check.py',['--output',out/'packaging'])
  elif name=='endurance':run(name,'scene_endurance_check.py',['--app',app,'--output',out/'endurance'])
  elif name=='fix':run(name,'paused_scene_check.py',['--app',P/'runtime-0.13.0/velocity_cef.exe','--output',out/'pause-fix-0.13.0'])
  elif name=='candidate_ui':run(name,'living_check.py',changes=[('runtime-0.12.0','runtime-0.13.0'),('reports/living-0.12.0','reports/stage6-0.12.0/candidate-ui-0.13.0'),('from performance_check import Browser,metrics','from performance_check import metrics\nfrom scene_endurance_check import BackgroundBrowser as Browser,park_owned_window'),("d,d/'profile')","d,d/'profile',controlled_foreground=True)"),('p=b.start();wait','p=b.start();park_owned_window(b);wait')])
  else:raise ValueError(name)
 result['passed']=all(v['passed'] for v in result['stages'].values()) and not failures;save()
 print('Stage 6 completed requested checks',list(result['stages']),flush=True)
except BaseException:
 result['passed']=False;save();traceback.print_exc();sys.exit(1)
