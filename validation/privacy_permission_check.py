import sys,time,json,threading,http.server
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from performance_check import Browser
from site_check import wait
class Handler(http.server.BaseHTTPRequestHandler):
 def log_message(self,*a):pass
 def do_GET(self):
  body=b'<!doctype html><title>Permission fixture</title><script>window.fixtureReady=true</script>';self.send_response(200);self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();origin=f'http://127.0.0.1:{server.server_port}'
d=P.parent.parent/'work'/f'permission09-{time.time_ns()}';b=Browser(P/'runtime-0.9.0/velocity_cef.exe',d,d/'profile',extra_args=('--use-fake-device-for-media-stream',));checks=[]
def check(n,v):checks.append({'check':n,'passed':bool(v)});assert v,n
try:
 p=b.start(origin+'/');b.command('native_action',command=54)
 for c in [60,61]:b.command('native_action',command=c)
 b.command('select',index=0);b.command('focus');wait(lambda:p.js("document.visibilityState==='visible'"))
 p.js("window.audioResult='pending';navigator.mediaDevices.getUserMedia({audio:true}).then(s=>{s.getTracks().forEach(t=>t.stop());audioResult='allowed'},e=>audioResult=e.name);true",True);wait(lambda:p.js('audioResult')!='pending');check('microphone denied without prompt',p.js('audioResult')=='NotAllowedError'and not b.state()['prompts'])
 p.js("window.geoResult='pending';navigator.geolocation.getCurrentPosition(p=>geoResult='allowed',e=>geoResult=e.code,{timeout:3000});true",True);wait(lambda:p.js('geoResult')!='pending');check('geolocation denied without prompt',p.js('geoResult')==1 and not b.state()['prompts'])
 p.js("window.videoResult='pending';navigator.mediaDevices.getUserMedia({video:true}).then(s=>{s.getTracks().forEach(t=>t.stop());videoResult='allowed'},e=>videoResult=e.name);true",True);wait(lambda:b.state()['prompts']);b.command('native_action',command=59);wait(lambda:p.js('videoResult')!='pending');wait(lambda:not b.state()['prompts']);check('changing rule cancels pending camera prompt',p.js('videoResult')=='NotAllowedError')
finally:
 b.close();server.shutdown();(P/'reports/stage4-0.9.0/permission-checks.json').write_text(json.dumps({'passed':len(checks)==3 and all(c['passed']for c in checks),'checks':checks},ensure_ascii=False,indent=2))
print('Additional permission checks passed',len(checks),flush=True)
