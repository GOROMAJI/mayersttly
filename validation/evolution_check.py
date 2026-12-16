"""Close actual native tab buttons and keyboard shortcuts in an isolated profile."""
import sys,time,json,threading,subprocess,argparse
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
args=argparse.ArgumentParser();args.add_argument('--app',type=Path,default=P/'runtime-0.19.0/velocity_cef.exe');args.add_argument('--repro',action='store_true');args=args.parse_args()
out=P/'reports/evolution-0.19.0';out.mkdir(parents=True,exist_ok=True)
guard=DesktopGuard();original=subprocess.Popen
class GuardedPopen(original):
 def __init__(self,argv,*a,**kw):
  if isinstance(argv,list) and str(argv[0]).lower().endswith('velocity_cef.exe'):guard.ensure_current()
  super().__init__(argv,*a,**kw)
subprocess.Popen=GuardedPopen
work=P/'work'/('music-'+str(time.time_ns()));b=Browser(args.app,work,work/'profile',controlled_foreground=True,extra_args=('--velocity-ui-check=1',));checks={};stop=threading.Event();ready=threading.Event();failures=[]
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


import http.server,ctypes as C,base64
from ctypes import wintypes as W
class Handler(http.server.BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def do_GET(self):
  body=f'<!doctype html><title>{self.path}</title><script>window.fixtureReady=true</script>'.encode();self.send_response(200);self.send_header('Content-Type','text/html');self.end_headers();self.wfile.write(body)
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();origin=f'http://127.0.0.1:{server.server_port}'
def js(s):return p.js(s)
def select(i):b.command('select',index=i)
def order():return [t['url'].split('/')[-1] for t in b.state()['tabs']]
def mouse_drag(a,z):
 u=C.WinDLL('user32');u.SendMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM];u.SendMessageW.restype=W.LPARAM;handles=[]
 @guard.callback
 def each(hwnd,_):
  pid=W.DWORD();guard.user.GetWindowThreadProcessId(hwnd,C.byref(pid))
  if pid.value==b.process.pid and guard.user.IsWindowVisible(hwnd) and guard.user.GetWindowTextLengthW(hwnd)>0:handles.append(hwnd)
  return True
 guard.user.EnumWindows(each,0);assert handles
 def point(i):
  x,y,w,h=b.state()['ui']['tabs'][i]['button']['rect'];return int(x+w/2),int(y+h/2)
 sx,sy=point(a);tx,ty=point(z)
 for msg,buttons,x,y in [(0x200,0,sx,sy),(0x201,1,sx,sy),(0x200,1,(sx+tx)//2,sy),(0x200,1,tx,ty),(0x202,0,tx,ty)]:u.SendMessageW(handles[0],msg,buttons,(y<<16)|x)
def upload(page,path):
 doc=page.call('DOM.getDocument')['root']['nodeId'];node=page.call('DOM.querySelector',nodeId=doc,selector='#player-background-file')['nodeId'];page.call('DOM.setFileInputFiles',nodeId=node,files=[str(path)])
try:
 p=b.start();ready.set();wait(lambda:js('window.dashboardReady&&window.playerReady&&window.quickLinksReady'));js("document.querySelector('#welcome-skip').click();true")
 caps=js("({mp3:document.createElement('audio').canPlayType('audio/mpeg'),aac:document.createElement('audio').canPlayType('audio/mp4; codecs=\"mp4a.40.2\"'),opus:document.createElement('audio').canPlayType('audio/webm; codecs=\"opus\"')})")
 wide=p.call('Runtime.evaluate',expression="navigator.requestMediaKeySystemAccess('com.widevine.alpha',[{initDataTypes:['cenc'],audioCapabilities:[{contentType:'audio/mp4; codecs=\"mp4a.40.2\"'}]}]).then(()=>({widevine:true})).catch(e=>({widevine:false,error:e.name}))",returnByValue=True,awaitPromise=True);caps['eme']=wide.get('result',{}).get('value');(out/'media-capabilities.json').write_text(json.dumps(caps,indent=2));print(caps,flush=True)
 for name in ['A','B','C']:b.command('new_tab',url=origin+'/'+name)
 wait(lambda:len(b.state()['tabs'])==4);action(80)
 wait(lambda:order()[0]=='C');checks['pin_moves_left']=b.state()['tabs'][0]['pinned'];action(80);wait(lambda:not b.state()['tabs'][0]['pinned'])
 mouse_drag(0,3);wait(lambda:order()[-1]=='C');checks['mouse_drag_order']=True
 action(81);wait(lambda:order()[-2]=='C');checks['keyboard_reorder']=True
 action(80);wait(lambda:b.state()['tabs'][0]['pinned']);old=order();mouse_drag(3,0);time.sleep(.4);checks['pin_group_preserved']=order()==old
 action(27);action(42);wait(lambda:b.state()['ui']['settings_section']==2)
 checks['settings_focus_tracks_section']=b.state()['ui']['focused']['id']==42
 action(44);wait(lambda:b.state()['ui']['settings_section']==4);checks['settings_focus_moves_again']=b.state()['ui']['focused']['id']==44
 action(79);target=wait(lambda:next((t for t in b.targets()if 'personalize=1'in t['url']),None));editor=b.page(target['url']);wait(lambda:editor.js('window.quickLinksReady===true'))
 editor.js("document.querySelector('#quick-link-title').value='Моя соцсеть';document.querySelector('#quick-link-url').value='https://example.org/social';document.querySelector('#quick-link-form').requestSubmit();true")
 wait(lambda:js("[...document.querySelectorAll('#quick-links a')].some(a=>a.href==='https://example.org/social')"));checks['add_site_updates_home']=True
 p.call('Page.reload');time.sleep(.4);wait(lambda:js('window.quickLinksReady===true'));checks['quick_link_persists']=js("[...document.querySelectorAll('#quick-links a')].some(a=>a.textContent.includes('Моя соцсеть'))")
 editor.js("document.querySelector('#quick-link-title').value='Bad';document.querySelector('#quick-link-url').value='javascript:alert(1)';document.querySelector('#quick-link-form').dispatchEvent(new Event('submit',{cancelable:true}));true")
 checks['unsafe_link_rejected']=editor.js("!JSON.parse(localStorage.getItem('mayersttly.links.v1')).some(v=>v[0]==='Bad')")
 # A valid small GIF padded after its trailer tests the 50-MiB storage boundary, not decode throughput.
 fixture=work/'large.gif';data=base64.b64decode('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7');fixture.write_bytes(data+b'\0'*(49*1024*1024-len(data)));upload(editor,fixture)
 wait(lambda:editor.js("document.querySelector('#player-background-status').textContent.includes('сохранён')"),30);checks['gif_49mb_stored']=True
 large=work/'too-large.gif';large.write_bytes(data+b'\0'*(51*1024*1024-len(data)));upload(editor,large);wait(lambda:editor.js("document.querySelector('#player-background-status').textContent.includes('50 МБ')"));checks['gif_over_50_rejected']=True
 editor.js("document.querySelector('#player-background-reset').click();true")
 for w,h in [(480,750),(800,600),(1920,1080)]:
  p.call('Emulation.setDeviceMetricsOverride',width=w,height=h,deviceScaleFactor=1,mobile=False);checks['fit_'+str(w)]=js('document.documentElement.scrollWidth<=innerWidth')
 for i in range(10):b.command('new_tab',url=origin+'/overflow-'+str(i))
 checks['pinned_visible_on_overflow_page']=b.state()['ui']['tabs'][0]['button']['drawn']
 # Close/restart the same isolated profile; no private data is touched.
 before=order();saved=b.state()['tabs'];stop.set();b.close();
 stored=json.loads((work/'profile/session.json').read_text());checks['session_order_and_pin_saved']=[t['url'].split('/')[-1]for t in stored['tabs']]==before and stored['tabs'][0]['pinned']
 ready.clear();stop.clear();threading.Thread(target=monitor,daemon=True).start();b=Browser(args.app,work/'restart-run',work/'profile',controlled_foreground=True,extra_args=('--velocity-ui-check=1',));p=b.start();ready.set();checks['session_restored']=order()==before and b.state()['tabs'][0]['pinned'];checks['desktop']=not failures
finally:
 stop.set();b.close();server.shutdown();(out/'checks.json').write_text(json.dumps({'checks':checks,'desktop_failures':failures,'work':str(work)},ensure_ascii=False,indent=2),encoding='utf-8')
print(json.dumps(checks));assert checks and all(checks.values()) and not failures
