"""Validate built CEF app with isolated profiles; never touches Chrome/Edge data."""
import ctypes, functools, http.server, json, statistics, subprocess, threading, time, urllib.request
from ctypes import wintypes
from pathlib import Path
from baseline_support import Browser, Handler, controlled, sites, free_port, now, FEATURES
from probes_source import PROBES
from playwright.sync_api import sync_playwright
import psutil
import websocket

ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'reports/migration-final'
FIXTURES=Path(__file__).resolve().parent/'fixtures'

def token_details(pid):
    kernel=ctypes.WinDLL('kernel32',use_last_error=True);adv=ctypes.WinDLL('advapi32',use_last_error=True)
    kernel.OpenProcess.argtypes=[wintypes.DWORD,wintypes.BOOL,wintypes.DWORD];kernel.OpenProcess.restype=wintypes.HANDLE
    kernel.CloseHandle.argtypes=[wintypes.HANDLE]
    adv.OpenProcessToken.argtypes=[wintypes.HANDLE,wintypes.DWORD,ctypes.POINTER(wintypes.HANDLE)]
    adv.GetTokenInformation.argtypes=[wintypes.HANDLE,ctypes.c_int,ctypes.c_void_p,wintypes.DWORD,ctypes.POINTER(wintypes.DWORD)]
    adv.GetSidSubAuthorityCount.argtypes=[ctypes.c_void_p];adv.GetSidSubAuthorityCount.restype=ctypes.POINTER(ctypes.c_ubyte)
    adv.GetSidSubAuthority.argtypes=[ctypes.c_void_p,wintypes.DWORD];adv.GetSidSubAuthority.restype=ctypes.POINTER(wintypes.DWORD)
    adv.IsTokenRestricted.argtypes=[wintypes.HANDLE];adv.IsTokenRestricted.restype=wintypes.BOOL
    process=kernel.OpenProcess(0x1000,False,pid);token=wintypes.HANDLE()
    if not process:return {'error':'OpenProcess','winerror':ctypes.get_last_error()}
    try:
        if not adv.OpenProcessToken(process,8,ctypes.byref(token)):return {'error':'OpenProcessToken','winerror':ctypes.get_last_error()}
        try:
            needed=wintypes.DWORD();adv.GetTokenInformation(token,25,None,0,ctypes.byref(needed))
            buffer=ctypes.create_string_buffer(needed.value)
            if not adv.GetTokenInformation(token,25,buffer,len(buffer),ctypes.byref(needed)):return {'error':'integrity','winerror':ctypes.get_last_error()}
            sid=ctypes.cast(buffer,ctypes.POINTER(ctypes.c_void_p))[0]
            count=adv.GetSidSubAuthorityCount(sid)[0];integrity=adv.GetSidSubAuthority(sid,count-1)[0]
            app=wintypes.DWORD();size=wintypes.DWORD()
            has_app=bool(adv.GetTokenInformation(token,29,ctypes.byref(app),4,ctypes.byref(size)))
            return {'integrity_rid':integrity,'integrity':{0:'untrusted',4096:'low',8192:'medium',12288:'high'}.get(integrity,str(integrity)), 'restricted':bool(adv.IsTokenRestricted(token)), 'app_container':bool(app.value) if has_app else None}
        finally:kernel.CloseHandle(token)
    finally:kernel.CloseHandle(process)

class CefBrowser(Browser):
    def __init__(self,directory,pw,profile=None):
        super().__init__('cef',directory,pw)
        self.profile=profile or directory/'profile'
    def start(self,initial):
        self.log=(self.directory/'process.log').open('w',encoding='utf-8');self.port=free_port()
        command=[str(ROOT/'app/velocity_cef.exe'),'--velocity-profile='+str(self.profile),'--url='+initial,'--remote-debugging-address=127.0.0.1','--remote-debugging-port='+str(self.port)]
        self.command=command;start=time.perf_counter()
        self.process=subprocess.Popen(command,stdout=self.log,stderr=self.log,creationflags=0x08000000)
        deadline=time.monotonic()+35
        while True:
            try:
                with urllib.request.urlopen(f'http://127.0.0.1:{self.port}/json/version',timeout=1) as response:version=json.load(response)
                break
            except OSError:
                self.processes()
                if time.monotonic()>deadline or self.process.poll() is not None:raise RuntimeError('CEF debugging endpoint unavailable; no policy override attempted')
                time.sleep(.1)
        self.connection=self.pw.chromium.connect_over_cdp(version['webSocketDebuggerUrl'],timeout=25000)
        self.context=self.connection.contexts[0]
        discovery=self.connection.new_browser_cdp_session()
        while not any(p.url==initial for p in self.context.pages):
            if time.monotonic()>deadline:raise RuntimeError('Initial CEF page did not appear')
            discovery.send('Target.getTargets')
            time.sleep(.1)
        discovery.detach()
        self.page=next(p for p in self.context.pages if p.url==initial)
        self.page.set_default_timeout(15000);self.page.set_default_navigation_timeout(25000)
        self.wait("window.fixtureReady===true && document.readyState==='complete' && location.href === "+json.dumps(initial),25)
        self.startup_ms=(time.perf_counter()-start)*1000
        self.page.set_viewport_size({'width':1280,'height':720})
        self.details={'command':command,'version':version,'viewport':self.js('({width:innerWidth,height:innerHeight})'),'user_agent':self.js('navigator.userAgent'),'startup_automation_ready_ms':self.startup_ms}
        return self
    def sandbox(self):
        evidence=[]
        for process in self.processes():
            try:
                args=process.cmdline();kind=next((a[7:] for a in args if a.startswith('--type=')),'browser')
                evidence.append({'pid':process.pid,'kind':kind,'no_sandbox_switch':any(a=='--no-sandbox' for a in args),'token':token_details(process.pid)})
            except psutil.Error:pass
        return evidence
    def close(self):
        self.shutdown_graceful=False
        try:
            if hasattr(self,'context'):
                for page in list(self.context.pages):
                    try:page.close()
                    except Exception:pass
            if self.process:
                self.process.wait(timeout=5);self.shutdown_graceful=True
        except Exception:pass
        super().close()

# CEF's Target.createTarget omits context bookkeeping expected by Playwright.
# Use CEF's own DevTools HTTP page endpoints and per-target CDP websockets instead.
class RawCefBrowser(CefBrowser):
    def http(self,path,method='GET'):
        request=urllib.request.Request(f'http://127.0.0.1:{self.port}'+path,method=method)
        with urllib.request.urlopen(request,timeout=5) as response:
            data=response.read().decode()
            try:return json.loads(data)
            except json.JSONDecodeError:return data
    def send(self,method,params=None):
        self.message_id+=1;identifier=self.message_id
        connection=self.sockets.get(self.current)
        if connection is None:
            target=next(t for t in self.http('/json/list') if t['id']==self.current)
            connection=websocket.create_connection(target['webSocketDebuggerUrl'],timeout=30,suppress_origin=True)
            self.sockets[self.current]=connection
        connection.send(json.dumps({'id':identifier,'method':method,'params':params or {}}))
        while True:
            message=json.loads(connection.recv())
            if message.get('id')==identifier:
                if 'error' in message:raise RuntimeError(str(message['error']))
                return message.get('result',{})
    def start(self,initial):
        self.log=(self.directory/'process.log').open('w',encoding='utf-8');self.port=free_port();self.sockets={};self.order=[];self.message_id=0
        self.command=[str(ROOT/'app/velocity_cef.exe'),'--velocity-profile='+str(self.profile),'--url='+initial,'--remote-debugging-address=127.0.0.1','--remote-debugging-port='+str(self.port)]
        started=time.perf_counter();self.process=subprocess.Popen(self.command,stdout=self.log,stderr=self.log,creationflags=0x08000000)
        deadline=time.monotonic()+35
        while True:
            try:
                version=self.http('/json/version');targets=self.http('/json/list')
                target=next(t for t in targets if t['type']=='page' and t['url']==initial)
                self.current=target['id'];self.order=[self.current];break
            except (OSError,StopIteration):
                self.processes()
                if time.monotonic()>deadline or self.process.poll() is not None:raise RuntimeError('CEF initial target not ready')
                time.sleep(.1)
        self.wait("window.fixtureReady===true && document.readyState==='complete' && location.href === "+json.dumps(initial),25)
        self.startup_ms=(time.perf_counter()-started)*1000
        self.send('Emulation.setDeviceMetricsOverride',{'width':1280,'height':720,'deviceScaleFactor':1,'mobile':False})
        self.details={'command':self.command,'version':version,'viewport':self.js('({width:innerWidth,height:innerHeight})'),'user_agent':self.js('navigator.userAgent'),'startup_automation_ready_ms':self.startup_ms}
        return self
    def js(self,expression):
        result=self.send('Runtime.evaluate',{'expression':expression,'returnByValue':True,'awaitPromise':True,'userGesture':True})
        if 'exceptionDetails' in result:raise RuntimeError(str(result['exceptionDetails']))
        return result['result'].get('value')
    def goto(self,url):
        result=self.send('Page.navigate',{'url':url})
        if result.get('errorText'):raise RuntimeError(result['errorText'])
        deadline=time.monotonic()+25
        while True:
            try:
                frame=self.send('Page.getFrameTree')['frameTree']['frame']
                committed=not result.get('loaderId') or frame.get('loaderId')==result['loaderId']
                if committed and self.js("document.readyState==='complete'"):return
            except RuntimeError:pass
            if time.monotonic()>deadline:raise TimeoutError('Document did not complete navigation: '+url)
            time.sleep(.1)
    def handles(self):
        active={t['id'] for t in self.http('/json/list') if t['type']=='page'}
        return [identifier for identifier in self.order if identifier in active]
    def select(self,handle):
        self.current=handle;self.http('/json/activate/'+handle)
    def new_tab(self,url):
        target=self.http('/json/new?'+url,'PUT');self.current=target['id'];self.order.append(self.current)
        self.send('Emulation.setDeviceMetricsOverride',{'width':1280,'height':720,'deviceScaleFactor':1,'mobile':False})
        self.wait("window.fixtureReady===true && document.readyState==='complete' && location.href === "+json.dumps(url),25)
    def close_tab(self,handle):
        connection=self.sockets.pop(handle,None)
        if connection:connection.close()
        self.http('/json/close/'+handle)
        deadline=time.monotonic()+5
        while handle in self.handles():
            if time.monotonic()>deadline:raise TimeoutError('Target did not close')
            time.sleep(.05)
    def screenshot(self,path):
        import base64
        path.write_bytes(base64.b64decode(self.send('Page.captureScreenshot',{'format':'png'})['data']))
    def close(self):
        self.shutdown_graceful=False
        try:
            targets=self.http('/json/list')
            for target in reversed(targets):
                if target['type']=='page':
                    try:self.http('/json/close/'+target['id'])
                    except Exception:pass
            self.process.wait(timeout=5);self.shutdown_graceful=True
        except Exception:pass
        for connection in getattr(self,'sockets',{}).values():
            try:connection.close()
            except Exception:pass
        Browser.close(self)

CefBrowser=RawCefBrowser

def main():
    global OUT
    import argparse
    parser=argparse.ArgumentParser();parser.add_argument('--output',type=Path,default=OUT)
    args=parser.parse_args();OUT=args.output.resolve()
    OUT.mkdir(parents=True,exist_ok=True)
    if (OUT/'results.json').exists():raise RuntimeError('Preserve original results; choose a fresh report directory in source before rerun')
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(Handler,directory=str(FIXTURES)))
    threading.Thread(target=server.serve_forever,daemon=True).start();base=f'http://127.0.0.1:{server.server_port}'
    result={'started_at':now(),'environment':{'platform':__import__('platform').platform(),'ram_mib':psutil.virtual_memory().total/1048576,'logical_cpus':psutil.cpu_count()},'methodology':'GUI CEF with sandbox enabled; separate local profile per repetition; same 500-card/4MiB fixture and 1280x720 viewport as Servo. Sum process-tree working set includes shared-page double counting; private commit separately. Different drivers add overhead, so launch timing is not a pure engine speed comparison. No OS cold-cache reset.','runs':[]}
    def save(): (OUT/'results.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    with sync_playwright() as pw:
        for repeat in range(3):
            print('CEF run',repeat+1,flush=True);row={'repeat':repeat+1};result['runs'].append(row)
            browser=CefBrowser(OUT/f'run-{repeat+1}',pw)
            try:
                browser.start(base+'/workload.html');row['details']=browser.details
                row['sandbox_before']=browser.sandbox()
                row['controlled']=controlled(browser,base)
                row['sandbox_after']=browser.sandbox()
                row['probes']={}
                for name,expression in PROBES.items():
                    print('  probe',name,flush=True)
                    try:
                        browser.js("(() => {window.probeResult=null;Promise.resolve("+expression+").then(v=>window.probeResult=v).catch(e=>window.probeResult={status:'error',message:String(e)});return true})()")
                        browser.wait('window.probeResult!==null',12)
                        row['probes'][name]=browser.js('window.probeResult')
                    except Exception as error:row['probes'][name]={'status':'error','message':str(error)[:800]}
                browser.goto('chrome://sandbox')
                row['sandbox_page']=browser.js('document.body.innerText')
                browser.screenshot(browser.directory/'sandbox.png')
                if repeat==0:
                    browser.goto((ROOT/'app/assets/home.html').as_uri())
                    row['home']=browser.js("(() => {document.querySelector('[data-engine=yandex]').click();return {title:document.title,action:document.getElementById('search').action,name:document.getElementById('query').name}})()")
                    assert row['home']['action']=='https://yandex.ru/search/' and row['home']['name']=='text'
                    browser.screenshot(browser.directory/'home.png')
                    row['sites']=sites(browser)
                row['status']='completed'
            except Exception as error:row['status']='failed';row['error']=repr(error);print(repr(error),flush=True)
            finally:browser.close();row['shutdown_graceful']=browser.shutdown_graceful;save()
        # Verify on-disk storage survives an actual restart on the same origin.
        profile=OUT/'persistent-profile';result['persistence']={}
        for step in ('write','read'):
            browser=CefBrowser(OUT/('persistence-'+step),pw,profile)
            try:
                browser.start(base+'/workload.html')
                if step=='write':browser.js("(() => {localStorage.setItem('restart-probe','velocity');document.cookie='restart=velocity; max-age=3600; SameSite=Lax';return true})()")
                else:result['persistence'].update(browser.js("({local_storage:localStorage.getItem('restart-probe')==='velocity',cookie:document.cookie.includes('restart=velocity')})"))
            except Exception as error:result['persistence'][step+'_error']=repr(error)
            finally:browser.close();result['persistence'][step+'_shutdown_graceful']=browser.shutdown_graceful;time.sleep(1);save()
    server.shutdown();result['finished_at']=now();save();print('CEF validation finished',flush=True)
if __name__=='__main__':main()
