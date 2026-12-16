import sys,time,json,threading,http.server,hashlib
from pathlib import Path
PROJECT=Path(__file__).resolve().parents[1];R=PROJECT.parent.parent;sys.path.insert(0,str(PROJECT/'validation'))
from performance_check import Browser,Handler,metrics
out=PROJECT/'reports/design-0.7.0';server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start();origin=f'http://127.0.0.1:{server.server_port}'
result={'method':'One sequential run/version; same local workload 500 cards + explicit 4 MiB/tab; 1/10/30 fully loaded tabs and lazy session restore. Warm OS cache. Test-only state polling and disable-features=CalculateNativeWinOcclusion on BOTH versions, to control Windows occlusion of background views; these are not default-launch measurements. 3s process-tree samples; working sets double-count shared pages. No switch latency claim.','dll_sha256':{v:hashlib.sha256((PROJECT/f'runtime-{v}/velocity_cef.dll').read_bytes()).hexdigest() for v in ['0.6.1','0.7.0']},'runs':[x for x in json.loads((out/'loaded-comparison.json').read_text(encoding='utf-8'))['runs'] if x['version']=='0.6.1']}
try:
 for v in ['0.7.0']:
  d=R/'work'/f'loaded-compare-{time.time_ns()}';app=PROJECT/f'runtime-{v}/velocity_cef.exe';b=Browser(app,d,d/'profile',controlled_foreground=True);row={'version':v,'memory':{}};result['runs'].append(row)
  try:
   p=b.start(origin+'/workload?tab=0');row['layout_ms']=p.js('runWorkload()');time.sleep(2);row['memory']['1']=metrics(b.process,3)
   for i in range(1,30):
    b.command('new_tab',url=origin+f'/workload?tab={i}');p=b.page(origin+f'/workload?tab={i}')
    if i in (9,29):time.sleep(2);row['memory'][str(i+1)]=metrics(b.process,3);print(v,i+1,flush=True)
   time.sleep(1.2);snapshot=(d/'profile/session.json').read_bytes();b.command('close_others');time.sleep(2);row['memory']['after_close_29']=metrics(b.process,3);b.close();(d/'profile/session.json').write_bytes(snapshot)
   b=Browser(app,d/'restart',d/'profile',controlled_foreground=True);b.start();s=b.state();assert len(s['tabs'])==30 and s['resident_views']==1;row['restored_resident_views']=s['resident_views'];time.sleep(2);row['memory']['restored_30_lazy']=metrics(b.process,3);row['passed']=True
  finally:b.close();(out/'loaded-comparison.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
 result['passed']=True;(out/'loaded-comparison.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
finally:server.shutdown()
