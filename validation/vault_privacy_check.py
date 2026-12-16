"""Stage 4A: real CEF contexts, cookies/storage, cache and site rules. Isolated profiles only."""
import sys,time,json,threading,http.server,hashlib,subprocess
from pathlib import Path
PROJECT=Path(__file__).resolve().parents[1];ROOT=PROJECT.parent.parent;sys.path.insert(0,str(PROJECT/'validation'))
from performance_check import Browser
from site_check import wait
out=PROJECT/'reports/stage5-0.10.0';out.mkdir(parents=True,exist_ok=True)
checks=[];counts={}
def check(name,value):
 checks.append({'check':name,'passed':bool(value)});print(name,bool(value),flush=True);assert value,name
class Handler(http.server.BaseHTTPRequestHandler):
 def log_message(self,*a):pass
 def do_GET(self):
  if self.path.startswith('/cache'):
   counts[self.path]=counts.get(self.path,0)+1;body=str(counts[self.path]).encode();self.send_response(200);self.send_header('Cache-Control','public,max-age=3600');self.send_header('Content-Type','text/plain')
  else:
   body=b'<!doctype html><meta charset="utf-8"><title>Privacy fixture</title><h1>Privacy fixture</h1><script>window.fixtureReady=true</script>';self.send_response(200);self.send_header('Content-Type','text/html');self.send_header('Cache-Control','no-store')
  self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();origin=f'http://127.0.0.1:{server.server_port}'
run=ROOT/'work'/f'privacy09-{time.time_ns()}';profile=run/'profile';app=PROJECT/'runtime-0.10.0/velocity_cef.exe';b=Browser(app,run/'launch',profile,extra_args=('--velocity-ui-check=1','--use-fake-device-for-media-stream'))
class WindowControl(Browser):
 def __init__(self,parent,id):
  self.__dict__=dict(parent.__dict__);self.control=parent.control/f'window-{id}';self.sequence=0
 def close(self):self.command('close');wait(lambda:self.state()['closing'] or not self.state()['tabs'])
def js_async(p,expr):
 r=p.call('Runtime.evaluate',expression=expr,awaitPromise=True,returnByValue=True)
 assert 'exceptionDetails'not in r,r
 return r.get('result',{}).get('value')
def capture(name):
 subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(PROJECT/'validation/Capture-TestWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/(name+'.png'))],check=True,timeout=20)
def disk_snapshot():return {n:hashlib.sha256((profile/n).read_bytes()).hexdigest()if(profile/n).exists()else None for n in ['session.json','library.json','appearance.json','site-rules.json']}
result={'passed':False,'checks':checks,'dll_sha256':hashlib.sha256(app.with_name('velocity_cef.dll').read_bytes()).hexdigest()}
try:
 normal=b.start(origin+'/normal');check('normal persistent context',bool(b.state()['context_cache_path'])and not b.state()['private'])
 normal.js("document.cookie='normal=keep;max-age=3600;SameSite=Lax';localStorage.setItem('normal','keep');true")
 b.command('native_action',command=54);wait(lambda:b.state()['ui']['settings_section']==6);check('site controls capture exact origin',b.state()['ui']['settings_open'])
 b.command('native_action',command=59);wait(lambda:b.state()['privacy']['rules'].get(origin)==4);check('camera deny stored',json.loads((profile/'site-rules.json').read_text())[origin]==4)
 # Reload to revoke an existing permission grant, as stated by the UI.
 normal.navigate(origin+'/normal');normal.js("window.mediaResult='pending';navigator.mediaDevices.getUserMedia({video:true}).then(s=>{s.getTracks().forEach(t=>t.stop());mediaResult='allowed'},e=>mediaResult=e.name);true",True)
 wait(lambda:normal.js('mediaResult')!='pending');check('camera blocked without prompt',normal.js('mediaResult')=='NotAllowedError'and not b.state()['prompts'])
 b.command('native_action',command=59);normal.navigate(origin+'/normal');normal.js("window.mediaResult='pending';navigator.mediaDevices.getUserMedia({video:true}).then(s=>{s.getTracks().forEach(t=>t.stop());mediaResult='allowed'},e=>mediaResult=e.name);true",True)
 wait(lambda:b.state()['prompts']);b.command('allow');wait(lambda:normal.js('mediaResult')=='allowed');check('ask mode uses native prompt and fake camera',True)
 # Native settings keeps the captured origin when it is already selected.
 for c in [59,60,61,62]:b.command('native_action',command=c)
 check('four deny rules stored',b.state()['privacy']['rules'].get(origin)==37124)
 b.command('native_action',command=63);check('reset site rules',origin not in b.state()['privacy']['rules'])
 temporary=profile/'site-rules.json.tmp';temporary.mkdir();b.command('native_action',command=59);check('failed rule write rolls back visible and active rule',origin not in b.state()['privacy']['rules']and 'ошибка' in b.state()['privacy']['status']);temporary.rmdir()
 b.command('native_action',command=62);wait(lambda:b.state()['privacy']['rules'].get(origin)==32768)
 normal.navigate(origin+'/normal');normal.js("window.notify='pending';Notification.requestPermission().then(v=>notify=v);true",True);wait(lambda:normal.js('notify')!='pending');check('notification denied without prompt',normal.js('notify')=='denied'and not b.state()['prompts'])
 # Cache tests use the network loader and cacheable responses, without CDP cache disabling.
 first=js_async(normal,"fetch('/cache?normal').then(r=>r.text())");second=js_async(normal,"fetch('/cache?normal').then(r=>r.text())");check('fixture actually uses HTTP cache',first==second and counts['/cache?normal']==1)
 b.command('native_action',command=56);wait(lambda:b.state()['privacy']['dialog']);b.command('native_action',command=58);check('cache clear cancellation keeps cache',js_async(normal,"fetch('/cache?normal').then(r=>r.text())")==first)
 b.command('native_action',command=56);wait(lambda:b.state()['privacy']['dialog']);b.command('native_action',command=57);wait(lambda:not b.state()['privacy']['busy']);check('cache deletion completes',js_async(normal,"fetch('/cache?normal').then(r=>r.text())")!=first)
 b.command('native_action',command=55);wait(lambda:b.state()['privacy']['dialog']);b.command('native_action',command=58);check('cookie clear cancellation keeps login',normal.js("document.cookie.includes('normal=keep')"))
 b.command('native_action',command=55);wait(lambda:b.state()['privacy']['dialog']);b.command('native_action',command=57);wait(lambda:not b.state()['privacy']['busy']);check('cookie deletion completes',normal.js('document.cookie')=='');check('cookie deletion preserves localStorage',normal.js("localStorage.getItem('normal')")== 'keep')
 normal.js("document.cookie='normal=keep;max-age=3600;SameSite=Lax';true")
 b.command('native_action',command=28);time.sleep(1.6);snapshot=disk_snapshot()
 # Ctrl+Shift+N creates a native secondary window in the SAME process, no temp disk profile.
 b.command('focus');b.command('native_action',command=53);pvt=WindowControl(b,2);wait(lambda:pvt.state().get('native'));check('private in-memory context',pvt.state()['private'] and pvt.state()['context_cache_path']=='')
 pvt.command('focus');capture('private-window');pvt.command('native_navigate',url=origin+'/private');wait(lambda:any(t['url']==origin+'/private'for t in b.targets()));private=b.page(origin+'/private');wait(lambda:private.js('window.fixtureReady'))
 check('private cannot read normal cookie or localStorage',private.js("document.cookie===''&&localStorage.getItem('normal')===null"))
 private.js("document.cookie='private=secret;max-age=3600;SameSite=Lax';localStorage.setItem('private','secret');true")
 check('normal cannot read private data',normal.js("!document.cookie.includes('private=')&&localStorage.getItem('private')===null"))
 pvt.command('new_tab',url=origin+'/private-second');private2=b.page(origin+'/private-second');wait(lambda:private2.js('window.fixtureReady'));check('tabs in one private window share context',private2.js("document.cookie.includes('private=secret')&&localStorage.getItem('private')==='secret'"))
 private2.js("window.open('/private-popup');true",True);wait(lambda:any(t['url']==origin+'/private-popup'for t in b.targets()));popup=b.page(origin+'/private-popup');wait(lambda:popup.js('window.fixtureReady'));check('private popup inherits private context',popup.js("document.cookie.includes('private=secret')&&localStorage.getItem('private')==='secret'"))
 pvt.command('native_action',command=29);pvt.command('native_action',command=54);pvt.command('native_action',command=59);check('private rule differs from normal',pvt.state()['privacy']['rules'].get(origin)==4 and b.state()['privacy']['rules'].get(origin)==32768)
 pvt.command('native_action',command=55);pvt.command('native_action',command=57);wait(lambda:not pvt.state()['privacy']['busy']);check('private cookie clear stays in private context',private2.js('document.cookie')==''and normal.js("document.cookie.includes('normal=keep')"))
 private2.js("document.cookie='private=secret;max-age=3600';true");time.sleep(1.3);check('private does not write shell profile files',disk_snapshot()==snapshot)
 check('private history not recorded',all(t.get('url')!=origin+'/private'for t in json.loads((profile/'library.json').read_text())['history']))
 pvt.command('focus');pvt.command('native_action',command=53);pvt2=WindowControl(b,3);wait(lambda:pvt2.state().get('native'));pvt2.command('native_navigate',url=origin+'/private-third');private3=b.page(origin+'/private-third');wait(lambda:private3.js('window.fixtureReady'));check('second private window is independent',private3.js("document.cookie===''&&localStorage.getItem('private')===null")and not pvt2.state()['privacy']['rules'])
 pvt.close();pvt2.command('focus');check('closing one private window keeps other and normal alive',b.process.poll()is None and bool(pvt2.state()['tabs']))
 pvt2.close();b.command('focus');check('closing private windows keeps normal alive',b.process.poll()is None)
 b.command('native_action',command=53);pvt3=WindowControl(b,4);wait(lambda:pvt3.state().get('native'));pvt3.command('native_navigate',url=origin+'/private-reopened');private4=b.page(origin+'/private-reopened');wait(lambda:private4.js('window.fixtureReady'));check('reopened private session has no previous data',private4.js("document.cookie===''&&localStorage.getItem('private')===null"))
 b.command('close');wait(lambda:b.state()['closing']);check('closing normal window keeps private window alive',b.process.poll()is None);pvt3.close();b.process.wait(timeout=15);check('last window shuts down process',b.process.returncode==0)
 # A fresh process with the same isolated normal profile must keep only normal data.
 b=Browser(app,run/'restart',profile,extra_args=('--velocity-ui-check=1',));normal=b.start(origin+'/restart');check('normal cookie persists; private cookie absent after restart',normal.js("document.cookie.includes('normal=keep')&&!document.cookie.includes('private=')"));check('private localStorage absent after restart',normal.js("localStorage.getItem('private')===null&&localStorage.getItem('normal')==='keep'"));check('normal permission rule persists',b.state()['privacy']['rules'].get(origin)==32768)
 b.command('native_action',command=54);b.command('focus');capture('site-data');result['passed']=True
finally:
 try:b.close()
 finally:server.shutdown();(out/'privacy-checks.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
print('Privacy checks passed',len(checks),flush=True)
