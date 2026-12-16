"""Repeated quiescent restart with 30 lazy tabs and an isolated profile."""
import argparse,http.server,json,threading
from pathlib import Path
from performance_check import Browser,Handler
def main():
    p=argparse.ArgumentParser();p.add_argument('--app',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    out=a.output.resolve();out.mkdir(parents=True,exist_ok=False);profile=out/'profile';profile.mkdir()
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start()
    origin=f'http://127.0.0.1:{server.server_port}'
    snapshot={'version':1,'engine':'google','active':29,'tabs':[{'title':'Restart fixture','url':origin+f'/workload?tab={i}'}for i in range(30)]}
    result={'runs':[]};browser=None
    try:
        for i in range(5):
            (profile/'session.json').write_text(json.dumps(snapshot))
            browser=Browser(a.app.resolve(),out/f'launch-{i+1}',profile);browser.start();s=browser.state()
            assert len(s['tabs'])==30 and s['resident_views']==1 and len(browser.targets())==1
            ready=round(browser.startup_ms,2);browser.close();assert browser.process.returncode==0
            result['runs'].append({'launch':i+1,'ready_ms':ready,'tabs':30,'resident_views':1,'exit':0});print('Restart',i+1,'passed',flush=True)
        result['passed']=True
    finally:
        if browser:browser.close()
        server.shutdown();(out/'summary.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':main()
