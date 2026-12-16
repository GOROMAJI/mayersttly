"""Close actual native tab buttons and keyboard shortcuts in an isolated profile."""
import sys,time,json,threading,subprocess,argparse
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
args=argparse.ArgumentParser();args.add_argument('--app',type=Path,default=P/'runtime-0.17.0/velocity_cef.exe');args.add_argument('--repro',action='store_true');args=args.parse_args()
out=P/'reports/personalization-0.17.0';out.mkdir(parents=True,exist_ok=True)
guard=DesktopGuard();original=subprocess.Popen
class GuardedPopen(original):
 def __init__(self,argv,*a,**kw):
  if isinstance(argv,list) and str(argv[0]).lower().endswith('velocity_cef.exe'):guard.ensure_current()
  super().__init__(argv,*a,**kw)
subprocess.Popen=GuardedPopen
work=P/'work'/('tab-close-'+str(time.time_ns()));b=Browser(args.app,work,work/'profile',controlled_foreground=True,extra_args=('--velocity-ui-check=1',));checks={};stop=threading.Event();ready=threading.Event();failures=[]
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

def action(c):return b.command('native_action',command=c)
def panel_click():
 import ctypes as C
 from ctypes import wintypes as W
 subprocess.run(['powershell.exe','-NoProfile','-File',str(P/'validation/Inspect-DesignUI.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'panel-ui.json')],check=True,creationflags=subprocess.CREATE_NO_WINDOW,capture_output=True)
 rows=json.loads((out/'panel-ui.json').read_text(encoding='utf-8-sig'));row=next(r for r in rows if r['name']=='Закрыть панель' and r['type']=='ControlType.Button')
 u=C.WinDLL('user32');u.SendMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM];u.SendMessageW.restype=W.LPARAM;u.ScreenToClient.argtypes=[W.HWND,C.POINTER(W.POINT)]
 handles=[]
 @guard.callback
 def each(hwnd,_):
  pid=W.DWORD();guard.user.GetWindowThreadProcessId(hwnd,C.byref(pid))
  if pid.value==b.process.pid and guard.user.IsWindowVisible(hwnd) and guard.user.GetWindowTextLengthW(hwnd)>0:handles.append(hwnd)
  return True
 guard.user.EnumWindows(each,0);assert handles
 x,y,w,h=row['rect'];point=W.POINT(int(x+w/2),int(y+h/2));u.ScreenToClient(handles[0],C.byref(point));packed=(point.y<<16)|point.x
 for message,buttons in [(0x200,0),(0x201,1),(0x202,0)]:u.SendMessageW(handles[0],message,buttons,packed)
 wait(lambda:b.process.poll() is not None or not b.state()['ui']['library']['open'])
 assert b.process.poll() is None,'Panel cross terminated the browser'
def upload(path):
 doc=p.call('DOM.getDocument')['root']['nodeId'];node=p.call('DOM.querySelector',nodeId=doc,selector='#photo-file')['nodeId'];p.call('DOM.setFileInputFiles',nodeId=node,files=[str(path)])
def js(s):return p.js(s)
try:
 p=b.start();ready.set();wait(lambda:js('window.dashboardReady===true'));js("document.querySelector('#welcome-skip').click();true")
 action(6);wait(lambda:len(b.state()['tabs'])==2)
 for mode,name in [(20,'history'),(21,'bookmarks'),(22,'downloads')]:
  for i in range(1 if args.repro else 3):
   action(mode);wait(lambda:b.state()['ui']['library']['open']);panel_click()
  checks[name+'_mouse_close']=len(b.state()['tabs'])==2 and not b.state()['closing']
 if not args.repro:
  action(8);wait(lambda:len(b.state()['tabs'])==1);b.command('focus');wait(lambda:not js('document.hidden'))
  js("sceneSelect.value='codeflow';motionToggle.checked=true;applyAppearance(true);true")
  wait(lambda:js("document.querySelector('#codeflow').children.length===12"))
  print('codeflow',js("({scene:sceneSelect.value,hidden:document.hidden,nodes:document.querySelector('#codeflow').children.length})"),flush=True)
  checks['dense_bounded']=js("document.querySelectorAll('.codeflow-lane pre').length===24&&document.querySelector('.codeflow-lane pre').textContent.split('\\n').length===36")
  first=js("getComputedStyle(document.querySelector('.codeflow-lane')).transform");time.sleep(.6)
  checks['code_moves']=first!=js("getComputedStyle(document.querySelector('.codeflow-lane')).transform")
  js("motionToggle.checked=false;applyAppearance(true);true")
  checks['code_static']=js("getComputedStyle(document.querySelector('.codeflow-lane')).animationPlayState==='paused'")
  js("motionToggle.checked=true;applyAppearance(true);true")
  checks['natural_font']=js("getComputedStyle(document.querySelector('#query')).fontFamily.includes('Segoe UI')")
  fixture=P/'work/animated-fixture.gif';assert fixture.exists();upload(fixture)
  wait(lambda:js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photos.length===1"))
  import base64
  stored=js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photos[0]")
  checks['gif_original_preserved']=base64.b64decode(stored['data'].split(',')[1])==fixture.read_bytes()
  checks['gif_animates']=js("document.querySelector('#widget-photo').src.startsWith('data:image/gif;')")
  js("motionToggle.checked=false;applyAppearance(true);true")
  checks['gif_static_poster']=js("document.querySelector('#widget-photo').src.startsWith('data:image/jpeg;')&&[...document.querySelectorAll('.photo-item img')].every(i=>i.src.startsWith('data:image/jpeg;'))")
  js("motionToggle.checked=true;applyAppearance(true);true")
  checks['gif_resumes']=js("document.querySelector('#widget-photo').src.startsWith('data:image/gif;')")
  action(6);wait(lambda:js('document.hidden'))
  checks['hidden_stops_code_and_gif']=js("document.querySelector('#codeflow').children.length===0&&document.querySelector('#widget-photo').src.startsWith('data:image/jpeg;')")
  action(8);wait(lambda:js('!document.hidden'))
  checks['visible_restores']=js("document.querySelector('#codeflow').children.length===12&&document.querySelector('#widget-photo').src.startsWith('data:image/gif;')")
  p.call('Page.reload');time.sleep(.5);wait(lambda:js('window.dashboardReady===true'))
  checks['gif_scene_persist']=js("sceneSelect.value==='codeflow'&&document.querySelector('#widget-photo').src.startsWith('data:image/gif;')")
  bad=P/'work/broken-fixture.gif';bad.write_bytes(b'GIF89a'+b'\xff\xff\xff\xff'+b'bad');upload(bad)
  wait(lambda:js("document.querySelector('#widget-status').textContent.length>0"))
  checks['bad_gif_rejected']=js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photos.length===1")
  p.call('Emulation.setEmulatedMedia',features=[{'name':'prefers-reduced-motion','value':'reduce'}]);wait(lambda:js("root.classList.contains('still')"))
  checks['reduced_motion']=js("document.querySelector('#widget-photo').src.startsWith('data:image/jpeg;')&&getComputedStyle(document.querySelector('.codeflow-lane')).animationPlayState==='paused'")
  p.call('Emulation.setEmulatedMedia',features=[])
  time.sleep(.8)
  (out/'codeflow.png').write_bytes(base64.b64decode(p.call('Page.captureScreenshot',format='png')['data']))
  for w,h in [(480,750),(800,600),(1920,1080)]:
   p.call('Emulation.setDeviceMetricsOverride',width=w,height=h,deviceScaleFactor=1,mobile=False)
   checks['fit_'+str(w)]=js('document.documentElement.scrollWidth<=innerWidth')
   js("document.querySelector('#open-welcome').click();true")
   js("document.querySelector('[data-welcome-scene=codeflow]').click();true")
   checks['welcome_fit_'+str(w)]=js("document.querySelector('#welcome-dialog').scrollWidth<=document.querySelector('#welcome-dialog').clientWidth")
   js("document.querySelector('#welcome-skip').click();true")
  checks['main_has_no_settings']=js("document.querySelector('.appearance').closest('dialog')!==null&&document.querySelector('#edit-widgets').hidden")
  action(27);action(40);action(79);wait(lambda:len(b.state()['tabs'])==3)
  setting=wait(lambda:next((t for t in b.targets() if 'personalize=1' in t['url']),None));editor=b.page(setting['url']);wait(lambda:editor.js('window.dashboardReady===true'))
  p.call('Emulation.clearDeviceMetricsOverride')
  checks['settings_editor']=editor.js("root.classList.contains('personalizing')&&document.querySelector('#widgets-dialog').open")
  editor.js("sceneSelect.value='camp';applyAppearance(true);document.querySelector('#widget-clock-enabled').click();true")
  wait(lambda:js("sceneSelect.value==='camp'&&document.querySelector('#clock-widget').hidden"));checks['settings_apply_to_home']=True
  (out/'settings.png').write_bytes(base64.b64decode(editor.call('Page.captureScreenshot',format='png')['data']))
  action(8);action(8);wait(lambda:len(b.state()['tabs'])==1)
  checks['legacy_jpeg']=bool(stored['poster'])
  js("let c=JSON.parse(localStorage.getItem('mayersttly.dashboard.v1'));c.photos=[c.photos[0].poster];localStorage.setItem('mayersttly.dashboard.v1',JSON.stringify(c));true")
  p.call('Page.reload');time.sleep(.5);wait(lambda:js('window.dashboardReady===true'))
  checks['legacy_jpeg']=js("document.querySelector('#widget-photo').src.startsWith('data:image/jpeg;')")
 checks['desktop']=not failures
finally:
 stop.set();b.close();(out/('repro.json' if args.repro else 'checks.json')).write_text(json.dumps({'checks':checks,'desktop_failures':failures,'work':str(work),'exit_code':b.process.poll() if b.process else None},ensure_ascii=False,indent=2),encoding='utf-8')
print(json.dumps(checks));assert checks and all(checks.values()) and not failures
