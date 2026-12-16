import sys,time,json,threading,http.server
from pathlib import Path
PROJECT=Path(__file__).resolve().parents[1];R=PROJECT.parent.parent;sys.path.insert(0,str(PROJECT/'validation'))
from performance_check import Browser
from site_check import wait
out=PROJECT/'reports/stage3-0.8.0';checks=[]
def check(n,v):checks.append({'check':n,'passed':bool(v)});assert v,n
class Handler(http.server.BaseHTTPRequestHandler):
 def log_message(self,*a):pass
 def do_GET(self):
  body=b'<!doctype html><title>Local boundary fixture</title><script>window.fixtureReady=true</script>'
  self.send_response(200);self.send_header('Content-Type','text/html');self.end_headers();self.wfile.write(body)
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();origin=f'http://127.0.0.1:{server.server_port}/'
run=R/'work'/f'boundaries08-{time.time_ns()}';app=PROJECT/'runtime-0.8.0/velocity_cef.exe';b=Browser(app,run/'web',run/'web-profile',extra_args=('--velocity-ui-check=1',))
try:
 p=b.start(origin);p.js("window.open('mayersttly://settings','internal-test');true",True);time.sleep(.7)
 check('Web popup cannot open native settings',len(b.state()['tabs'])==1 and not b.state()['ui']['settings_open'])
 p.js("location.href='mayersttly://settings';true",True);time.sleep(.7)
 check('Web navigation cannot impersonate native URL',p.js('location.href')==origin and b.state()['tabs'][0]['url']==origin)
 b.command('native_action',command=27);check('Browser action opens native settings',b.state()['ui']['settings_open']);b.close()
 profile=run/'tabs-profile';profile.mkdir();(profile/'session.json').write_text(json.dumps({'version':1,'engine':'google','active':31,'tabs':[{'url':'velocity:newtab','title':'Очень длинное название страницы · '+str(i)} for i in range(32)]}),encoding='utf-8')
 b=Browser(app,run/'overflow',profile,extra_args=('--velocity-ui-check=1',));p=b.start();check('32 restored tabs lazy',len(b.state()['tabs'])==32 and b.state()['resident_views']==1)
 for width in [800,1000,1280,1440,1700]:
  b.command('resize',width=width,height=820);b.command('select',index=0);time.sleep(.15);state=b.state();visible=[t for t in state['ui']['tabs']if t['button']['drawn']]
  check(str(width)+' tab widths bounded',all(0<t['button']['rect'][2]<=220 for t in visible))
  check(str(width)+' tab controls inside window',all(t[k]['rect'][0]>=0 and t[k]['rect'][0]+t[k]['rect'][2]<=state['native']['client'][0] for t in visible for k in ['button','close']))
  b.command('native_key',key=9,flags=4);wait(lambda:b.state()['active']!=state['active']);check(str(width)+' Ctrl+Tab switches',True)
 b.command('native_key',key=84,flags=4);check('Tab limit remains 32',len(b.state()['tabs'])==32)
 b.command('select',index=31);time.sleep(.15);check('Last tab visible',next(t for t in b.state()['ui']['tabs']if t['id']==b.state()['active'])['button']['drawn'])
 (out/'boundaries.json').write_text(json.dumps({'passed':True,'checks':checks},ensure_ascii=False,indent=2),encoding='utf-8');print('Boundary checks passed',len(checks),flush=True)
finally:b.close();server.shutdown()
