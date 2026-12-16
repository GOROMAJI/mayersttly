"""Close actual native tab buttons and keyboard shortcuts in an isolated profile."""
import sys,time,json,threading,subprocess,argparse
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
args=argparse.ArgumentParser();args.add_argument('--app',type=Path,default=P/'runtime-0.18.0/velocity_cef.exe');args.add_argument('--repro',action='store_true');args=args.parse_args()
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


from performance_check import metrics
import http.server,statistics
class Handler(http.server.BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def do_GET(self):
  body=b'<!doctype html><title>Idle fixture</title><script>window.fixtureReady=true</script>';self.send_response(200);self.send_header('Content-Type','text/html');self.end_headers();self.wfile.write(body)
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();rows=[]
try:
 for index,version in enumerate(['0.18.0','0.19.0','0.19.0','0.18.0','0.18.0','0.19.0']):
  ready.clear();folder=P/'work'/('perf19-'+str(time.time_ns()));b=Browser(P/('runtime-'+version)/'velocity_cef.exe',folder,folder/'profile',controlled_foreground=True);p=b.start();ready.set();wait(lambda:p.js('window.dashboardReady&&window.playerReady'))
  p.js("document.querySelector('#welcome-skip').click();motionToggle.checked=false;applyAppearance(true);true")
  # Three JPEG cards exercise the old repeated image-tree rebuilding path.
  p.call('Runtime.evaluate',expression="(async()=>{const image=new Image();image.src='mayersttly.png';await image.decode();const canvas=document.createElement('canvas');canvas.width=512;canvas.height=512;canvas.getContext('2d').drawImage(image,0,0,512,512);const photo=canvas.toDataURL('image/jpeg',.9);localStorage.setItem('mayersttly.dashboard.v1',JSON.stringify({photos:[photo,photo,photo]}));})()",awaitPromise=True,returnByValue=True)
  p.call('Page.reload');time.sleep(.4);wait(lambda:p.js('window.dashboardReady===true'))
  micro=p.js("(()=>{let removed=0;const observer=new MutationObserver(records=>{});const start=performance.now();for(let i=0;i<100;i++)applyAppearance();const elapsed=performance.now()-start;return {milliseconds:elapsed,images:document.querySelectorAll('.photo-item img').length};})()")
  for n in range(12):b.command('new_tab',url=f'http://127.0.0.1:{server.server_port}/{n}')
  b.command('select',index=0);wait(lambda:not p.js('document.hidden'));time.sleep(2)
  result=metrics(b.process,8);row={'version':version,'appearance_100_ms':micro['milliseconds'],'metrics':result};rows.append(row);print({'version':version,'appearance_100_ms':micro['milliseconds'],'cpu':result['cpu_one_core_percent'],'private_mib':result['private_commit_mib']},flush=True);b.close();ready.clear()
 summary={}
 for version in ['0.18.0','0.19.0']:
  subset=[r for r in rows if r['version']==version];summary[version]={'appearance_100_ms':statistics.median(r['appearance_100_ms']for r in subset),'cpu_one_core_percent':statistics.median(r['metrics']['cpu_one_core_percent']for r in subset),'private_commit_mib':statistics.median(r['metrics']['private_commit_mib']for r in subset),'working_set_mib':statistics.median(r['metrics']['working_set_mib']for r in subset)}
 (out/'performance.json').write_text(json.dumps({'method':'Six independent fresh profiles, balanced order, warm OS cache; static home with three JPEG cards and 12 idle local tabs; 8s process-tree measurements after 2s settle; CPU 100%=one logical core, WS double-counts shared pages; separate 100-appearance synchronous microbenchmark, not a browsing speed score.','runs':rows,'median':summary,'desktop_failures':failures},indent=2));print(summary)
finally:
 stop.set();b.close();server.shutdown()
