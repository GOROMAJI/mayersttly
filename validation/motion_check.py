"""Terminal stream lifecycle and new animations, using an isolated native CEF window."""
import sys,time,json,base64,threading,subprocess
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
guard=DesktopGuard();original=subprocess.Popen
class GuardedPopen(original):
 def __init__(self,args,*pargs,**kw):
  if isinstance(args,list) and str(args[0]).lower().endswith('velocity_cef.exe'):guard.ensure_current()
  super().__init__(args,*pargs,**kw)
subprocess.Popen=GuardedPopen
out=P/'reports/motion-0.16.0';out.mkdir(parents=True,exist_ok=True)
work=P/'work'/('motion-'+str(time.time_ns()));b=Browser(P/'runtime-0.16.0/velocity_cef.exe',work,work/'profile');checks={};stop=threading.Event();ready=threading.Event();failures=[]
def monitor():
 local=DesktopGuard()
 if local.desktop!=guard.desktop:failures.append('Desktop anchor mismatch');return
 while not stop.wait(.25):
  try:
   local.ensure_current()
   if ready.is_set():local.check_owned(b)
  except Exception as e:
   failures.append(str(e))
   if b.process and b.process.poll() is None:b.process.terminate()
   return
threading.Thread(target=monitor,daemon=True).start()
try:
 p=b.start();ready.set();wait(lambda:p.js('window.dashboardReady===true'))
 p.js("document.querySelector('#welcome-skip').click();sceneSelect.value='terminal';motionToggle.checked=true;applyAppearance(true);true")
 checks['forty_names']=p.js('names.length===40&&new Set(names).size===40')
 wait(lambda:p.js("document.querySelectorAll('.terminal-stream-line').length>0"))
 time.sleep(2.5)
 checks['bounded_code_stream']=p.js("document.querySelectorAll('.terminal-stream-line').length>0&&document.querySelectorAll('.terminal-stream-line').length<=6")
 checks['quick_typing']=p.js("getComputedStyle(document.querySelector('.terminal-stream-line')).animationDuration.split(',')[0].trim()==='0.42s'")
 checks['local_text_only']=p.js("[...document.querySelectorAll('.terminal-stream-line')].every(e=>e.children.length===0&&e.textContent.length<50)")
 (out/'terminal.png').write_bytes(base64.b64decode(p.call('Page.captureScreenshot',format='png')['data']))
 p.js("motionToggle.checked=false;applyAppearance(true);true")
 checks['static_clears_stream']=p.js("document.querySelector('#terminal-code').children.length===0")
 time.sleep(.8);checks['static_stays_empty']=p.js("document.querySelector('#terminal-code').children.length===0")
 p.js("motionToggle.checked=true;applyAppearance(true);true");wait(lambda:p.js("document.querySelector('#terminal-code').children.length>0"))
 checks['resume']=True
 p.js("sceneSelect.value='camp';applyAppearance(true);true")
 checks['camp_clears_terminal']=p.js("document.querySelector('#terminal-code').children.length===0")
 p.js("sceneSelect.value='terminal';applyAppearance(true);true")
 p.call('Emulation.setEmulatedMedia',features=[{'name':'prefers-reduced-motion','value':'reduce'}]);wait(lambda:p.js("root.classList.contains('still')"))
 checks['reduced_motion_clears_stream']=p.js("document.querySelector('#terminal-code').children.length===0")
 p.call('Emulation.setEmulatedMedia',features=[]);wait(lambda:p.js("!root.classList.contains('still')"))
 b.command('native_action',command=6);wait(lambda:p.js('document.hidden'))
 checks['hidden_clears_stream']=p.js("document.querySelector('#terminal-code').children.length===0")
 b.command('native_action',command=8);wait(lambda:p.js('!document.hidden'))
 wait(lambda:p.js("document.querySelector('#terminal-code').children.length>0"));checks['visible_resumes']=True
 for w,h in [(480,750),(800,600),(1920,1080)]:
  p.call('Emulation.setDeviceMetricsOverride',width=w,height=h,deviceScaleFactor=1,mobile=False)
  checks['fit_'+str(w)]=p.js('document.documentElement.scrollWidth<=innerWidth')
 checks['desktop']=not failures
finally:
 stop.set();b.close();(out/'motion-checks.json').write_text(json.dumps({'checks':checks,'desktop_failures':failures},indent=2),encoding='utf-8')
print(json.dumps(checks));assert checks and all(checks.values()) and not failures
