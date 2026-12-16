"""Functional probes; experimental flags are confined to this test process."""
import functools, http.server, json, threading
from baseline_support import ROOT,FIXTURES,Browser,Handler,FEATURES,LOOPBACK,now
from playwright.sync_api import sync_playwright

PROBES={
 'fetch': "fetch('/workload.html').then(r=>r.text()).then(t=>({passed:t.includes('Velocity controlled workload')}))",
 'worker': "new Promise((resolve,reject)=>{let w=new Worker(URL.createObjectURL(new Blob(['onmessage=e=>postMessage(e.data+1)'],{type:'text/javascript'})));w.onmessage=e=>{w.terminate();resolve({passed:e.data===42})};w.onerror=e=>{w.terminate();reject(new Error(e.message))};w.postMessage(41)})",
 'indexeddb': "new Promise((resolve,reject)=>{if(!window.indexedDB){resolve({status:'unsupported'});return}let q=indexedDB.open('velocity-probe',1);q.onupgradeneeded=()=>q.result.createObjectStore('items');q.onerror=()=>reject(q.error);q.onsuccess=()=>{let db=q.result;let t=db.transaction('items','readwrite');t.objectStore('items').put('value','key');t.onerror=()=>reject(t.error);t.oncomplete=()=>{let r=db.transaction('items').objectStore('items').get('key');r.onsuccess=()=>{resolve({passed:r.result==='value'});db.close()};r.onerror=()=>reject(r.error)}}})",
 'serviceworker': "(async()=>{if(!navigator.serviceWorker)return {status:'unsupported'};let registration=await navigator.serviceWorker.register('/sw.js');await navigator.serviceWorker.ready;for(let i=0;i<30&&!navigator.serviceWorker.controller;i++)await new Promise(r=>setTimeout(r,100));let text=await (await fetch('/sw-probe')).text();await registration.unregister();return {passed:text==='velocity-service-worker'}})()",
 'offline_audio': "(async()=>{if(typeof OfflineAudioContext!=='function')return {status:'unsupported'};let c=new OfflineAudioContext(1,4410,44100),o=c.createOscillator();o.connect(c.destination);o.start();let b=await c.startRendering();return {passed:b.getChannelData(0).some(v=>Math.abs(v)>.01)}})()",
 'webrtc_loopback': LOOPBACK,
}
def main():
    import argparse
    parser=argparse.ArgumentParser();parser.add_argument('--only',choices=list(PROBES));parser.add_argument('--experimental-only',action='store_true');parser.add_argument('--output',type=__import__('pathlib').Path)
    args=parser.parse_args()
    out=(args.output or ROOT/'reports/capabilities').resolve();out.mkdir(parents=True,exist_ok=True)
    if (out/'results.json').exists():raise RuntimeError('Choose a new --output directory to preserve prior results')
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(Handler,directory=str(FIXTURES)))
    threading.Thread(target=server.serve_forever,daemon=True).start()
    result={'checked_at':now(),'modes':[],'note':'No personal accounts, camera or microphone. Loopback uses local datachannel only. Experimental flags do not change shipped launcher.'}
    with sync_playwright() as pw:
        for mode,flags in [('default',[]),('experimental',['--enable-experimental-web-platform-features','--pref','dom_webrtc_enabled=true','--pref','dom_serviceworker_enabled=true'])]:
            if args.experimental_only and mode!='experimental':continue
            print('Capabilities '+mode,flush=True)
            row={'mode':mode,'flags':flags,'tests':{}};result['modes'].append(row)
            browser=Browser('servo',out/mode,pw,extra_flags=flags)
            try:
                browser.start(f'http://127.0.0.1:{server.server_port}/workload.html')
                row['features']=browser.js(FEATURES)
                for name,expression in PROBES.items():
                    if args.only and name!=args.only:continue
                    print('  '+name,flush=True)
                    try:
                        browser.js("(() => {window.probeResult=null;Promise.resolve("+expression+").then(v=>window.probeResult=v).catch(e=>window.probeResult={status:'error',message:String(e)});return true})()")
                        browser.wait('window.probeResult !== null',12)
                        row['tests'][name]=browser.js('window.probeResult')
                    except Exception as error:row['tests'][name]={'status':'error_or_timeout','message':str(error)[:800]}
            except Exception as error:row['error']=repr(error)
            finally:
                browser.close();(out/'results.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    server.shutdown();print(json.dumps(result,ensure_ascii=False,indent=2),flush=True)
if __name__=='__main__':main()
