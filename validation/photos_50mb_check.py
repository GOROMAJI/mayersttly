"""Close actual native tab buttons and keyboard shortcuts in an isolated profile."""
import sys,time,json,threading,subprocess,argparse
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
args=argparse.ArgumentParser();args.add_argument('--app',type=Path,default=P/'runtime-0.19.3/velocity_cef.exe');args.add_argument('--repro',action='store_true');args.add_argument('--baseline',type=Path);args.add_argument('--bitmap',action='store_true');args=args.parse_args()
out=P/'reports/photos-50mb-0.19.3';out.mkdir(parents=True,exist_ok=True)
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
 started_ps=time.monotonic()
 try:
  subprocess.run(['powershell.exe','-NoProfile','-File',str(P/'validation/Inspect-DesignUI.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'panel-ui.json')],check=True,creationflags=subprocess.CREATE_NO_WINDOW,capture_output=True)
 except subprocess.CalledProcessError as exc:
  def decoded(data):
   try:return data.decode('utf-8')
   except UnicodeDecodeError:return data.decode('cp866',errors='replace')
  print('STAGE2_PS '+json.dumps(dict(command=exc.cmd,exit_code=exc.returncode,
        stdout=decoded(exc.stdout),stderr=decoded(exc.stderr),elapsed=time.monotonic()-started_ps)),file=sys.stderr)
  raise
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
 p=b.start();ready.set();wait(lambda:js('window.dashboardReady&&window.playerReady'));js("document.querySelector('#welcome-skip').click();true")
 b.command('native_action',command=27);b.command('native_action',command=44);b.command('native_action',command=79)
 target=wait(lambda:next((t for t in b.targets()if 'personalize=1'in t['url']),None));editor=b.page(target['url']);wait(lambda:editor.js('window.dashboardReady===true'))
 def photo_upload(path):
  doc=editor.call('DOM.getDocument')['root']['nodeId'];node=editor.call('DOM.querySelector',nodeId=doc,selector='#photo-file')['nodeId'];editor.call('DOM.setFileInputFiles',nodeId=node,files=[str(path)]);wait(lambda:editor.js("!document.querySelector('#add-photo').disabled"))
 # Separate 24MP import before any GIF or tiny thumbnail can warm the decoder.
 from photo_peak import measure
 if args.bitmap:editor.js("window.photoImportBitmapTrial=true")
 peak=measure(b,editor,photo_upload,work,out,args.baseline)
 checks['photo_24mp_import']=True
 if args.baseline:checks['photo_peak_saved_30mb']=peak['meets_target']
 if args.bitmap:editor.js("window.photoImportBitmapTrial=false")
 wait(lambda:editor.js("document.querySelectorAll('.photo-item').length===0"))
 gif=work/'first.gif';gif.write_bytes(base64.b64decode('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7')+b'\0'*(50*1024*1024-42));gif.write_bytes(gif.read_bytes()[:50*1024*1024]);photo_upload(gif)
 wait(lambda:editor.js("document.querySelectorAll('.photo-item').length===1"));checks['gif_50mb_import']=True
 checks['small_settings_record']=editor.js("localStorage.getItem('mayersttly.dashboard.v1').length<250000")
 blob_size=editor.call('Runtime.evaluate',expression="new Promise((resolve,reject)=>{let r=indexedDB.open('mayersttly.photos',1);r.onsuccess=()=>{let db=r.result,t=db.transaction('gifs'),q=t.objectStore('gifs').get(JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photos[0].id);q.onsuccess=()=>{resolve(q.result.size);db.close()};q.onerror=reject};r.onerror=reject})",returnByValue=True,awaitPromise=True)['result']['value']
 checks['stored_blob_50mb']=blob_size==50*1024*1024
 oversized=work/'over.gif';oversized.write_bytes(gif.read_bytes()+b'0'*(1024*1024));photo_upload(oversized)
 checks['over_50mb_rejected']=editor.js("document.querySelectorAll('.photo-item').length===1&&document.querySelector('#widget-status').textContent.includes('50 МБ')")
 gif.write_bytes(base64.b64decode('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7'))
 data=editor.js("(()=>{let c=document.createElement('canvas');c.width=32;c.height=32;let x=c.getContext('2d');x.fillStyle='red';x.fillRect(0,0,32,32);return c.toDataURL('image/jpeg')})()")
 jpg=work/'second.jpg';jpg.write_bytes(base64.b64decode(data.split(',')[1]));photo_upload(jpg)
 wait(lambda:editor.js("document.querySelectorAll('.photo-item').length===2"))
 checks['new_photo_selected_after_gif']=editor.js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photoIndex===1")
 checks['home_updates_after_gif']=js("document.querySelector('#widget-photo').src.startsWith('data:image/jpeg')")
 editor.js("document.querySelectorAll('.photo-choose')[0].click();true");wait(lambda:js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photoIndex===0"));checks['choose_gif']=True
 b.command('select',index=0);wait(lambda:js("document.querySelector('#widget-photo').src.startsWith('blob:')"));checks['large_gif_resumes_on_home']=True
 b.command('select',index=2);wait(lambda:editor.js('!document.hidden'))
 editor.js("document.querySelectorAll('.photo-choose')[1].click();true");wait(lambda:js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photoIndex===1"));checks['choose_photo']=True
 photo_upload(gif);wait(lambda:editor.js("document.querySelectorAll('.photo-item').length===3"));checks['third_import']=editor.js("JSON.parse(localStorage.getItem('mayersttly.dashboard.v1')).photoIndex===2")
 editor.call('Page.reload');wait(lambda:editor.js('window.dashboardReady===true'));checks['selection_survives_reload']=editor.js("document.querySelectorAll('.photo-choose')[2].getAttribute('aria-pressed')==='true'")
 editor.js("document.querySelector('[aria-label=\"Удалить фотографию 1\"]').click();true");wait(lambda:editor.js("document.querySelectorAll('.photo-item').length===2"));photo_upload(jpg);wait(lambda:editor.js("document.querySelectorAll('.photo-item').length===3"));checks['remove_then_import']=True
 # Verify compatibility with the legacy inline GIF format in an isolated profile.
 editor.js("(()=>{let c=JSON.parse(localStorage.getItem('mayersttly.dashboard.v1'));let poster=typeof c.photos[2]==='string'?c.photos[2]:c.photos[2].poster;c.photos=[{type:'gif',data:'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7',poster}];c.photoIndex=0;localStorage.setItem('mayersttly.dashboard.v1',JSON.stringify(c));return true})()")
 editor.call('Page.reload');wait(lambda:editor.js('window.dashboardReady===true'));checks['legacy_gif_preserved']=editor.js("document.querySelectorAll('.photo-item').length===1")
 checks['desktop']=not failures
finally:
 stop.set();b.close();server.shutdown();(out/'checks.json').write_text(json.dumps({'checks':checks,'desktop_failures':failures,'work':str(work)},ensure_ascii=False,indent=2),encoding='utf-8')
print(json.dumps(checks));assert checks and all(checks.values()) and not failures
