"""Local integration check. Creates a fresh output directory and isolated profile."""
import argparse, hashlib, http.server, json, subprocess, threading, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PAYLOAD = bytes(range(256)) * 4096

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        if self.path in ('/small', '/slow'):
            slow = self.path == '/slow'
            self.send_response(200)
            self.send_header('Content-Type', 'application/octet-stream')
            self.send_header('Content-Disposition', 'attachment; filename="%s.bin"' % self.path[1:])
            self.send_header('Content-Length', str(len(PAYLOAD) * (64 if slow else 1)))
            self.end_headers()
            try:
                for _ in range(64 if slow else 1):
                    for i in range(0, len(PAYLOAD), 65536):
                        self.wfile.write(PAYLOAD[i:i+65536]); self.wfile.flush()
                        if slow: time.sleep(.05)
            except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError): pass
        else:
            body=b'<!doctype html><title>Velocity local library fixture</title><h1>Library fixture</h1>'
            self.send_response(200); self.send_header('Content-Type', 'text/html')
            self.send_header('Content-Length', str(len(body))); self.end_headers(); self.wfile.write(body)

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--app',type=Path,default=ROOT/'app-library/velocity_cef.exe');parser.add_argument('--output', type=Path, required=True)
    args=parser.parse_args();out=args.output.resolve();out.mkdir(parents=True,exist_ok=False)
    server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler)
    threading.Thread(target=server.serve_forever,daemon=True).start()
    origin='http://127.0.0.1:'+str(server.server_port)
    profile=out/'profile';downloads=out/'downloads';downloads.mkdir()
    base=[str(args.app.resolve()),'--velocity-profile='+str(profile),
          '--velocity-library-check='+str(downloads),'--velocity-test-origin='+origin]
    result={}
    try:
        for i in range(2):
            command=base+(['--url='+origin+'/page'] if i==0 else ['--velocity-library-read-only=1'])
            with (out/f'run{i}.log').open('w',encoding='utf-8') as log:
                process=subprocess.Popen(command,stdout=log,stderr=log)
                try:code=process.wait(timeout=40)
                except subprocess.TimeoutExpired:
                    process.kill();raise AssertionError('App did not close within 40 seconds')
            assert code==0, f'Process exit {code}'
            result[f'run{i}_exit']=code
            if i==0:
                report=json.loads((downloads/'result.json').read_text(encoding='utf-8'))
                assert report['finished'],report
                assert report['data']['history'], 'Real HTTP page missing in history'
                assert len(report['data']['bookmarks'])==1
                actions=json.loads((downloads/'actions.json').read_text(encoding='utf-8'))
                assert actions['removed_by_star'] and actions['removed_by_list']
                assert actions['tabs_after_opening']==3
                result['bookmark_remove_and_library_open']=True
                actual=(downloads/'small.bin').read_bytes()
                assert actual==PAYLOAD,'Downloaded bytes differ'
                result['download_sha256']=hashlib.sha256(actual).hexdigest()
                result['small_bytes']=len(actual)
                slow=next(d for d in report['data']['downloads'] if d['name']=='slow.bin')
                assert slow['status']=='Отменено' and 0<slow['received']<slow['total']
                result['cancel_received_bytes']=slow['received']
                disk=json.loads((profile/'library.json').read_text(encoding='utf-8'))
                assert disk['history']==[], 'Clear history not persisted'
                result['history_clear_persisted']=True
                (out/'before-restart.json').write_text(json.dumps(disk,ensure_ascii=False,indent=2),encoding='utf-8')
            else:
                initial=json.loads((downloads/'initial.json').read_text(encoding='utf-8'))
                assert len(initial['data']['bookmarks'])==1
                assert len(initial['data']['downloads'])==2
                assert {d['status'] for d in initial['data']['downloads']}=={'Готово','Отменено'}
                result['bookmarks_and_downloads_restored']=True
        result['passed']=True
    finally:
        server.shutdown()
        (out/'summary.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(json.dumps(result,ensure_ascii=False,indent=2))

if __name__=='__main__':main()
