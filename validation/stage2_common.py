import http.server
import json
import queue
import tempfile
import threading
import time
from contextlib import contextmanager
from pathlib import Path
from types import SimpleNamespace

import psutil
from collect_diagnostics import measure


@contextmanager
def session(args,key,row):
    from performance_check import Browser, Handler, wait
    if key=='B':
        import struct
        import zlib

        def chunk(tag, data):
            return struct.pack('>I',len(data))+tag+data+struct.pack('>I',zlib.crc32(tag+data))

        header=struct.pack('>IIBBBBB',3840,2160,8,2,0,0,0)
        scan=b'\0'+bytes((40,90,160))*3840
        png=(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',header)
             +chunk(b'IDAT',zlib.compress(scan*2160))+chunk(b'IEND',b''))
        fixture=(Path(__file__).parent/'fixtures/workload_v2.html').read_bytes()

        class HighHandler(Handler):
            def do_GET(self):
                image=self.path=='/4k.png'
                body=png if image else fixture
                self.send_response(200)
                self.send_header('Content-Type','image/png' if image else 'text/html; charset=utf-8')
                self.send_header('Content-Length',str(len(body)))
                self.send_header('Cache-Control','public, max-age=600')
                self.end_headers()
                self.wfile.write(body)

        Handler=HighHandler
    n = dict(probe=1,A=24,B=32,C=5,D=2,F=24)[key]
    with tempfile.TemporaryDirectory(prefix='mayer-stage2-') as name,             http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler) as server:
        profile = Path(name)/'profile'
        profile.mkdir()
        urls = [f'http://127.0.0.1:{server.server_port}/workload?tab={i}' for i in range(n)]
        tabs = [dict(url=u,title=f'Tab {i}',pinned=False) for i,u in enumerate(urls)]
        (profile/'session.json').write_text(json.dumps(dict(version=1,engine='google',active=n-1,tabs=tabs)),encoding='utf-8')
        if key=='F':
            from stage2_library import seed
            seed(profile)
        flags = ['--velocity-diagnostics=1','--velocity-ui-check=1']
        if key=='C':
            flags.append('--use-fake-device-for-media-stream')
        b = Browser(args.app,Path(name)/'run',profile,controlled_foreground=True,extra_args=flags)
        b.viewport_target = None
        env = SimpleNamespace(b=b,args=args,urls=urls,pages={})
        if key not in ('F','probe'):
            b.state=reader(b.state,row)
        threading.Thread(target=server.serve_forever,daemon=True).start()
        try:
            if key=='probe':
                b.start(launch_only=True)
                yield env
                return
            b.start()
            state = b.state()
            if len(state['tabs'])!=n or 'auto_discard_report' not in state:
                raise RuntimeError('Expected Stage 2 diagnostics and restored session')
            row['tabs']=n
            if key!='F':
                for i,url in enumerate(urls):
                    b.command('select',index=i)
                    page=b.page(url)
                    wait(lambda:page.js('window.fixtureReady===true'))
                    if key=='B':
                        env.pages[url]=page
                        if not page.js('!!document.querySelector("canvas").getContext("webgl")'):
                            print('WebGL unavailable:',i,flush=True)
                    if key=='B' and args.extra_mib_per_tab:
                        page.js(f'window.extra=new Uint8Array({args.extra_mib_per_tab}*1048576);extra.fill(42);true')
                if key!="B":
                    wait(lambda:b.state()["resident_views"]==n)
            yield env
        finally:
            server.shutdown()
            b.close()


def snapshot(b):
    state=b.state()
    m,_=measure(psutil.Process(b.process.pid),None,time.monotonic())
    return dict(memory=m,diagnostics=state['diagnostics'],governor=state['governor_report'],
                auto=state['auto_discard_report'],resident=state['resident_views'])


def diff(a,b):
    return {k:v-a['diagnostics'][k] for k,v in b['diagnostics'].items()
            if k.startswith(('auto_discard_','discard_','scroll_','tab_lifecycle_'))}


def result(row,**checks):
    row['checks']=checks
    return 'PASS' if all(checks.values()) else 'FAIL'


class StateUnavailable(OSError):
    pass


def reader(read,row):
    row['state_read_errors']=0
    pending=None

    def state():
        nonlocal pending
        deadline=time.monotonic()+5
        for attempt in range(3):
            if pending is not None:
                # A timed-out read may have completed with an obsolete snapshot.
                if pending.empty():
                    break
                pending=None
            if pending is None:
                pending=queue.Queue(1)
                def fetch(q):
                    try:
                        q.put(read())
                    except Exception as exc:
                        q.put(exc)
                threading.Thread(target=fetch,args=(pending,),daemon=True).start()
            try:
                value=pending.get(timeout=max(0,deadline-time.monotonic()))
            except queue.Empty:
                break
            pending=None
            if isinstance(value,(PermissionError,FileNotFoundError,json.JSONDecodeError)):
                if attempt==2 or deadline-time.monotonic()<=.5:
                    break
                time.sleep(.5)
                continue
            if isinstance(value,Exception):
                raise value
            if 'diagnostics' in value:
                row['last_diagnostics']=value['diagnostics']
            return value
        row['state_read_errors']+=1
        raise StateUnavailable('state.json unavailable after retries or 5 s')
    return state


def discard(b,row,tab_id,force,confirmed=False):
    item=dict(tab_id=tab_id,force=force,confirmed=confirmed)
    row.setdefault('requests',[]).append(item)
    state=b.command('native_action',command=84,**item)
    reply=state.get('discard_result')
    if not isinstance(reply,dict) or type(reply.get('ok')) is not bool:
        raise RuntimeError('No discard_result. Install the Task 16c runtime with diagnostics enabled.')
    item.update(seq=state['last_command'],result=reply)
    return reply


def tab_id(b,index):
    return b.state()['ui']['tabs'][index]['id']
