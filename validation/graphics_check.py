"""Local animated-video fullscreen and viewport stability regression."""
import argparse, http.server, json, socket, subprocess, threading, time, urllib.request
from pathlib import Path
from site_check import CDP, wait, ROOT

HTML=b'''<!doctype html><meta charset="utf-8"><title>Graphics fixture</title>
<style>body{margin:0;height:5000px;background:#183628}video{width:640px;height:360px;display:block}video:fullscreen{width:100%;height:100%;background:black}</style>
<video id="video" autoplay muted playsinline></video><canvas id="canvas" width="640" height="360" hidden></canvas>
<script>window.resizes=[];window.frame=0;addEventListener('resize',()=>resizes.push([innerWidth,innerHeight]));const ctx=canvas.getContext('2d');video.srcObject=canvas.captureStream(30);setInterval(()=>{frame++;ctx.fillStyle=frame%2?'#276b49':'#315f50';ctx.fillRect(0,0,640,360);ctx.fillStyle='white';ctx.font='40px sans-serif';ctx.fillText('Velocity '+frame,30,70)},33);window.stress=()=>{resizes=[];let n=0;const timer=setInterval(()=>{document.title='Graphics '+n;scrollTo(0,(n%50)*20);if(++n===120){clearInterval(timer);window.stressDone=true}},20)};</script>'''
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*_):pass
    def do_GET(self):
        self.send_response(200);self.send_header('Content-Type','text/html');self.send_header('Content-Length',str(len(HTML)));self.end_headers();self.wfile.write(HTML)

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--app',type=Path,default=ROOT/'app-sites/velocity_cef.exe');parser.add_argument('--output',type=Path,required=True);parser.add_argument('--baseline',action='store_true');args=parser.parse_args()
    out=args.output.resolve();out.mkdir(parents=True,exist_ok=False);control=out/'control';control.mkdir()
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start()
    sock=socket.socket();sock.bind(('127.0.0.1',0));port=sock.getsockname()[1];sock.close()
    initial=f'http://127.0.0.1:{server.server_port}/';result={};process=None;cdp=None
    def state():return json.loads((control/'state.json').read_text(encoding='utf-8'))
    def command(action,**extra):
        tmp=control/'command.tmp';tmp.write_text(json.dumps(dict(action=action,**extra)));tmp.replace(control/'command.json');wait(lambda:not(control/'command.json').exists())
    def full():
        n=state()['native'];return n['fullscreen']and n['toolbar_visible']is False and n['browser_bounds']==[0,0,*n['client']]
    try:
        with (out/'process.log').open('w',encoding='utf-8')as log:
            process=subprocess.Popen([str(args.app.resolve()),'--url='+initial,'--velocity-profile='+str(out/'profile'),'--velocity-site-check='+str(control),'--remote-debugging-address=127.0.0.1','--remote-debugging-port='+str(port)],stdout=log,stderr=log)
            def target():
                with urllib.request.urlopen(f'http://127.0.0.1:{port}/json/list',timeout=1)as f:return next((t for t in json.load(f)if t.get('url')==initial),None)
            cdp=CDP(wait(target)['webSocketDebuggerUrl']);cdp.call('Page.bringToFront');wait(lambda:state()['native']);wait(lambda:cdp.js("document.readyState==='complete' && typeof window.stress==='function'"));wait(lambda:cdp.js('video.readyState>=2 && video.getVideoPlaybackQuality().totalVideoFrames>0'))
            command('focus');time.sleep(.5);cdp.js('stress();true');wait(lambda:cdp.js('window.stressDone===true'),30)
            result['viewport_resize_events_during_title_and_scroll']=cdp.js('resizes')
            result['native_normal']=state()['native'];result['video_frames']=cdp.js('video.getVideoPlaybackQuality().totalVideoFrames')
            command('focus');wait(lambda:cdp.js("document.visibilityState==='visible'"));cdp.js("window.fsError=null;video.requestFullscreen().catch(e=>window.fsError=e.name);true",True)
            wait(lambda:cdp.js('!!document.fullscreenElement'))
            if args.baseline:
                time.sleep(1);result['native_dom_fullscreen']=state()['native'];cdp.js('document.exitFullscreen();true');wait(lambda:cdp.js('!document.fullscreenElement'))
            else:
                wait(full);result['native_dom_fullscreen']=state()['native']
                command('escape');wait(lambda:cdp.js('!document.fullscreenElement'));wait(lambda:not state()['native']['fullscreen']and state()['native']['toolbar_visible'])
                result['escape_restores_browser']=True
                for _ in range(3):
                    command('focus');wait(lambda:cdp.js("document.visibilityState==='visible'"));cdp.js('video.requestFullscreen();true',True);wait(full)
                    cdp.js('document.exitFullscreen();true');wait(lambda:not state()['native']['fullscreen']and state()['native']['toolbar_visible'])
                result['repeated_dom_transitions']=3
                command('fullscreen');wait(full);assert cdp.js('document.fullscreenElement===null');command('escape');wait(lambda:not state()['native']['fullscreen'])
                result['f11_and_escape']=True
                for width,height in [(1100,800),(1400,900),(1280,820)]:
                    command('resize',width=width,height=height)
                    left,chrome_height=result['native_normal']['browser_bounds'][:2]
                    wait(lambda:(lambda n:n['browser_bounds']==[left,chrome_height,n['client'][0]-left,n['client'][1]-chrome_height])(state()['native']))
                command('focus');time.sleep(.5);cdp.js('stressDone=false;stress();true');wait(lambda:cdp.js('stressDone===true'))
                result['viewport_resize_events_after_restore']=cdp.js('resizes');assert result['viewport_resize_events_after_restore']==[]
                assert result['viewport_resize_events_during_title_and_scroll']==[]
                result['restored_bounds']=state()['native'];result['passed']=True
            command('close');result['exit_code']=process.wait(timeout=15);assert result['exit_code']==0
    finally:
        if cdp:
            try:result['final_diagnostics']=cdp.js('({visibility:document.visibilityState,focus:document.hasFocus(),frames:window.frame,stressDone:window.stressDone,resizes:window.resizes,viewport:[innerWidth,innerHeight]})')
            except Exception:pass
            try:cdp.ws.close()
            except Exception:pass
        if process and process.poll()is None:
            import psutil
            for child in psutil.Process(process.pid).children(recursive=True):
                try:child.terminate()
                except psutil.Error:pass
            process.terminate();process.wait(timeout=8)
        server.shutdown();(out/'summary.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(json.dumps(result,ensure_ascii=False,indent=2))
if __name__=='__main__':main()
