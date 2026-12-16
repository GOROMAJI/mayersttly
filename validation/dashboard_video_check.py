"""Verify local feature-tour playback and first-run responsive layouts in CEF."""
import sys,time,json,threading,subprocess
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
out=P/'reports/dashboard-0.15.0';work=P/'work'/('video-check-'+str(time.time_ns()))
b=Browser(P/'runtime-0.15.0/velocity_cef.exe',work,work/'profile');checks={};stop=threading.Event();failures=[]
def monitor():
 local=DesktopGuard()
 if local.desktop!=guard.desktop:failures.append('Desktop anchor mismatch');return
 while not stop.wait(.25):
  try:local.ensure_current();local.check_owned(b,startup=True)
  except Exception as e:
   failures.append(str(e))
   if b.process and b.process.poll() is None:b.process.terminate()
   return
threading.Thread(target=monitor,daemon=True).start()
try:
 p=b.start();wait(lambda:p.js('window.dashboardReady===true'))
 for w,h in [(480,750),(800,600),(1280,720)]:
  p.call('Emulation.setDeviceMetricsOverride',width=w,height=h,deviceScaleFactor=1,mobile=False)
  for step in range(5):
   p.js(f"document.querySelectorAll('#welcome-dots button')[{step}].click();true")
   checks[f'welcome_fit_{w}_{step}']=p.js("(()=>{const d=document.querySelector('#welcome-dialog'),r=d.getBoundingClientRect();return d.scrollWidth<=d.clientWidth+1&&r.left>=0&&r.right<=innerWidth+1&&r.top>=0&&r.bottom<=innerHeight+1})()")
 p.call('Emulation.clearDeviceMetricsOverride')
 p.js("window.tourPlayError='';document.querySelector('#feature-video').play().catch(e=>window.tourPlayError=e.name);true",gesture=True)
 wait(lambda:p.js("document.querySelector('#feature-video').currentTime>.25||window.tourPlayError"))
 checks['local_video_decodes']=p.js("!window.tourPlayError&&document.querySelector('#feature-video').videoWidth===960&&document.querySelector('#feature-video').videoHeight===540")
 checks['sixteen_second_tour']=p.js("Math.abs(document.querySelector('#feature-video').duration-16)<.3")
 p.js("document.querySelector('#welcome-back').click();true")
 checks['pause_on_step_change']=p.js("document.querySelector('#feature-video').paused")
 p.js("document.querySelector('#welcome-skip').click();document.querySelector('#edit-widgets').click();true")
 for w,h in [(480,750),(800,600)]:
  p.call('Emulation.setDeviceMetricsOverride',width=w,height=h,deviceScaleFactor=1,mobile=False)
  checks['widget_dialog_fit_'+str(w)]=p.js("(()=>{const d=document.querySelector('#widgets-dialog'),r=d.getBoundingClientRect();return d.scrollWidth<=d.clientWidth+1&&r.left>=0&&r.right<=innerWidth+1&&r.top>=0&&r.bottom<=innerHeight+1})()")
 checks['desktop']=not failures
finally:
 stop.set();b.close();(out/'video-checks.json').write_text(json.dumps({'checks':checks,'desktop_failures':failures},indent=2),encoding='utf-8')
print(json.dumps(checks));assert checks and all(checks.values()) and not failures
