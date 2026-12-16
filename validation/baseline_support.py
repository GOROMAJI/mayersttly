"""Windows baseline. Own browser processes/profiles only; no personal profiles.
Install requirements.txt. Uses installed Chrome/Edge; no browser downloads.
"""
import argparse, base64, datetime, functools, hashlib, http.server, json, os
import platform, socket, statistics, subprocess, threading, time, urllib.request
from pathlib import Path
import psutil
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = Path(__file__).resolve().parent / 'fixtures'
SITES = [
    ('google', 'https://www.google.com/search?q=servo+browser'),
    ('yandex', 'https://yandex.ru/search/?text=servo+browser'),
    ('youtube', 'https://www.youtube.com/'),
    ('gmail', 'https://mail.google.com/'),
    ('yandex-mail', 'https://mail.yandex.ru/'),
    ('google-docs', 'https://docs.google.com/'),
]

def now(): return datetime.datetime.now(datetime.timezone(datetime.timedelta(hours=3))).isoformat()
def free_port():
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]

class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_): pass
    def end_headers(self):
        self.send_header('Cache-Control', 'no-store')
        super().end_headers()

class Browser:
    def __init__(self, name, directory, pw, headless=False, extra_flags=None):
        self.name, self.directory, self.pw, self.headless = name, directory, pw, headless
        self.process = None
        self.session = None
        self.connection = None
        self.known = {}
        self.extra_flags = extra_flags or []
        directory.mkdir(parents=True, exist_ok=True)
    def start(self, initial):
        self.log = (self.directory/'browser.log').open('w', encoding='utf-8')
        if self.name == 'servo':
            self.port = free_port()
            command = [str(ROOT/'runtime/servo/servoshell.exe'), '--temporary-storage', '--config-dir', str(self.directory/'config'), '--webdriver', str(self.port), '--window-size', '1280x820']
            if self.headless: command.append('--headless')
            command.extend(self.extra_flags)
            command.append(initial)
        else:
            self.executable = Path('C:/Program Files/Google/Chrome/Application/chrome.exe') if self.name == 'chrome' else Path('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe')
            command = [str(self.executable), '--remote-debugging-port=0', '--remote-debugging-address=127.0.0.1', '--user-data-dir='+str(self.directory/'user-data'), '--no-first-run', '--no-default-browser-check', '--window-size=1280,820']
            if self.headless: command.append('--headless=new')
            command.append(initial)
        self.command = command
        started = time.perf_counter()
        self.process = subprocess.Popen(command, stdout=self.log, stderr=self.log, creationflags=0x08000000)
        deadline = time.monotonic()+35
        if self.name == 'servo':
            while True:
                try:
                    result = self.request('POST','/session', {'capabilities':{'alwaysMatch':{}}})
                    self.session = result['sessionId']
                    self.capabilities = result.get('capabilities', {})
                    break
                except (OSError, KeyError, RuntimeError):
                    if time.monotonic()>deadline or self.process.poll() is not None: raise
                    time.sleep(.1)
            self.request('POST', self.route+'/timeouts', {'pageLoad':25000,'script':15000,'implicit':0})
        else:
            portfile = self.directory/'user-data/DevToolsActivePort'
            while not portfile.exists():
                if 'remote debugging is disallowed' in (self.directory/'browser.log').read_text(encoding='utf-8',errors='replace').lower():
                    raise RuntimeError('Remote debugging is disabled by system policy; no policy override attempted')
                if time.monotonic()>deadline or self.process.poll() is not None: raise RuntimeError('DevTools port not available')
                time.sleep(.1)
            self.port = int(portfile.read_text().splitlines()[0])
            self.connection = self.pw.chromium.connect_over_cdp(f'http://127.0.0.1:{self.port}', timeout=25000)
            self.context = self.connection.contexts[0]
            self.page = self.context.pages[0]
            self.page.set_default_timeout(15000)
            self.page.set_default_navigation_timeout(25000)
        self.wait("document.readyState === 'complete' && window.fixtureReady === true && location.href === "+json.dumps(initial), 25)
        self.startup_ms = (time.perf_counter()-started)*1000
        if self.name == 'servo':
            try:
                viewport = self.js('({width:innerWidth,height:innerHeight})')
                rect = self.request('GET', self.route+'/window/rect')
                self.request('POST', self.route+'/window/rect', {'width':rect['width']+1280-viewport['width'],'height':rect['height']+720-viewport['height']})
            except Exception as error:
                self.viewport_error = str(error)[:300]
        else:
            self.page.set_viewport_size({'width':1280,'height':720})
        self.initial_handle = self.handles()[0]
        self.details = {'command':command,'user_agent':self.js('navigator.userAgent'), 'viewport':self.js('({width:innerWidth,height:innerHeight})'), 'startup_automation_ready_ms':self.startup_ms,'viewport_error':getattr(self,'viewport_error',None)}
        if self.name != 'servo': self.details['version']=self.connection.version
        else: self.details['version']=subprocess.check_output([command[0],'--version'],creationflags=0x08000000,text=True).strip()
        return self
    @property
    def route(self): return '/session/'+self.session
    def request(self, method, path, body=None):
        request = urllib.request.Request(f'http://127.0.0.1:{self.port}'+path, method=method, data=None if body is None else json.dumps(body).encode(), headers={'Content-Type':'application/json'})
        try:
            with urllib.request.urlopen(request,timeout=32) as response: result=json.load(response)
        except urllib.error.HTTPError as error:
            raise RuntimeError(error.read().decode(errors='replace')[:1000]) from error
        value=result['value']
        if isinstance(value,dict) and 'error' in value: raise RuntimeError(str(value))
        return value
    def js(self, expression):
        if self.name=='servo': return self.request('POST',self.route+'/execute/sync',{'script':'return ('+expression+');','args':[]})
        return self.page.evaluate(expression)
    def wait(self, expression, seconds=15):
        deadline=time.monotonic()+seconds
        while True:
            if self.js(expression): return
            if time.monotonic()>deadline: raise TimeoutError(expression)
            time.sleep(.1)
    def goto(self,url):
        if self.name=='servo': return self.request('POST',self.route+'/url',{'url':url})
        return self.page.goto(url,wait_until='load',timeout=25000)
    def handles(self):
        return self.request('GET',self.route+'/window/handles') if self.name=='servo' else list(self.context.pages)
    def select(self,handle):
        if self.name=='servo': self.request('POST',self.route+'/window',{'handle':handle})
        else: self.page=handle; self.page.bring_to_front()
    def new_tab(self,url):
        if self.name=='servo':
            result=self.request('POST',self.route+'/window/new',{'type':'tab'})
            self.select(result['handle'])
        else:
            self.page=self.context.new_page()
            self.page.set_viewport_size({'width':1280,'height':720})
            self.page.bring_to_front()
        self.goto(url)
        self.wait("window.fixtureReady === true && document.readyState === 'complete' && location.href === "+json.dumps(url))
    def close_tab(self, handle):
        self.select(handle)
        if self.name=='servo': self.request('DELETE', self.route+'/window')
        else: self.page.close()
    def processes(self):
        if self.process is None: return []
        try:
            root=psutil.Process(self.process.pid)
            self.known[root.pid]=root
            for child in root.children(recursive=True): self.known[child.pid]=child
        except psutil.Error: pass
        return [p for p in self.known.values() if p.is_running()]
    def memory(self, seconds=3):
        rows=[]; previous={}
        start=time.perf_counter()
        while time.perf_counter()-start < seconds:
            row={'working_set_mib':0,'private_commit_mib':0,'processes':0,'cpu_seconds':0}
            for process in self.processes():
                try:
                    info=process.memory_info(); cpu=process.cpu_times()
                    row['working_set_mib']+=info.rss/1048576
                    row['private_commit_mib']+=getattr(info,'private',info.vms)/1048576
                    row['processes']+=1
                    previous.setdefault(process.pid,cpu.user+cpu.system)
                    row['cpu_seconds']+=max(0,cpu.user+cpu.system-previous[process.pid])
                except psutil.Error: pass
            rows.append(row); time.sleep(.25)
        return {'median_working_set_mib':round(statistics.median(r['working_set_mib'] for r in rows),2),
                'sample_peak_working_set_mib':round(max(r['working_set_mib'] for r in rows),2),
                'median_private_commit_mib':round(statistics.median(r['private_commit_mib'] for r in rows),2),
                'max_process_count':max(r['processes'] for r in rows),
                'cpu_one_core_percent':round(rows[-1]['cpu_seconds']/(time.perf_counter()-start)*100,2),
                'samples':rows}
    def screenshot(self,path):
        if self.name=='servo': path.write_bytes(base64.b64decode(self.request('GET',self.route+'/screenshot')))
        else: self.page.screenshot(path=str(path))
    def close(self):
        owned=self.processes()
        try:
            if self.name=='servo' and self.session: self.request('DELETE', self.route)
            elif self.connection: self.connection.close()
        except Exception: pass
        for process in owned:
            try: process.terminate()
            except psutil.Error: pass
        _,alive=psutil.wait_procs(owned,timeout=3)
        for process in alive:
            try: process.kill()
            except psutil.Error: pass
        if hasattr(self,'log'): self.log.close()

FEATURES = """(() => {const canvas=document.createElement('canvas'),video=document.createElement('video');return {
webgl:!!canvas.getContext('webgl'),webgpu:!!navigator.gpu,webassembly:typeof WebAssembly==='object',
webrtc:typeof RTCPeerConnection==='function',media_devices:!!navigator.mediaDevices,
service_worker:'serviceWorker' in navigator,indexed_db:!!window.indexedDB,
websocket:typeof WebSocket==='function',web_audio:typeof AudioContext==='function',
video_h264:video.canPlayType('video/mp4; codecs="avc1.42E01E"'),video_vp9:video.canPlayType('video/webm; codecs="vp9"'),
css_grid:CSS.supports('display','grid'),css_flex:CSS.supports('display','flex'),css_has:CSS.supports('selector(:has(*))')};})()"""
FUNCTIONAL = """(() => {document.getElementById('input').value='Привет Rust';document.getElementById('button').click();
localStorage.setItem('velocity-test','saved');document.cookie='velocity=test; SameSite=Lax';
history.pushState({test:1},'', '?history=1');
const pixel=Array.from(document.getElementById('canvas').getContext('2d').getImageData(0,0,1,1).data);
return {cards:document.querySelectorAll('.card').length,button:document.getElementById('count').textContent==='1',
input:document.getElementById('input').value==='Привет Rust',storage:localStorage.getItem('velocity-test')==='saved',
cookie:document.cookie.includes('velocity=test'),history:history.state.test===1,canvas:pixel.join(',')==='38,118,72,255',errors:window.errors};})()"""
LOOPBACK = """(async () => {if(typeof RTCPeerConnection!=='function')return {status:'unsupported'};
const a=new RTCPeerConnection({iceServers:[]}),b=new RTCPeerConnection({iceServers:[]});
let timer;try {return await Promise.race([new Promise(async(resolve,reject)=>{
const pendingA=[],pendingB=[];
a.onicecandidate=e=>{if(e.candidate){if(b.remoteDescription)b.addIceCandidate(e.candidate).catch(reject);else pendingB.push(e.candidate)}};
b.onicecandidate=e=>{if(e.candidate){if(a.remoteDescription)a.addIceCandidate(e.candidate).catch(reject);else pendingA.push(e.candidate)}};
b.ondatachannel=e=>{e.channel.onmessage=m=>resolve({status:m.data==='velocity'?'passed':'failed'})};
const channel=a.createDataChannel('test');channel.onopen=()=>channel.send('velocity');
try{await a.setLocalDescription(await a.createOffer());await b.setRemoteDescription(a.localDescription);
for(const candidate of pendingB)await b.addIceCandidate(candidate);
await b.setLocalDescription(await b.createAnswer());await a.setRemoteDescription(b.localDescription);
for(const candidate of pendingA)await a.addIceCandidate(candidate)}catch(e){reject(e)}
}),new Promise(resolve=>{timer=setTimeout(()=>resolve({status:'timeout'}),8000)})])}
catch(e){return {status:'error',message:String(e)}}finally{clearTimeout(timer);a.close();b.close()}})()"""
SITE_STATE = """(() => ({title:document.title,url:location.href,ready:document.readyState,
body_chars:(document.body?.innerText||'').length,body_excerpt:(document.body?.innerText||'').slice(0,1600),
inputs:document.querySelectorAll('input,textarea').length,links:document.links.length,
videos:document.querySelectorAll('video').length,viewport:{width:innerWidth,height:innerHeight},
navigation:performance.getEntriesByType('navigation').map(n=>({dom_content_loaded_ms:n.domContentLoadedEventEnd,load_ms:n.loadEventEnd,duration_ms:n.duration}))}))()"""

def controlled(browser,base):
    result={'startup_automation_ready_ms':browser.startup_ms,'memory':{},'navigation':[]}
    browser.goto(base+'/workload.html')
    browser.wait("window.fixtureReady === true && document.readyState === 'complete' && location.href === "+json.dumps(base+'/workload.html'))
    result['features']=browser.js(FEATURES)
    result['functional']=browser.js(FUNCTIONAL)
    browser.goto(base+'/workload.html?reload=1')
    browser.wait("window.fixtureReady === true && document.readyState === 'complete' && location.href === "+json.dumps(base+'/workload.html?reload=1'))
    result['storage_after_navigation']=browser.js("localStorage.getItem('velocity-test')==='saved'")
    for i in range(5):
        start=time.perf_counter();browser.goto(base+f'/workload.html?sample={i}')
        browser.wait("window.fixtureReady === true && document.readyState === 'complete' && location.href === "+json.dumps(base+f'/workload.html?sample={i}'))
        result['navigation'].append({'driver_wall_ms':(time.perf_counter()-start)*1000,'browser_timing':browser.js("performance.getEntriesByType('navigation').map(n=>({dom_content_loaded_ms:n.domContentLoadedEventEnd,load_ms:n.loadEventEnd}))")})
    result['layout_forced_ms']=browser.js('window.runWorkload()')
    result['memory']['1_tab']=browser.memory()
    for number in range(2,31):
        browser.new_tab(base+f'/workload.html?tab={number}')
        if number in (10,30):
            print(f'  {browser.name}: {number} tabs',flush=True)
            result['memory'][f'{number}_tabs']=browser.memory()
    handles=browser.handles()
    if len(handles)!=30: raise RuntimeError(f'Expected 30 tabs, got {len(handles)}')
    for handle in handles[1:]: browser.close_tab(handle)
    browser.select(handles[0]);time.sleep(3)
    result['memory']['after_close_29']=browser.memory()
    result['remaining_tabs']=len(browser.handles())
    try: result['webrtc_datachannel_loopback']=browser.js(LOOPBACK)
    except Exception as error: result['webrtc_datachannel_loopback']={'status':'driver_error','message':str(error)[:500]}
    browser.screenshot(browser.directory/'fixture.png')
    return result

def sites(browser):
    results=[]
    for name,url in SITES:
        print(f'  {browser.name}: site {name}',flush=True)
        row={'site':name,'requested_url':url,'checked_at':now()};start=time.perf_counter()
        try: browser.goto(url);row['navigation_status']='driver_returned'
        except Exception as error: row['navigation_status']='error_or_timeout';row['navigation_error']=str(error)[:1000]
        row['wall_ms']=(time.perf_counter()-start)*1000
        time.sleep(2)
        try:
            row['state']=browser.js(SITE_STATE)
            browser.screenshot(browser.directory/(name+'.png'))
            row['screenshot']=str((browser.directory/(name+'.png')).relative_to(ROOT))
        except Exception as error: row['inspection_error']=str(error)[:1000]
        results.append(row)
        (browser.directory/'sites.json').write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding='utf-8')
    return results

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--browsers',nargs='+',default=['servo','chrome','edge'],choices=['servo','chrome','edge']);parser.add_argument('--repeats',type=int,default=3);parser.add_argument('--sites',action='store_true');parser.add_argument('--sites-only',action='store_true');parser.add_argument('--headless',action='store_true');parser.add_argument('--output',type=Path)
    args=parser.parse_args()
    output=(args.output or ROOT/'reports'/('baseline-'+datetime.datetime.now().strftime('%Y%m%d-%H%M%S'))).resolve();output.mkdir(parents=True,exist_ok=True)
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(Handler,directory=str(FIXTURES)))
    threading.Thread(target=server.serve_forever,daemon=True).start();base=f'http://127.0.0.1:{server.server_port}'
    result={'started_at':now(),'environment':{'platform':platform.platform(),'processor':platform.processor(),'logical_cpus':psutil.cpu_count(),'physical_cpus':psutil.cpu_count(logical=False),'ram_mib':round(psutil.virtual_memory().total/1048576),'headless':args.headless,'initial_system_memory_percent':psutil.virtual_memory().percent,'existing_browser_processes':[p.info for p in psutil.process_iter(['pid','name','memory_info']) if p.info['name'] and p.info['name'].lower() in ('servoshell.exe','chrome.exe','msedge.exe')]},'methodology':{'memory':'Sum of root and descendants only. Working set includes shared-page double counting; private_commit is not private working set. 3-second samples; MiB=1048576 bytes. No external browser processes included.','startup':'Process launch to automation connection and local fixture ready; includes different driver overhead. Fresh profiles, OS cache not cleared; not a true cold-start comparison.','tabs':'Identical local 500-card page with touched 4 MiB typed array per tab. 1280x820 outer window; inner viewports recorded separately. No production-site memory claim.','defaults':'Direct browser executable launches; no GPU or sandbox disabling flags. Chrome/Edge use CDP; Servo uses WebDriver and temporary storage. Background tabs retain default engine behavior.','sites':'Unauthenticated public landing pages only. Login, editing, media playback, camera/mic and real calls are not validated by loading a landing page.'},'runs':[]}
    # memory_info is a namedtuple, serializable as a list; capture only startup state.
    def save(): (output/'results.json').write_text(json.dumps(result,ensure_ascii=False,indent=2,default=str),encoding='utf-8')
    print('Output: '+str(output),flush=True);save()
    with sync_playwright() as pw:
        for repeat in range(args.repeats):
            # Rotate order to reduce systematic order bias.
            order=args.browsers[repeat%len(args.browsers):]+args.browsers[:repeat%len(args.browsers)]
            for name in order:
                print(f'Run {repeat+1}: {name}',flush=True)
                browser=Browser(name,output/f'{name}-{repeat+1}',pw,args.headless)
                row={'browser':name,'repeat':repeat+1,'started_at':now()};result['runs'].append(row)
                try:
                    browser.start(base+'/workload.html');row['details']=browser.details
                    if not args.sites_only: row['controlled']=controlled(browser,base)
                    if args.sites and repeat==0: row['sites']=sites(browser)
                    row['status']='completed'
                except Exception as error:
                    row['status']='failed';row['error']=repr(error)
                    print('ERROR '+repr(error),flush=True)
                finally: browser.close();save()
    server.shutdown();result['finished_at']=now();save();print('Finished '+str(output),flush=True)

if __name__=='__main__': main()
