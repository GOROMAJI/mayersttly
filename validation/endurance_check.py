"""Forms, local bidirectional fake-device WebRTC and bounded background endurance."""
import argparse,html,http.server,json,threading,time,urllib.parse
from pathlib import Path
import psutil
from performance_check import Browser,ROOT,metrics
from site_check import wait
FIXTURE=(ROOT/'validation/fixtures/stability.html').read_bytes()
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*_):pass
    def do_GET(self):
        body=b'<!doctype html><title>Second fixture</title><p>Second page</p>'if self.path.startswith('/second')else FIXTURE
        self.send_response(200);self.send_header('Content-Type','text/html');self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
    def do_POST(self):
        fields=urllib.parse.parse_qs(self.rfile.read(int(self.headers.get('Content-Length','0'))).decode());body=('<!doctype html><title>Submitted fixture</title><pre>'+html.escape(json.dumps(fields))+'</pre>').encode()
        self.send_response(200);self.send_header('Content-Type','text/html');self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
def async_js(page,expression):
    r=page.call('Runtime.evaluate',expression=expression,awaitPromise=True,returnByValue=True)
    if 'exceptionDetails'in r:raise AssertionError(r)
    return r['result'].get('value')
class MediaBrowser(Browser):
    # Fake capture devices only. Native permission prompts remain enabled.
    def __init__(self,*args,**kw):super().__init__(*args,extra_args=('--use-fake-device-for-media-stream',),**kw)
def main():
    p=argparse.ArgumentParser();p.add_argument('--app',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--seconds',type=int,default=480);a=p.parse_args()
    assert 20<=a.seconds<=500,'Bounded below the test-control lifetime'
    out=a.output.resolve();out.mkdir(parents=True,exist_ok=False)
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();origin=f'http://127.0.0.1:{server.server_port}'
    browser=MediaBrowser(a.app.resolve(),out/'browser',out/'profile');result={'samples':[],'scope':'Local bidirectional WebRTC, fake audio/video only, no STUN server or external call; default occlusion/sandbox; bounded endurance'}
    def save():(out/'summary.json').write_text(json.dumps(result,indent=2),encoding='utf-8')
    try:
        page=browser.start(origin+'/form');browser.command('focus')
        for field,value in [('name','Mayersttly form fixture'),('message','Typed text: кириллица & symbols < >')]:
            page.js(f'document.getElementById({json.dumps(field)}).focus();true');page.call('Input.insertText',text=value)
        typed=page.js("[document.getElementById('name').value,document.getElementById('message').value]")
        assert typed==['Mayersttly form fixture','Typed text: кириллица & symbols < >']
        page.js("document.getElementById('next').click();true",True);wait(lambda:page.js("document.title==='Second fixture'"))
        page.js('history.back();true');wait(lambda:page.js("document.title==='Stability forms and RTC'"))
        restored=page.js("[document.getElementById('name').value,document.getElementById('message').value]");assert restored==typed
        result['form_back_restores_values']=True
        page.js("document.getElementById('submit').click();true",True);wait(lambda:page.js("document.title==='Submitted fixture'"));submitted=json.loads(page.js('document.querySelector("pre").textContent'));assert submitted['name']==[typed[0]]and submitted['message']==[typed[1]];result['form_post_preserves_unicode_and_symbols']=True
        page.navigate(origin+'/call');browser.command('focus');page.js('startCall();true',True)
        wait(lambda:browser.state()['prompts']);browser.command('allow');wait(lambda:page.js('callReady || callError'),20);assert page.js('callError')is None
        wait(lambda:async_js(page,'callStats()')['peers'][0]['connection']=='connected',20)
        before=async_js(page,'callStats()');assert len(before['peers'])==2
        start=time.monotonic();last_packets=None;warm=[]
        while time.monotonic()-start<a.seconds:
            assert browser.process.poll()is None
            sample=async_js(page,'callStats()');assert all(p['connection']=='connected'for p in sample['peers'])
            assert sorted(t['kind']for t in sample['tracks'])==['audio','video']and all(t['state']=='live'for t in sample['tracks'])
            packets=[(p['videoPackets'],p['audioPackets'])for p in sample['peers']]
            if last_packets:assert all(v>old_v and au>old_au for (v,au),(old_v,old_au)in zip(packets,last_packets)),sample
            last_packets=packets
            m=metrics(browser.process,1);result['samples'].append({'elapsed_s':round(time.monotonic()-start,1),'rtc':sample,'working_set_mib':m['working_set_mib'],'private_commit_mib':m['private_commit_mib'],'processes':m['processes']})
            save();print('RTC endurance',result['samples'][-1]['elapsed_s'],'seconds',flush=True)
            if time.monotonic()-start>60:warm.append(m['private_commit_mib'])
            time.sleep(min(14,max(0,a.seconds-(time.monotonic()-start))))
        final=async_js(page,'callStats()');assert all(p['audioPackets']>20 and p['videoPackets']>20 and p['frames']>0 for p in final['peers'])
        result['rtc_final']=final;result['duration_s']=round(time.monotonic()-start,1)
        result['warm_private_commit_range_mib']=[min(warm),max(warm)]if warm else None
        page.js('stopCall()');assert all(p['connection']=='closed'for p in async_js(page,'callStats()')['peers'])
        result['stop_releases_capture_tracks']=page.js('stream.getTracks().every(t=>t.readyState==="ended")');assert result['stop_releases_capture_tracks']
        browser.close();assert browser.process.returncode==0;result['passed']=True
    except Exception as e:
        result['error']=repr(e)
        try:result['failure_page']=page.js('({url:location.href,title:document.title,stats:typeof callStats,text:document.body.innerText.slice(0,1000)})');result['failure_native']=browser.state()
        except Exception:pass
        save();raise
    finally:browser.close();server.shutdown();save()
if __name__=='__main__':main()
