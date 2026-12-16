"""First-run wizard and dashboard, using only an isolated CEF profile and test files."""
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
out=P/'reports/dashboard-0.15.0';out.mkdir(parents=True,exist_ok=True)
work=P/'work'/('dashboard-'+str(time.time_ns()))
b=Browser(P/'runtime-0.15.0/velocity_cef.exe',work,work/'profile',extra_args=('--velocity-ui-check=1',))
checks={};failures=[];stop=threading.Event()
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
def capture(name):
 guard.ensure_current();guard.check_owned(b)
 subprocess.run(['powershell.exe','-NoProfile','-File',str(P/'validation/Capture-OwnWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/(name+'.png'))],check=True,creationflags=subprocess.CREATE_NO_WINDOW)
def page_capture(name):
 (out/(name+'.png')).write_bytes(base64.b64decode(p.call('Page.captureScreenshot',format='png')['data']))
def upload(path):
 doc=p.call('DOM.getDocument')['root']['nodeId'];node=p.call('DOM.querySelector',nodeId=doc,selector='#photo-file')['nodeId'];p.call('DOM.setFileInputFiles',nodeId=node,files=[str(path)])
try:
 p=b.start();wait(lambda:p.js('window.dashboardReady===true'))
 checks['first_launch_welcome']=p.js("document.querySelector('#welcome-dialog').open")
 checks['five_steps']=p.js("document.querySelectorAll('.welcome-step').length===5")
 checks['only_current_step_visible']=p.js("document.querySelectorAll('.welcome-step:not([hidden])').length===1")
 capture('welcome-computer');page_capture('welcome-page')
 first=p.js("document.querySelector('#maker-line').textContent");time.sleep(3.1)
 checks['multilingual_credit']=p.js("document.querySelector('#maker-line').textContent")!=first
 p.js("document.querySelector('#welcome-next').click();true")
 checks['qualified_telemetry_copy']=p.js("document.querySelector('[data-step=\"1\"]').textContent.includes('Без собственной телеметрии')")
 p.js("document.querySelector('#welcome-next').click();document.querySelector('[data-welcome-scene=camp]').click();true")
 checks['scene_choice']=p.js("sceneSelect.value==='camp'")
 p.js("document.querySelector('#welcome-next').click();document.querySelector('#welcome-clock-style').value='analog';document.querySelector('#welcome-clock-style').dispatchEvent(new Event('change'));true")
 checks['clock_choice']=p.js("document.querySelector('#clock-widget').classList.contains('clock-analog')")
 p.js("document.querySelector('#welcome-next').click();true")
 checks['video_not_autoplay']=p.js("document.querySelector('#feature-video').paused&&!document.querySelector('#feature-video').autoplay")
 p.js("document.querySelector('#welcome-next').click();true")
 checks['welcome_completed']=p.js("!document.querySelector('#welcome-dialog').open&&localStorage.getItem('mayersttly.welcome.v1')==='complete'")
 page_capture('dashboard-analog');capture('dashboard-native')
 p.js("document.querySelector('#edit-widgets').click();document.querySelector('#widget-clock-style').value='digital';document.querySelector('#widget-clock-style').dispatchEvent(new Event('change'));document.querySelector('#title-style').value='code';document.querySelector('#title-style').dispatchEvent(new Event('change'));true")
 checks['widget_dialog']=p.js("document.querySelector('#widgets-dialog').open")
 checks['title_variants']=p.js("names.length>=16&&window.mayersttlyTitles().includes('Mayersttly();')")
 upload(P/'assets/mayersttly.png')
 wait(lambda:p.js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photos.length===1"))
 checks['local_photo_reencoded']=p.js("document.querySelector('#widget-photo').src.startsWith('data:image/jpeg;base64,')")
 checks['photo_small']=p.js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photos[0].length<=220000")
 bad=work/'not-a-photo.txt';bad.write_text('fixture only',encoding='utf-8');upload(bad)
 wait(lambda:p.js("document.querySelector('#widget-status').textContent.includes('JPEG')"))
 checks['invalid_file_rejected']=p.js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photos.length===1")
 p.js("document.querySelector('#close-widgets').click();true");page_capture('dashboard-photo')
 p.call('Page.reload');time.sleep(.4);wait(lambda:p.js('window.dashboardReady===true'))
 checks['welcome_once']=p.js("!document.querySelector('#welcome-dialog').open")
 checks['photo_persisted']=p.js("document.querySelector('#widget-photo').src.startsWith('data:image/jpeg;base64,')")
 checks['title_persisted']=p.js("window.mayersttlyTitles().includes('Mayersttly();')")
 p.js("document.querySelector('#open-welcome').click();true")
 checks['can_reopen']=p.js("document.querySelector('#welcome-dialog').open")
 p.js("document.querySelector('#welcome-skip').click();document.querySelector('#edit-widgets').click();document.querySelector('#widget-clock-enabled').click();document.querySelector('#widget-photo-enabled').click();true")
 checks['widgets_can_hide']=p.js("document.querySelector('#clock-widget').hidden&&document.querySelector('#photo-widget').hidden")
 p.js("document.querySelector('#reset-photos').click();true")
 checks['photo_removal']=p.js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photos.length===0")
 p.js("document.querySelector('#close-widgets').click();true")
 for w,h in [(480,750),(800,600),(1920,1080)]:
  p.call('Emulation.setDeviceMetricsOverride',width=w,height=h,deviceScaleFactor=1,mobile=False)
  checks['fit_'+str(w)]=p.js('document.documentElement.scrollWidth<=innerWidth')
 p.call('Emulation.clearDeviceMetricsOverride')
 p.js("document.querySelector('#open-welcome').click();true")
 p.call('Emulation.setEmulatedMedia',features=[{'name':'prefers-reduced-motion','value':'reduce'}]);wait(lambda:p.js("root.classList.contains('still')"))
 checks['reduced_motion']=True
 p.js("document.querySelector('#welcome-skip').click();true")
 b.command('native_action',command=27);checks['native_settings']=b.state()['ui']['settings_open']
 checks['desktop']=not failures
finally:
 stop.set();b.close();(out/'checks.json').write_text(json.dumps({'checks':checks,'desktop_failures':failures,'desktop':guard.desktop},ensure_ascii=False,indent=2),encoding='utf-8')
print(json.dumps(checks));assert checks and all(checks.values()) and not failures
