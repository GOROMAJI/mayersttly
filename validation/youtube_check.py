"""Close actual native tab buttons and keyboard shortcuts in an isolated profile."""
import sys,time,json,threading,subprocess,argparse
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
args=argparse.ArgumentParser();args.add_argument('--app',type=Path,default=P/'runtime-0.19.1/velocity_cef.exe');args.add_argument('--repro',action='store_true');args=args.parse_args()
out=P/'reports/youtube-0.19.1';out.mkdir(parents=True,exist_ok=True)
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

try:
 p=b.start();ready.set();wait(lambda:p.js('window.dashboardReady&&window.playerReady&&window.quickLinksReady'))
 p.js("document.querySelector('#welcome-skip').click();true")
 checks['only_youtube_music_offered']=p.js("JSON.stringify([...document.querySelectorAll('#player-services a')].map(a=>a.href))===JSON.stringify(['https://music.youtube.com/'])")
 checks['youtube_hint']=p.js("document.querySelector('#player-artist').textContent==='Открой YouTube Music и включи музыку'")
 checks['player_controls_present']=p.js("['player-toggle','player-next','player-previous','player-open'].every(id=>Boolean(document.getElementById(id)))")
 checks['yandex_search_preserved']=p.js("document.querySelector('#engine')!==null")
 checks['desktop']=not failures
finally:
 stop.set();b.close();(out/'checks.json').write_text(json.dumps({'checks':checks,'desktop_failures':failures},ensure_ascii=False,indent=2),encoding='utf-8')
print(json.dumps(checks));assert checks and all(checks.values()) and not failures
