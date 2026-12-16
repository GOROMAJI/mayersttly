"""Record actual new-tab UI frames through CDP, from an isolated profile only."""
import sys,time,json,base64,subprocess,threading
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
out=P/'reports/dashboard-0.15.0/tour-frames';out.mkdir(parents=True,exist_ok=False)
work=P/'work'/('tour-'+str(time.time_ns()));b=Browser(P/'runtime-0.15.0/velocity_cef.exe',work,work/'profile');stop=threading.Event();failures=[];index=0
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
def record(seconds):
 global index
 start=time.monotonic()
 for frame in range(round(seconds*6)):
  guard.ensure_current();guard.check_owned(b)
  data=p.call('Page.captureScreenshot',format='png')['data'];(out/f'{index:04d}.png').write_bytes(base64.b64decode(data));index+=1
  time.sleep(max(0,start+(frame+1)/6-time.monotonic()))
try:
 p=b.start();wait(lambda:p.js('window.dashboardReady===true'));record(2)
 p.js("document.querySelector('#welcome-next').click();true");record(2)
 p.js("document.querySelector('#welcome-next').click();document.querySelector('[data-welcome-scene=camp]').click();true");record(2)
 p.js("document.querySelector('#welcome-next').click();true");record(2)
 p.js("document.querySelector('#welcome-skip').click();true");record(3)
 p.js("document.querySelector('#edit-widgets').click();true");record(2)
 p.js("document.querySelector('#widget-clock-style').value='analog';document.querySelector('#widget-clock-style').dispatchEvent(new Event('change'));document.querySelector('#close-widgets').click();true");record(3)
finally:stop.set();b.close()
(out.parent/'tour-recording.json').write_text(json.dumps({'frames':index,'fps':6,'duration_seconds':index/6,'source':'Actual CEF new-tab and first-run UI, isolated generated profile','desktop_failures':failures},indent=2),encoding='utf-8')
assert not failures
print('Recorded',index,'frames at 6 fps')
