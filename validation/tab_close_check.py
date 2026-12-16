"""Close actual native tab buttons and keyboard shortcuts in an isolated profile."""
import sys,time,json,threading,subprocess,argparse
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
args=argparse.ArgumentParser();args.add_argument('--app',type=Path,default=P/'runtime-0.16.0/velocity_cef.exe');args.add_argument('--repro',action='store_true');args=args.parse_args()
out=P/'reports/motion-0.16.0';out.mkdir(parents=True,exist_ok=True)
guard=DesktopGuard();original=subprocess.Popen
class GuardedPopen(original):
 def __init__(self,argv,*a,**kw):
  if isinstance(argv,list) and str(argv[0]).lower().endswith('velocity_cef.exe'):guard.ensure_current()
  super().__init__(argv,*a,**kw)
subprocess.Popen=GuardedPopen
work=P/'work'/('tab-close-'+str(time.time_ns()));b=Browser(args.app,work,work/'profile',extra_args=('--velocity-ui-check=1',));checks={};stop=threading.Event();ready=threading.Event();failures=[]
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
def tab_count(n):return wait(lambda:b.process.poll() is None and len(b.state()['tabs'])==n)

def click_close(index):
 import ctypes as C
 from ctypes import wintypes as W
 u=C.WinDLL('user32');u.SendMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM];u.SendMessageW.restype=W.LPARAM
 handles=[]
 @guard.callback
 def each(hwnd,_):
  pid=W.DWORD();guard.user.GetWindowThreadProcessId(hwnd,C.byref(pid))
  if pid.value==b.process.pid and guard.user.IsWindowVisible(hwnd) and guard.user.GetWindowTextLengthW(hwnd)>0:handles.append(hwnd)
  return True
 guard.user.EnumWindows(each,0);assert handles
 x,y,w,h=b.state()['ui']['tabs'][index]['close']['rect'];point=(int(y+h/2)<<16)|int(x+w/2)
 for message,buttons in [(0x200,0),(0x201,1),(0x202,0)]:u.SendMessageW(handles[0],message,buttons,point)

try:
 p=b.start();ready.set()
 if p.js("!!document.querySelector('#welcome-dialog')"):
  wait(lambda:p.js('window.dashboardReady===true'));p.js("document.querySelector('#welcome-skip').click();true")
 action(6);action(6);tab_count(3)
 if args.repro:
  click_close(2);tab_count(2);checks['active_close_keeps_window']=True
 else:
  # Invoke the real close button for the first (background) tab via UIA, no global input.
  guard.check_owned(b)
  subprocess.run(['powershell.exe','-NoProfile','-File',str(P/'validation/Inspect-DesignUI.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'close-uia-fixed.json'),'-InvokeName','Закрыть вкладку Новая вкладка'],check=True,creationflags=subprocess.CREATE_NO_WINDOW)

  tab_count(2);checks['background_button_close']=True
  click_close(1);tab_count(1);checks['active_mouse_close_keeps_window']=True
  action(8);tab_count(1);checks['last_tab_becomes_new_tab']=b.process.poll() is None
  wait(lambda:len(b.targets())==1)
  action(9);tab_count(2);checks['reopen_closed']=True
  b.command('native_key',key=87,flags=4);tab_count(1);checks['ctrl_w']=True
  action(27);tab_count(2);checks['settings_open']=b.state()['ui']['settings_open']
  action(8);tab_count(1);checks['close_native_settings']=not b.state()['ui']['settings_open']
  for i in range(8):
   action(6);tab_count(2);click_close(1);tab_count(1)
  checks['eight_mouse_close_cycles']=b.process.poll() is None
  import http.server
  class Handler(http.server.BaseHTTPRequestHandler):
   def log_message(self,*_):pass
   def do_GET(self):
    body=b"<!doctype html><title>Unsaved fixture</title><button id='arm'>Edit</button><script>window.fixtureReady=true;arm.onclick=()=>window.onbeforeunload=e=>{e.preventDefault();e.returnValue='';};</script>"
    self.send_response(200);self.send_header('Content-Type','text/html');self.end_headers();self.wfile.write(body)
  server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start()
  url=f'http://127.0.0.1:{server.server_port}/unsaved'
  b.command('new_tab',url=url);tab_count(2);page=b.page(url);wait(lambda:page.js('window.fixtureReady===true'))
  page.js("document.querySelector('#arm').click();true",gesture=True)
  click_close(1);wait(lambda:len(b.state()['prompts'])>0)
  b.command('deny');wait(lambda:not b.state()['prompts']);checks['beforeunload_cancel']=len(b.state()['tabs'])==2 and not b.state()['closing']
  click_close(1);wait(lambda:len(b.state()['prompts'])>0);b.command('allow');tab_count(1)
  checks['beforeunload_allow']=b.process.poll() is None and not b.state()['closing'];server.shutdown()
 checks['desktop']=not failures
finally:
 stop.set();b.close()
 result={'checks':checks,'desktop_failures':failures,'work':str(work),'app':str(args.app),'exit_code':b.process.poll() if b.process else None}
 (out/('repro.json' if args.repro else 'tab-close-checks.json')).write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
print(json.dumps(checks));assert checks and all(checks.values()) and not failures
