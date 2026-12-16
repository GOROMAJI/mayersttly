"""Real native tabs, isolated profiles, process-tree memory/CPU, warm OS cache."""
import argparse,hashlib,http.server,json,socket,statistics,subprocess,threading,time,urllib.request
from pathlib import Path
import psutil
from site_check import CDP,wait,ROOT

PROBE=b'''<script>window.visibleFrames=[];addEventListener('visibilitychange',()=>{if(!document.hidden){requestAnimationFrame(()=>{visibleFrames.push(performance.timeOrigin+performance.now());if(visibleFrames.length>50)visibleFrames.shift()})}});</script>'''
WORKLOAD=(ROOT/'validation/fixtures/workload.html').read_bytes()+PROBE
VIDEO=b'''<!doctype html><title>Local VP8 decode</title><video id="video" autoplay muted loop playsinline style="width:960px;height:540px"></video><canvas id="canvas" width="1920" height="1080" hidden></canvas><script>
window.videoPrepared=false;window.videoFailure=null;const ctx=canvas.getContext('2d');let n=0;const timer=setInterval(()=>{n++;ctx.fillStyle=n%2?'#28684a':'#387458';ctx.fillRect(0,0,1920,1080);ctx.fillStyle='white';ctx.font='100px sans-serif';ctx.fillText('Velocity '+n,100,200)},33);const stream=canvas.captureStream(30);let chunks=[];const recorder=new MediaRecorder(stream,{mimeType:'video/webm;codecs=vp8',videoBitsPerSecond:3000000});recorder.ondataavailable=e=>chunks.push(e.data);recorder.onstop=()=>{clearInterval(timer);stream.getTracks().forEach(t=>t.stop());video.src=URL.createObjectURL(new Blob(chunks,{type:'video/webm'}));video.play().then(()=>window.videoPrepared=true).catch(e=>window.videoFailure=e.name)};recorder.start();setTimeout(()=>recorder.stop(),2200);</script>'''
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*_):pass
    def do_GET(self):
        body=VIDEO if self.path.startswith('/video')else WORKLOAD
        self.send_response(200);self.send_header('Content-Type','text/html');self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)

def metrics(process,seconds=3):
    known={};first={};rows=[];start=time.perf_counter()
    while time.perf_counter()-start<seconds:
        try:
            parent=psutil.Process(process.pid);known[parent.pid]=parent
            for c in parent.children(recursive=True):known[c.pid]=c
        except psutil.Error:pass
        ws=private=cpu=0;count=0
        for pid,p in list(known.items()):
            try:
                m=p.memory_info();t=p.cpu_times();value=t.user+t.system;first.setdefault(pid,value);cpu+=max(0,value-first[pid]);ws+=m.rss;private+=getattr(m,'private',m.vms);count+=1
            except psutil.Error:pass
        rows.append(dict(working_set_mib=ws/1048576,private_commit_mib=private/1048576,processes=count,cpu_seconds=cpu));time.sleep(.25)
    elapsed=time.perf_counter()-start
    return {'working_set_mib':round(statistics.median(r['working_set_mib']for r in rows),2),'private_commit_mib':round(statistics.median(r['private_commit_mib']for r in rows),2),'processes':max(r['processes']for r in rows),'cpu_one_core_percent':round(rows[-1]['cpu_seconds']/elapsed*100,2),'seconds':round(elapsed,2),'samples':rows}

class Browser:
    def __init__(self,app,directory,profile,controlled_foreground=False,extra_args=()):self.app=app;self.directory=directory;self.profile=profile;self.sequence=0;self.connections={};self.process=None;self.controlled_foreground=controlled_foreground;self.extra_args=tuple(extra_args)
    def state(self):return json.loads((self.control/'state.json').read_text(encoding='utf-8'))
    def command(self,action,*,reply_seconds=12,**kw):
        self.sequence+=1;tmp=self.control/'command.tmp';tmp.write_text(json.dumps(dict(action=action,seq=self.sequence,**kw)));tmp.replace(self.control/'command.json')
        return wait(lambda:(lambda s:s if s.get('last_command')==self.sequence else None)(self.state()),seconds=reply_seconds)
    def targets(self):
        with urllib.request.urlopen(f'http://127.0.0.1:{self.port}/json/list',timeout=1)as f:return [t for t in json.load(f)if t.get('type')=='page']
    def page(self,url):
        target=wait(lambda:next((t for t in self.targets()if t.get('url')==url),None))
        if target['id']not in self.connections:self.connections[target['id']]=CDP(target['webSocketDebuggerUrl'])
        return self.connections[target['id']]
    def start(self,url=None,*,launch_only=False):
        self.directory.mkdir(parents=True,exist_ok=False);self.control=self.directory/'control';self.control.mkdir();s=socket.socket();s.bind(('127.0.0.1',0));self.port=s.getsockname()[1];s.close()
        args=[str(self.app),'--velocity-profile='+str(self.profile),'--velocity-site-check='+str(self.control),'--remote-debugging-address=127.0.0.1','--remote-debugging-port='+str(self.port)]
        args.append('--log-file='+str(self.profile/'cef.log'))
        args.append('--velocity-startup-check='+str(self.directory/'startup.jsonl'))
        args.extend(self.extra_args)
        if self.controlled_foreground:args.append('--disable-features=CalculateNativeWinOcclusion')
        if url:args.append('--url='+url)
        self.log=(self.directory/'process.log').open('w',encoding='utf-8');start=time.perf_counter();self.process=subprocess.Popen(args,stdout=self.log,stderr=self.log)
        if launch_only:return
        wait(lambda:self.targets());wait(lambda:self.state().get('native'));self.command('focus')
        page=self.page(url)if url else self.page(self.targets()[0]['url']);wait(lambda:page.js('window.fixtureReady===true'))
        self.startup_ms=(time.perf_counter()-start)*1000
        if getattr(self,'viewport_target',(1280,720)) is None:return page
        # Initial native layout may still be settling when the CDP document is ready.
        # Re-read observed geometry after each bounded correction; keep the exact target.
        for attempt in range(3):
            n=self.state()['native'];bounds=n['browser_bounds']
            if bounds[2:]==[1280,720]:return page
            w,h=n['window_size'];self.command('resize',width=w+1280-bounds[2],height=h+720-bounds[3])
            try:
                wait(lambda:self.state()['native']['browser_bounds'][2:]==[1280,720],3)
                return page
            except AssertionError:
                if attempt==2:raise AssertionError({'requested_view':[1280,720],'observed':self.state()['native']})
        return page
    def close(self):
        children=[]
        if self.process and self.process.poll()is None:
            try:children=psutil.Process(self.process.pid).children(recursive=True)
            except psutil.Error:pass
        if self.process and self.process.poll()is None:
            try:
                self.sequence+=1;tmp=self.control/'command.tmp';tmp.write_text(json.dumps({'action':'close','seq':self.sequence}));tmp.replace(self.control/'command.json');self.process.wait(timeout=12)
            except Exception:
                for c in psutil.Process(self.process.pid).children(recursive=True):
                    try:c.terminate()
                    except psutil.Error:pass
                self.process.terminate();self.process.wait(timeout=5)
        # A broker exit alone is insufficient to establish a quiescent profile.
        if children:
            _,alive=psutil.wait_procs(children,timeout=8)
            if alive:raise AssertionError('CEF child processes survived broker shutdown')
        for c in self.connections.values():
            try:c.ws.close()
            except Exception:pass
        if hasattr(self,'log'):self.log.close()

def main():
    p=argparse.ArgumentParser();p.add_argument('--app',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--repeats',type=int,default=3);p.add_argument('--controlled-foreground',action='store_true');args=p.parse_args()
    out=args.output.resolve();out.mkdir(parents=True,exist_ok=False);app=args.app.resolve()
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();origin=f'http://127.0.0.1:{server.server_port}'
    result={'methodology':'Real native Velocity tabs; fresh profile per repeat, warm OS cache. Sum working sets double-counts shared pages; private commit separately. CPU 100% = one logical core. Startup includes control-file/CDP readiness and focus, not first frame. Visibility-to-rAF is a scheduling proxy, not photon latency. Local 500 cards + explicit 4MiB per loaded tab. Test-only state polling every 500ms contributes overhead. No forced discard/freeze.','fixture_sha256':hashlib.sha256(WORKLOAD).hexdigest(),'environment':{'ram_mib':round(psutil.virtual_memory().total/1048576),'logical_cpus':psutil.cpu_count()},'runs':[]}
    result['controlled_foreground']=args.controlled_foreground
    def save():(out/'results.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    try:
        for repeat in range(args.repeats):
            print('Performance run',repeat+1,flush=True);row={'repeat':repeat+1,'memory':{}};result['runs'].append(row);root=out/f'run-{repeat+1}';root.mkdir();profile=root/'profile';browser=Browser(app,root/'loaded',profile,args.controlled_foreground)
            try:
                urls=[origin+f'/workload?tab={i}'for i in range(30)];page=browser.start(urls[0]);row['startup_automation_ready_ms']=round(browser.startup_ms,2);row['viewport']=page.js('[innerWidth,innerHeight]')
                page.js("localStorage.setItem('performance-restart','saved');document.cookie='perf=1; max-age=3600; SameSite=Lax';true")
                row['forced_layout_ms']=page.js('runWorkload()');time.sleep(5)
                row['memory']['1_tab']=metrics(browser.process)
                for i in range(1,30):
                    browser.command('new_tab',url=urls[i]);target=browser.page(urls[i]);wait(lambda:target.js('window.fixtureReady===true'))
                    if i in (9,29):
                        assert len(browser.state()['tabs'])==i+1 and browser.state()['resident_views']==i+1
                        time.sleep(5);row['memory'][f'{i+1}_tabs']=metrics(browser.process);print(' ',i+1,'native loaded tabs',flush=True);save()
                switch=[]
                for index in [0,29]*5:
                    # A user/tool focus change can suspend rAF. Retry that sample,
                    # bouncing through the other tab to require a new visibility event.
                    for attempt in range(4):
                        browser.command('select',index=29 if index==0 else 0)
                        browser.command('focus');s=browser.command('select',index=index);target=browser.page(urls[index]);epoch=s['switch_epoch_ms']
                        try:
                            visible=wait(lambda:target.js(f'document.visibilityState==="visible" && (visibleFrames.find(v=>v>={epoch})||null)'),3)
                            if browser.state()['native'].get('active') is False:raise TimeoutError('Native window lost focus')
                            switch.append(round(visible-epoch,2));break
                        except Exception:
                            row['switch_retries']=row.get('switch_retries',0)+1
                            row.setdefault('switch_retry_details',[]).append({'index':index,'epoch':epoch,'native':browser.state()['native'],'page':target.js('({visible:document.visibilityState,frames:visibleFrames,date:Date.now(),perf:performance.timeOrigin+performance.now(),size:[innerWidth,innerHeight]})')});save()
                            if attempt==3:raise
                row['visibility_to_raf_ms']=switch
                time.sleep(1.2);snapshot=(profile/'session.json').read_bytes();assert len(json.loads(snapshot)['tabs'])==30
                browser.command('close_others');wait(lambda:len(browser.state()['tabs'])==1);time.sleep(3);row['memory']['after_close_29']=metrics(browser.process)
                browser.close();assert browser.process.returncode==0;row['loaded_exit']=0
                (profile/'session.json').write_bytes(snapshot)
                browser=Browser(app,root/'restored',profile,args.controlled_foreground);page=browser.start();s=browser.state();assert len(s['tabs'])==30 and s['resident_views']==1 and len(browser.targets())==1
                row['restore']={'tabs':30,'resident_views':1,'page_targets':len(browser.targets()),'automation_ready_ms':round(browser.startup_ms,2),'storage':page.js("localStorage.getItem('performance-restart')==='saved' && document.cookie.includes('perf=1')")};assert row['restore']['storage']
                time.sleep(5);row['memory']['restored_30_lazy']=metrics(browser.process)
                browser.command('focus');page.navigate(origin+'/video');wait(lambda:page.js('window.videoPrepared===true'),20);wait(lambda:page.js('video.readyState>=2'))
                q1=page.js('video.getVideoPlaybackQuality().toJSON?video.getVideoPlaybackQuality().toJSON():({frames:video.getVideoPlaybackQuality().totalVideoFrames,dropped:video.getVideoPlaybackQuality().droppedVideoFrames})')
                start=time.perf_counter();video_metrics=metrics(browser.process,5);elapsed=time.perf_counter()-start
                q2=page.js('({frames:video.getVideoPlaybackQuality().totalVideoFrames,dropped:video.getVideoPlaybackQuality().droppedVideoFrames,visible:document.visibilityState,paused:video.paused})')
                assert q2['visible']=='visible' and not q2['paused'] and q2['frames']-q1['frames']>30
                row['local_video']={'codec':'VP8 WebM generated locally from 1920x1080 canvas, nominal 30fps; capture/encoding finished before sample','metrics':video_metrics,'quality_before':q1,'quality_after':q2,'sample_seconds':round(elapsed,2)}
                browser.close();assert browser.process.returncode==0;row['restored_exit']=0;row['passed']=True;save();print(' Run completed',flush=True)
            finally:browser.close();save()
        result['passed']=True;save()
    finally:server.shutdown();save()
    print('Performance check complete',flush=True)
if __name__=='__main__':main()
