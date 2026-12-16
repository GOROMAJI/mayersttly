"""Bounded startup/restart and owned-process failure checks; isolated local profile."""
import argparse,http.server,json,statistics,threading,time
from pathlib import Path
import psutil
from performance_check import Browser,Handler
from site_check import wait

def diagnostics(browser):
    result={'exit':browser.process.poll() if browser.process else None}
    for name in ['startup.jsonl','control/state.json']:
        path=browser.directory/name
        if path.exists():result[name]=path.read_text(encoding='utf-8')[-16000:]
    if browser.process and browser.process.poll() is None:
        rows=[]
        for child in psutil.Process(browser.process.pid).children(recursive=True):
            try:rows.append({'pid':child.pid,'status':child.status(),'type':next((a for a in child.cmdline()if a.startswith('--type=')),'unknown')})
            except psutil.Error:pass
        result['children']=rows
    return result

def main():
    p=argparse.ArgumentParser();p.add_argument('--app',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--cycles',type=int,default=30);p.add_argument('--resume',action='store_true');a=p.parse_args()
    out=a.output.resolve();out.mkdir(parents=True,exist_ok=a.resume);profile=out/'profile';profile.mkdir(exist_ok=a.resume)
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();origin=f'http://127.0.0.1:{server.server_port}'
    result=json.loads((out/'summary.json').read_text()) if a.resume and (out/'summary.json').exists() else {'cycles':[],'scope':'Default sandbox/occlusion settings; one isolated persistent profile; warm OS cache; 12-second per-phase harness timeout'};browser=None
    def launch_dir(name):
        path=out/name
        return out/(name+'-retry-'+str(time.time_ns())) if path.exists() else path
    def save():(out/'summary.json').write_text(json.dumps(result,indent=2),encoding='utf-8')
    try:
        for i in range(len(result['cycles']),a.cycles):
            count=[1,10,30][i%3];selected=[0,count//2,count-1][(i//3)%3]
            snapshot={'version':1,'engine':'yandex'if i%2 else 'google','active':selected,'tabs':[{'title':'Stability fixture','url':origin+f'/workload?tab={j}'}for j in range(count)]}
            (profile/'session.json').write_text(json.dumps(snapshot));browser=Browser(a.app.resolve(),launch_dir(f'launch-{i+1}'),profile)
            page=browser.start();s=browser.state();assert len(s['tabs'])==count and s['resident_views']==1 and len(browser.targets())==1
            assert s['tabs'][selected]['url']==page.js('location.href')
            page.js("if(!localStorage.getItem('stability-marker')){localStorage.setItem('stability-marker','persisted');document.cookie='stability=1; max-age=3600; SameSite=Lax'};true")
            assert page.js("localStorage.getItem('stability-marker')==='persisted' && document.cookie.includes('stability=1')")
            browser.close();assert browser.process.returncode==0
            trace=[json.loads(line)for line in (browser.directory/'startup.jsonl').read_text().splitlines()]
            assert any(r['stage']=='window_ready'for r in trace)and trace[-1]['stage']=='shutdown_complete'
            result['cycles'].append({'cycle':i+1,'tabs':count,'selected':selected,'resident_views':1,'ready_ms':round(browser.startup_ms,2),'window_ready_ms':round(next(r['elapsed_ms']for r in trace if r['stage']=='window_ready'),2),'exit':0});save();print('Lifecycle',i+1,'passed',flush=True)
        # Kill only this harness's browser process tree after an acknowledged save.
        snapshot={'version':1,'engine':'google','active':15,'tabs':[{'title':'Crash fixture','url':origin+f'/workload?tab={j}'}for j in range(30)]}
        (profile/'session.json').write_text(json.dumps(snapshot));browser=Browser(a.app.resolve(),launch_dir('before-crash'),profile);page=browser.start()
        time.sleep(1.3);saved=json.loads((profile/'session.json').read_text());assert len(saved['tabs'])==30
        children=psutil.Process(browser.process.pid).children(recursive=True);browser.process.kill();browser.process.wait(timeout=8)
        for child in children:
            try:child.kill()
            except psutil.Error:pass
        _,alive=psutil.wait_procs(children,timeout=8);assert not alive
        browser.close();browser=Browser(a.app.resolve(),launch_dir('after-crash'),profile);page=browser.start()
        assert len(browser.state()['tabs'])==30 and browser.state()['resident_views']==1
        assert page.js("localStorage.getItem('stability-marker')==='persisted'")
        result['forced_browser_exit_restores_saved_session']=True
        # A renderer loss must not kill the broker; reload should recreate the renderer.
        renderers=[c for c in psutil.Process(browser.process.pid).children(recursive=True)if '--type=renderer'in c.cmdline()];assert renderers
        # Chromium may also keep a spare renderer, even for one page target.
        for renderer in renderers:renderer.kill()
        _,alive=psutil.wait_procs(renderers,timeout=8);assert not alive and browser.process.poll()is None
        result['renderer_processes_terminated']=len(renderers)
        wait(lambda:any('F5'in v for v in browser.state()['notices'].values()))
        browser.command('reload');wait(lambda:page.js('window.fixtureReady===true'),15);wait(lambda:not browser.state()['notices'])
        result['renderer_loss_reload_recovers']=True
        browser.close();assert browser.process.returncode==0
        values=[r['ready_ms']for r in result['cycles']];result['ready_ms']={'median':round(statistics.median(values),2),'max':max(values)};result.pop('error',None);result.pop('failure_diagnostics',None);result['passed']=True;save()
    except Exception as e:
        result['error']=repr(e)
        if browser:result['failure_diagnostics']=diagnostics(browser)
        save();raise
    finally:
        if browser:browser.close()
        server.shutdown();save()
if __name__=='__main__':main()
