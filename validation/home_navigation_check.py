import sys,time,json,base64,urllib.parse
from pathlib import Path
PROJECT=Path(__file__).resolve().parents[1];R=PROJECT.parent.parent;sys.path.insert(0,str(PROJECT/'validation'))
from performance_check import Browser
from site_check import wait
out=PROJECT/'reports/design-0.7.0';run=R/'work'/f'home-navigation-{time.time_ns()}';b=Browser(PROJECT/'runtime-0.7.0/velocity_cef.exe',run,run/'profile');checks=[]
try:
 p=b.start();home=p.js('location.href');p.call('Fetch.enable',patterns=[{'urlPattern':'https://www.google.com/*','requestStage':'Request'},{'urlPattern':'https://yandex.ru/*','requestStage':'Request'}])
 for q,host,key,expected in [('y кот & dog#?','yandex.ru','text','кот & dog#?'),('g rust browser','www.google.com','q','rust browser'),('javascript:alert(1)','www.google.com','q','javascript:alert(1)')]:
  p.events.clear();p.js("document.querySelector('#query').value="+json.dumps(q)+";document.querySelector('form').requestSubmit();true")
  def paused():
   found=next((e['params']for e in p.events if e.get('method')=='Fetch.requestPaused'),None)
   if found:return found
   while True:
    event=json.loads(p.ws.recv());p.events.append(event)
    if event.get('method')=='Fetch.requestPaused':return event['params']
  e=wait(paused);u=urllib.parse.urlsplit(e['request']['url']);assert u.hostname==host and urllib.parse.parse_qs(u.query)[key]==[expected]
  checks.append({'input':q,'host':host,'query_encoded':True});p.call('Fetch.fulfillRequest',requestId=e['requestId'],responseCode=200,responseHeaders=[{'name':'Content-Type','value':'text/html'}],body=base64.b64encode(b'<!doctype html><title>Intercepted test navigation</title>').decode());wait(lambda:p.js('location.href')==e['request']['url']);p.navigate(home);wait(lambda:p.js('window.fixtureReady===true'))
 (out/'home-navigation.json').write_text(json.dumps({'passed':True,'method':'Real form submissions; Google/Yandex requests intercepted before network and answered locally.','checks':checks},ensure_ascii=False,indent=2),encoding='utf-8');print(checks)
finally:b.close()
