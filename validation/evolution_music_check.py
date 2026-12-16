"""Close actual native tab buttons and keyboard shortcuts in an isolated profile."""
import sys,time,json,threading,subprocess,argparse
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
args=argparse.ArgumentParser();args.add_argument('--app',type=Path,default=P/'runtime-0.19.0/velocity_cef.exe');args.add_argument('--repro',action='store_true');args=args.parse_args()
out=P/'reports/evolution-music-0.19.0';out.mkdir(parents=True,exist_ok=True)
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

import http.server,io,wave,base64
class Handler(http.server.BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def do_GET(self):
  path=self.path.split('?')[0]
  if path=='/tone.wav':
   buffer=io.BytesIO()
   with wave.open(buffer,'wb')as wav:wav.setnchannels(1);wav.setsampwidth(2);wav.setframerate(8000);wav.writeframes(b'\0\0'*8000*30)
   content=buffer.getvalue();kind='audio/wav'
  elif path=='/cover.png':content=(P/'assets/mayersttly.png').read_bytes();kind='image/png'
  elif path.endswith('.js'):
   title='Night drive' if path=='/a.js' else 'Quiet sky'
   content=("window.fixtureReady=true;const audio=document.querySelector('audio');audio.volume=0;let index=0;function meta(){navigator.mediaSession.metadata=new MediaMetadata({title:"+json.dumps(title)+"+' '+index,artist:'Mayer test artist',album:'Local fixture',artwork:[{src:location.origin+'/cover.png',sizes:'256x256',type:'image/png'}]});}meta();for(const [action,handler]of Object.entries({play:()=>audio.play(),pause:()=>audio.pause(),nexttrack:()=>{index++;meta();},previoustrack:()=>{index--;meta();}}))navigator.mediaSession.setActionHandler(action,handler);audio.onplay=()=>navigator.mediaSession.playbackState='playing';audio.onpause=()=>navigator.mediaSession.playbackState='paused';document.querySelector('button').onclick=()=>audio.play();").encode();kind='text/javascript'
   if path=='/plain.js':content=b"window.fixtureReady=true;const audio=document.querySelector('audio');audio.volume=0;document.querySelector('button').onclick=()=>audio.play();"
  else:
   route='plain' if path=='/plain' else 'b' if path=='/b' else 'a';content=(f'<!doctype html><title>Fixture {route}</title><audio src="/tone.wav" loop></audio><button>Play silent fixture</button><script src="/{route}.js"></script>').encode();kind='text/html'
  self.send_response(200);self.send_header('Content-Type',kind);self.send_header('Content-Length',str(len(content)));self.send_header('Content-Security-Policy',"default-src 'self'; script-src 'self'; media-src 'self'; img-src 'self'");self.end_headers();self.wfile.write(content)
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();origin=f'http://127.0.0.1:{server.server_port}'
def js(s):return p.js(s)
def select(i):b.command('select',index=i)
def upload(page,path):
 root=page.call('DOM.getDocument')['root']['nodeId'];node=page.call('DOM.querySelector',nodeId=root,selector='#player-background-file')['nodeId'];page.call('DOM.setFileInputFiles',nodeId=node,files=[str(path)])
def shot(page,name):(out/(name+'.png')).write_bytes(base64.b64decode(page.call('Page.captureScreenshot',format='png')['data']))
try:
 p=b.start();(work/'animated-fixture.gif').write_bytes(base64.b64decode('R0lGODlheABkAIEAANWTpREUHAAAAAAAACH/C05FVFNDQVBFMi4wAwEAAAAh+QQAEgAAACwAAAAAeABkAAAI/wADCBxIsKDBgwgTKlzIsKHDhxAjSpxIsaLFixgzatzIsaPHjyBDihxJsqTJkyhTqlzJsqXLlzBjypxJs6bNmzhz6tzZEoDPn0CDCh1KtKjRo0iJikzKtKnTp0eXQp1KtepQqVazam2KdavXr0G7gh27VSzZs1TNol3LNSTbt0/Vwp0rVC7duwDs4p2rd+/bvn7XAg58djDhsYYPf02suKzbxnQZQ7YqeXLax5bZVs4cFzPnwp4/Iw4tejHp0o5Boia7ebXR1q6Vno59WTXt1B9v4/aoWyvs3j5/Axfem7hu47eR01Yem7lr56uho5Zemrpo65+xc9aembtl75PBQ1IW35i8YvOH0RNWH5i9X/d74eOVf5d+5NnAmdrniz8/0v1wAfhXf/69RmCBstmGoFMCasbTgxBGKOGEFFZo4YUYZqjhhhx26OGHIIYo4ogkThgQACH5BAESAAIALA8ADwBWAEcAgYO4qBEUHAAAAAAAAAiAAAEIHEiwoMGDCBMqXMiwocOHECNKnEixosWLGDNq3Mixo8ePIEOKHEmypMmTKFOqXMmypcuXMGPKnEmzps2bOHPq3Mmzp8+fQIMKHUq0qNGjSJMqXcq0qdOnUKNKnUq1qtWrWLNq3cq1q9evYMOKHUu2rNmzaNOqXcu2rVsAAQEAOw=='));ready.set();wait(lambda:js('window.dashboardReady&&window.playerReady'));js("document.querySelector('#welcome-skip').click();true")
 checks['unneeded_captions_removed']=js("!document.body.textContent.includes('little moments')&&!document.querySelector('#player-note')")
 checks['home_only_bridge']=js("typeof mayerPlayer==='function'")
 b.command('new_tab',url=origin+'/a');a=b.page(origin+'/a');wait(lambda:a.js('window.fixtureReady===true'))
 checks['web_has_no_bridge']=a.js("typeof mayerPlayer==='undefined'")
 a.js("document.querySelector('button').click();true",gesture=True);wait(lambda:a.js("!document.querySelector('audio').paused"));action(23)
 select(0);wait(lambda:not js('document.hidden'));js("mayerPlayer('snapshot');true")
 wait(lambda:js("document.querySelector('#player-title').textContent==='Night drive 0'"))
 checks['real_tab_metadata']=js("document.querySelector('#player-artist').textContent==='Mayer test artist'")
 wait(lambda:js("document.querySelector('#player-cover').complete&&document.querySelector('#player-cover').naturalWidth>0"));checks['cover']=True
 checks['media_actions']=js("!document.querySelector('#player-next').disabled&&!document.querySelector('#player-previous').disabled&&!document.querySelector('#player-toggle').disabled")
 js("document.querySelector('#player-next').click();true");wait(lambda:js("document.querySelector('#player-title').textContent==='Night drive 1'"));checks['next_track']=True
 js("document.querySelector('#player-previous').click();true");wait(lambda:js("document.querySelector('#player-title').textContent==='Night drive 0'"));checks['previous_track']=True
 js("document.querySelector('#player-toggle').click();true");wait(lambda:a.js("document.querySelector('audio').paused"));wait(lambda:js("document.querySelector('#player-toggle').getAttribute('aria-label')==='Воспроизвести'"));checks['pause']=True
 js("document.querySelector('#player-toggle').click();true");wait(lambda:a.js("!document.querySelector('audio').paused"));checks['resume']=True
 b.command('new_tab',url=origin+'/b');second=b.page(origin+'/b');wait(lambda:second.js('window.fixtureReady===true'));second.js("document.querySelector('button').click();true",gesture=True)
 select(0);wait(lambda:js("document.querySelector('#player-source').options.length===2"))
 js("const select=document.querySelector('#player-source');select.value=select.options[1].value;select.dispatchEvent(new Event('change'));true")
 checks['multiple_services']=js("document.querySelector('#player-title').textContent==='Quiet sky 0'")
 js("document.querySelector('#player-open').click();true");wait(lambda:second.js('!document.hidden'));checks['open_source_tab']=True;select(0)
 action(21);wait(lambda:b.state()['ui']['library']['open'])
 subprocess.run(['powershell.exe','-NoProfile','-File',str(P/'validation/Capture-OwnWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'library.png')],check=True,creationflags=subprocess.CREATE_NO_WINDOW,capture_output=True)
 subprocess.run(['powershell.exe','-NoProfile','-File',str(P/'validation/Inspect-DesignUI.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'library-ui.json')],check=True,creationflags=subprocess.CREATE_NO_WINDOW,capture_output=True)
 ui=json.loads((out/'library-ui.json').read_text(encoding='utf-8-sig'));checks['library_heading_visible']=any(row['name']=='Сохранённое' and row['rect'][2]>200 for row in ui)
 checks['bookmark_card']=any('Fixture' in row for row in b.state()['ui']['library']['rows']);panel_click()
 for mode in [20,21,22]:action(mode);wait(lambda:b.state()['ui']['library']['open']);panel_click()
 checks['three_panel_crosses']=b.process.poll() is None
 action(79);wait(lambda:len(b.state()['tabs'])==4);target=wait(lambda:next((t for t in b.targets()if 'personalize=1' in t['url']),None));editor=b.page(target['url']);wait(lambda:editor.js('window.playerReady===true'))
 upload(editor,P/'assets/feature-tour.webm');wait(lambda:editor.js("document.querySelector('#player-background-status').textContent.includes('сохранён')"))
 select(0);wait(lambda:js("!document.querySelector('#player-bg-video').paused&&document.querySelector('#player-bg-video').src.startsWith('blob:')"))
 checks['video_banner']=js("document.querySelector('#player-bg-video').muted")
 js("motionToggle.checked=false;applyAppearance(true);true")
 checks['static_video_poster']=js("document.querySelector('#player-bg-video').paused&&document.querySelector('#player-bg-video').hidden&&document.querySelector('#player-bg-image').src.startsWith('data:image/jpeg;')")
 js("motionToggle.checked=true;applyAppearance(true);true");wait(lambda:js("!document.querySelector('#player-bg-video').paused"))
 select(3);wait(lambda:js('document.hidden'));checks['hidden_pauses_video']=js("document.querySelector('#player-bg-video').paused&&document.querySelector('#player-bg-video').getAttribute('src')===null")
 upload(editor,work/'animated-fixture.gif');wait(lambda:editor.js("document.querySelector('#player-background-status').textContent.includes('animated-fixture.gif')"))
 select(0);wait(lambda:js("document.querySelector('#player-bg-image').src.startsWith('blob:')"));checks['gif_banner']=True
 p.call('Page.reload');time.sleep(.4);wait(lambda:js('window.playerReady===true'));wait(lambda:js("document.querySelector('#player-bg-image').src.startsWith('blob:')"));checks['banner_persists']=True
 p.call('Emulation.setEmulatedMedia',features=[{'name':'prefers-reduced-motion','value':'reduce'}]);wait(lambda:js("document.querySelector('#player-bg-image').src.startsWith('data:image/jpeg;')"));checks['reduced_motion_poster']=True;p.call('Emulation.setEmulatedMedia',features=[])
 select(3);bad=work/'bad-banner.txt';bad.write_text('fixture');upload(editor,bad);wait(lambda:editor.js("document.querySelector('#player-background-status').textContent.includes('Выбери')"));checks['invalid_banner_rejected']=True
 editor.js("document.querySelector('#player-enabled').click();true");wait(lambda:js("document.querySelector('#music-widget').hidden"));checks['settings_can_hide']=True
 editor.js("document.querySelector('#player-enabled').click();true");wait(lambda:js("!document.querySelector('#music-widget').hidden"));checks['settings_can_show']=True
 select(0);time.sleep(2);shot(p,'player')
 for w,h in [(480,750),(800,600),(1920,1080)]:
  p.call('Emulation.setDeviceMetricsOverride',width=w,height=h,deviceScaleFactor=1,mobile=False);checks['fit_'+str(w)]=js('document.documentElement.scrollWidth<=innerWidth')
 select(3);editor.js("document.querySelector('#player-background-reset').click();true");wait(lambda:editor.js("document.querySelector('#player-background-status').textContent.includes('сброшен')"));select(0);wait(lambda:js("document.querySelector('#player-bg-image').getAttribute('src')===null"));checks['reset_banner']=True
 select(2);action(8);select(1);action(8);select(0);wait(lambda:js("document.querySelector('#player-title').textContent==='Твой саундтрек'"));checks['closed_sources_removed']=True
 b.command('new_tab',url=origin+'/plain');plain=b.page(origin+'/plain');wait(lambda:plain.js('window.fixtureReady===true'));plain.js("document.querySelector('button').click();true",gesture=True);select(0)
 wait(lambda:js("document.querySelector('#player-title').textContent==='Fixture plain'"));checks['html_audio_fallback']=js("!document.querySelector('#player-toggle').disabled&&document.querySelector('#player-next').disabled&&document.querySelector('#player-previous').disabled")
 js("document.querySelector('#player-toggle').click();true");wait(lambda:plain.js("document.querySelector('audio').paused"));checks['fallback_pause']=True
 checks['desktop']=not failures
finally:
 stop.set();b.close();server.shutdown();(out/'checks.json').write_text(json.dumps({'checks':checks,'desktop_failures':failures,'work':str(work)},ensure_ascii=False,indent=2),encoding='utf-8')
print(json.dumps(checks));assert checks and all(checks.values()) and not failures
