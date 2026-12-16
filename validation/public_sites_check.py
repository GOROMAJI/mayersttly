"""Read-only anonymous public-site checks, network diagnostics and real YouTube player."""
import argparse,base64,http.server,json,threading,time,urllib.parse
from pathlib import Path
from performance_check import Browser,Handler
from site_check import wait
CASES=[('google','https://www.google.com/search?q=open+source+browser','!!document.querySelector("input[name=q],textarea[name=q]")'),('yandex','https://yandex.ru/search/?text=open+source+browser','!!document.querySelector("input[name=text],textarea[name=text]")'),('wikipedia','https://www.wikipedia.org/','!!document.querySelector("#searchInput")'),('github','https://github.com/','!!document.querySelector("main")'),('mdn','https://developer.mozilla.org/en-US/docs/Web/JavaScript','(document.querySelector("main")?.innerText.length||0)>1000'),('youtube','https://www.youtube.com/watch?v=aqz-KE-bpKQ','!!document.querySelector(".ytp-fullscreen-button")')]
def network(events):
    requests={};responses=[];failures=[]
    for event in events:
        p=event.get('params',{});method=event['method']
        if method=='Network.requestWillBeSent':requests[p['requestId']]=p['request']['url']
        if method=='Network.responseReceived':
            u=urllib.parse.urlsplit(p['response']['url']);responses.append({'host':u.hostname,'path':u.path[:180],'type':p['type'],'status':p['response']['status'],'mime':p['response'].get('mimeType')})
        if method=='Network.loadingFailed':
            u=urllib.parse.urlsplit(requests.get(p['requestId'],''));failures.append({'host':u.hostname,'path':u.path[:180],'type':p.get('type'),'error':p['errorText'],'blocked':p.get('blockedReason')})
    return {'responses':responses[-150:],'failures':failures[-50:]}
def main():
    p=argparse.ArgumentParser();p.add_argument('--app',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--sites',nargs='+');p.add_argument('--controlled-foreground',action='store_true');p.add_argument('--youtube-url');a=p.parse_args()
    out=a.output.resolve();out.mkdir(parents=True,exist_ok=False)
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();browser=Browser(a.app.resolve(),out/'browser',out/'profile',a.controlled_foreground);result={'cases':[],'controlled_foreground':a.controlled_foreground,'scope':'Anonymous fresh profile; no sign-in, no CAPTCHA bypass, no certificate/security bypass'}
    def save():(out/'summary.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    try:
        page=browser.start(f'http://127.0.0.1:{server.server_port}/workload');page.call('Network.enable');result['user_agent']=page.js('navigator.userAgent')
        for name,url,feature in CASES:
            if a.sites and name not in a.sites:continue
            if name=='youtube'and a.youtube_url:url=a.youtube_url
            row={'site':name,'requested_url':url};result['cases'].append(row);page.events.clear();start=time.monotonic()
            try:
                browser.command('focus');nav=page.call('Page.navigate',url=url);row['navigation_error']=nav.get('errorText')
                if row['navigation_error']:raise AssertionError(nav['errorText'])
                host=urllib.parse.urlsplit(url).hostname
                ready=f'location.hostname==={json.dumps(host)} && ({feature})'
                if name!='youtube':ready+=' && (document.body?.innerText.length||0)>100'
                wait(lambda:page.js(ready),35 if name=='youtube'else 20)
                if name=='youtube':
                    # The site may perform a themeRefresh navigation after its
                    # first player appears. Require one stable document first.
                    last=None;stable_since=time.monotonic()
                    def stable_player():
                        nonlocal last,stable_since
                        s=page.js('({url:location.href,ready:document.readyState,video:!!document.querySelector("video"),button:!!document.querySelector(".ytp-fullscreen-button"),text:document.body?.innerText.length||0})')
                        if s['url']!=last or not(s['ready']=='complete'and s['video']and s['button']and s['text']>100):last=s['url'];stable_since=time.monotonic();return False
                        return time.monotonic()-stable_since>3
                    wait(stable_player,35)
                row['ready_ms']=round((time.monotonic()-start)*1000,2)
                row['page']=page.js('({url:location.href,title:document.title,text_length:document.body?.innerText.length||0})')
                row['loaded']=True
                if name=='youtube':
                    def click(selector):
                        box=page.js(f'(()=>{{const r=document.querySelector({json.dumps(selector)})?.getBoundingClientRect();return r&&r.width>0?{{x:r.x+r.width/2,y:r.y+r.height/2}}:null}})()')
                        if not box:return False
                        page.call('Input.dispatchMouseEvent',type='mouseMoved',**box)
                        page.call('Input.dispatchMouseEvent',type='mousePressed',button='left',clickCount=1,**box)
                        page.call('Input.dispatchMouseEvent',type='mouseReleased',button='left',clickCount=1,**box);return True
                    browser.command('focus');page.call('Page.bringToFront');clicks=0;last_click=0
                    def playing():
                        nonlocal clicks,last_click
                        s=page.js("(()=>{const v=document.querySelector('video');return v?{time:v.currentTime,ready:v.readyState,paused:v.paused}:null})()")
                        if s and s['time']>0 and s['ready']>=2 and not s['paused']:return True
                        if s and s['paused']and clicks<3 and time.monotonic()-last_click>3:
                            if click('.ytp-play-button'):clicks+=1;last_click=time.monotonic()
                        return False
                    wait(playing,35);row['trusted_play_clicks']=clicks
                    snapshot="(()=>{const v=document.querySelector('video');return v?{time:v.currentTime,frames:v.getVideoPlaybackQuality().totalVideoFrames,dropped:v.getVideoPlaybackQuality().droppedVideoFrames}:null})()"
                    before=wait(lambda:page.js(snapshot));time.sleep(3)
                    after=wait(lambda:page.js(snapshot));assert after['time']>before['time']and after['frames']>before['frames']
                    row['playback']={'before':before,'after':after}
                    assert click('.ytp-fullscreen-button');wait(lambda:page.js('!!document.fullscreenElement'))
                    wait(lambda:browser.state()['native']['fullscreen']and not browser.state()['native']['toolbar_visible']);row['native_fullscreen']=browser.state()['native'];browser.command('escape');wait(lambda:not browser.state()['native']['fullscreen']and page.js('!document.fullscreenElement'));row['escape_restores']=True
                row['passed']=True
            except Exception as e:
                row['error']=repr(e)
                try:row['page']=page.js("({url:location.href,title:document.title,text:document.body?.innerText.slice(0,1800),visible:document.visibilityState,playError:window.ytPlayError,video:(()=>{let v=document.querySelector('video');return v?{error:v.error?.code||null,ready:v.readyState,network:v.networkState,paused:v.paused,time:v.currentTime,buffered:v.buffered.length,frames:v.getVideoPlaybackQuality().totalVideoFrames,vp9:v.canPlayType('video/webm; codecs=\"vp9\"'),h264:v.canPlayType('video/mp4; codecs=\"avc1.42E01E\"')}:null})(),player:window.ytInitialPlayerResponse?.playabilityStatus||null})")
                except Exception:pass
            try:
                row['network']=network(page.events)
                screenshot=page.call('Page.captureScreenshot',format='png',captureBeyondViewport=False);(out/(name+'.png')).write_bytes(base64.b64decode(screenshot['data']))
            except Exception:pass
            row['broker_alive']=browser.process.poll()is None;save();print(name, 'passed'if row.get('passed')else'not verified',flush=True)
        browser.close();assert browser.process.returncode==0;result['all_passed']=all(r.get('passed',False)for r in result['cases']);result['broker_exited_cleanly']=True
    finally:browser.close();server.shutdown();save()
if __name__=='__main__':main()
