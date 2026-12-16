"""CEF site checks, using isolated profiles, local fixtures and fake media devices."""
import argparse, http.server, json, socket, ssl, subprocess, threading, time, urllib.request
from pathlib import Path
import websocket

ROOT=Path(__file__).resolve().parents[1]
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*_): pass
    def do_GET(self):
        body=b'<!doctype html><title>Velocity site fixture</title><button id="button">Activate</button><script>window.messages=[];addEventListener("message",e=>messages.push(e.data));</script>'
        self.send_response(200);self.send_header('Content-Type','text/html');self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)

def wait(fn,seconds=12):
    until=time.monotonic()+seconds
    while time.monotonic()<until:
        try:
            value=fn()
            if value:return value
        except (OSError,ValueError,KeyError):pass
        time.sleep(.1)
    raise AssertionError('Condition timed out')

class CDP:
    def __init__(self,url):self.ws=websocket.create_connection(url,timeout=8,suppress_origin=True);self.id=0;self.events=[]
    def call(self,method,**params):
        self.id+=1;self.ws.send(json.dumps(dict(id=self.id,method=method,params=params)))
        while True:
            r=json.loads(self.ws.recv())
            if r.get('id')==self.id:
                if 'error'in r:raise AssertionError(r)
                return r.get('result',{})
            if 'method'in r:
                self.events.append(r)
                if len(self.events)>2000:del self.events[:1000]
    def js(self,expression,gesture=False):
        r=self.call('Runtime.evaluate',expression=expression,returnByValue=True,userGesture=gesture)
        if 'exceptionDetails'in r:raise AssertionError(r)
        return r.get('result',{}).get('value')
    def navigate(self,url):
        self.call('Page.bringToFront');result=self.call('Page.navigate',url=url)
        if result.get('errorText'):raise AssertionError(result)
        wait(lambda:self.js('location.href')==url and self.js('document.readyState')=='complete')

def main():
    p=argparse.ArgumentParser();p.add_argument('--app',type=Path,default=ROOT/'app-sites/velocity_cef.exe');p.add_argument('--output',type=Path,required=True);p.add_argument('--features',default='');p.add_argument('--openssl',default='C:/Program Files/Git/usr/bin/openssl.exe');args=p.parse_args()
    out=args.output.resolve();out.mkdir(parents=True,exist_ok=False);control=out/'control';control.mkdir()
    servers=[];connections=[];process=None;result={}
    def server(tls=False):
        s=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler)
        if tls:
            subprocess.run([args.openssl,'req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(out/'key.pem'),'-out',str(out/'cert.pem'),'-days','1','-subj','/CN=localhost','-addext','subjectAltName=DNS:localhost,IP:127.0.0.1'],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);ctx.load_cert_chain(out/'cert.pem',out/'key.pem');s.socket=ctx.wrap_socket(s.socket,server_side=True)
        threading.Thread(target=s.serve_forever,daemon=True).start();servers.append(s);return s.server_port
    def state():return json.loads((control/'state.json').read_text(encoding='utf-8'))
    def command(action):
        tmp=control/'command.tmp';tmp.write_text(json.dumps({'action':action}));tmp.replace(control/'command.json')
        wait(lambda:not (control/'command.json').exists())
    try:
        port=server();tls=server(True);origin=f'http://127.0.0.1:{port}';alternate=f'http://localhost:{port}'
        sock=socket.socket();sock.bind(('127.0.0.1',0));debug=sock.getsockname()[1];sock.close()
        endpoint=f'http://127.0.0.1:{debug}'
        def targets():
            with urllib.request.urlopen(endpoint+'/json/list',timeout=1)as f:return json.load(f)
        def connect(target):
            c=CDP(target['webSocketDebuggerUrl']);connections.append(c);return c
        with (out/'process.log').open('w',encoding='utf-8')as log:
            cmd=[str(args.app.resolve()),'--velocity-profile='+str(out/'profile'),'--url='+origin+'/page','--velocity-site-check='+str(control),'--remote-debugging-address=127.0.0.1','--remote-debugging-port='+str(debug),'--use-fake-device-for-media-stream']
            if args.features:cmd.append("--enable-features="+args.features)
            process=subprocess.Popen(cmd,stdout=log,stderr=log)
            main=connect(wait(lambda:next((t for t in targets()if t.get('url')==origin+'/page'),None)))
            wait(lambda:state()['tabs']);wait(lambda:main.js('document.readyState')=='complete')
            main.js("window.open('/popup','velocity-test');true",True)
            child=connect(wait(lambda:next((t for t in targets()if t.get('url')==origin+'/popup'),None)))
            wait(lambda:len(state()['tabs'])==2)
            assert child.js('!!window.opener')
            child.js("opener.postMessage('popup-ok',location.origin)")
            wait(lambda:main.js("messages.includes('popup-ok')"))
            result['popup_preserves_opener_and_postmessage']=True
            child.js('window.close()');wait(lambda:len(state()['tabs'])==1)
            main.js("setTimeout(()=>window.open('/blocked','blocked-test'),100)")
            time.sleep(1);assert len(state()['tabs'])==1
            result['unrequested_popup_blocked']=True
            # Audit actual process tokens; do not infer sandboxing from build flags.
            import psutil
            from run import token_details
            audit=[]
            for child_process in psutil.Process(process.pid).children(recursive=True):
                try:
                    arguments=child_process.cmdline();kind=next((x for x in arguments if x.startswith('--type=')),'browser')
                    audit.append(dict(kind=kind,subtype=next((x for x in arguments if x.startswith('--utility-sub-type=')),''),sandbox_type=next((x for x in arguments if x.startswith('--service-sandbox-type=')),''),token=token_details(child_process.pid)))
                except psutil.Error:pass
            renderers=[a for a in audit if a['kind']=='--type=renderer']
            assert renderers and all(a['token'].get('restricted') and a['token'].get('integrity_rid')==0 for a in renderers)
            result['sandbox_audit']=audit
            main.js("window.notificationResult=null;Notification.requestPermission().then(v=>window.notificationResult=v);true",True)
            wait(lambda:state()['prompts']);command('deny');wait(lambda:main.js("window.notificationResult==='denied'"))
            result['notification_permission_denied']=True
            # Deny real getUserMedia request through native callback; no actual hardware.
            probe="window.probe=null;navigator.mediaDevices.getUserMedia({audio:true,video:true}).then(s=>{window.probe={ok:true,tracks:s.getTracks().map(t=>t.kind)};s.getTracks().forEach(t=>t.stop())}).catch(e=>window.probe={ok:false,name:e.name});true"
            main.js(probe,True);wait(lambda:state()['prompts']);command('deny')
            denied=wait(lambda:main.js('window.probe'));assert denied['ok']is False;result['media_denied']=denied
            main.navigate(alternate+'/allow');main.js(probe,True)
            wait(lambda:state()['prompts']);command('allow')
            allowed=wait(lambda:main.js('window.probe'));assert allowed['ok']and sorted(allowed['tracks'])==['audio','video'];result['fake_media_allowed']=allowed
            # Pending prompts are dismissed when leaving the requesting document.
            main.navigate(origin+'/pending');main.js(probe,True);wait(lambda:state()['prompts'])
            main.navigate(alternate+'/new-document');wait(lambda:not state()['prompts']);result['pending_permission_dismissed_on_navigation']=True
            dead=socket.socket();dead.bind(('127.0.0.1',0));dead_port=dead.getsockname()[1];dead.close()
            main.call('Page.navigate',url=f'http://127.0.0.1:{dead_port}/unreachable')
            wait(lambda:state()['notices']);result['connection_error']=state()['notices']
            main.call('Page.navigate',url=f'https://127.0.0.1:{tls}/untrusted')
            wait(lambda:any('Сертификат'in v for v in state()['notices'].values()))
            assert main.js('document.title')!='Velocity site fixture';result['invalid_certificate_blocked']=True
            main.navigate(origin+'/unload');command('focus')
            main.js("document.getElementById('button').click();window.onbeforeunload=e=>{e.preventDefault();e.returnValue='unsaved';return 'unsaved'};true",True)
            command('close_tab');wait(lambda:state()['prompts']);command('deny');wait(lambda:not state()['prompts'])
            assert len(state()['tabs'])==1;result['beforeunload_cancel_keeps_tab']=True
            command('close_tab');wait(lambda:state()['prompts']);command('allow');wait(lambda:any(('home.html'in t['url'] or t['url']=='velocity:newtab')for t in state()['tabs']))
            result['beforeunload_allow_closes_tab']=True
            # Close whole window: close the clean active popup, then cancel unload on remaining tab.
            home=connect(wait(lambda:next((t for t in targets()if 'home.html'in t.get('url','')),None)))
            home.navigate(origin+'/window-unload');command('focus')
            home.js("window.onbeforeunload=e=>{e.preventDefault();e.returnValue='unsaved';return 'unsaved'};true",True)
            home.js("window.open('/clean-popup','clean-popup');true",True);wait(lambda:len(state()['tabs'])==2)
            command('close');wait(lambda:state()['prompts']);command('deny')
            wait(lambda:not state()['prompts'] and not state()['closing'] and len(state()['tabs'])==1)
            assert home.js('document.title')=='Velocity site fixture'
            result['window_close_cancel_restores_remaining_tab']=True
            command('close');wait(lambda:state()['prompts']);command('allow')
            code=process.wait(timeout=15);assert code==0;result['exit_code']=code;result['passed']=True
    finally:
        for c in connections:
            try:c.ws.close()
            except Exception:pass
        if process and process.poll()is None:
            import psutil
            owned=psutil.Process(process.pid);children=owned.children(recursive=True)
            for c in children:
                try:c.terminate()
                except psutil.Error:pass
            process.terminate();process.wait(timeout=8)
        for s in servers:s.shutdown()
        (out/'summary.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(json.dumps(result,ensure_ascii=False,indent=2))
if __name__=='__main__':main()
