"""Bounded scene endurance: 3 minutes/animated scene, isolated data, local assets only."""
import argparse,json,time,statistics
from pathlib import Path
from performance_check import Browser,metrics
from site_check import wait

class BackgroundBrowser(Browser):
 viewport_target=None
 def command(self,action,**kw):
  if action=='focus':return self.state()
  return super().command(action,**kw)

def park_owned_window(browser):
 import ctypes as C
 from ctypes import wintypes as W
 user=C.WinDLL('user32',use_last_error=True);callback=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
 user.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)];user.IsWindowVisible.argtypes=[W.HWND];user.IsWindowVisible.restype=W.BOOL
 user.SetWindowPos.argtypes=[W.HWND,W.HWND,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT];user.EnumWindows.argtypes=[callback,W.LPARAM]
 @callback
 def each(hwnd,_):
  pid=W.DWORD();user.GetWindowThreadProcessId(hwnd,C.byref(pid))
  if pid.value==browser.process.pid and user.IsWindowVisible(hwnd):
   if not user.SetWindowPos(hwnd,None,-32000,-32000,0,0,0x15):raise C.WinError(C.get_last_error())
  return True
 user.EnumWindows(each,0)

def main():
 parser=argparse.ArgumentParser();parser.add_argument('--app',type=Path,required=True);parser.add_argument('--output',type=Path,required=True);a=parser.parse_args()
 out=a.output.resolve();out.mkdir(parents=True,exist_ok=False)
 b=BackgroundBrowser(a.app.resolve(),out/'launch',out/'profile',controlled_foreground=True);result={'passed':False,'phases':{},'method':'One isolated persistent CEF profile; 180 seconds per live scene; 3s process-tree samples. Owned window parked outside the visible monitor area on the same virtual desktop; driver activation suppressed. CalculateNativeWinOcclusion disabled only in this test so a covered window continues rendering; warm cache and CDP automation; CPU 100%=one logical core; working sets double-count shared pages. A bounded stability observation, not proof of no leaks.'}
 def save():(out/'summary.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
 try:
  page=b.start();result['native_geometry']=b.state()['native'];park_owned_window(b);errors=[];page.call('Runtime.enable');document_epoch=page.js('performance.timeOrigin')
  base=page.js('document.querySelectorAll("*").length')
  for scene in ['camp','street']:
   page.js(f"sceneSelect.value='{scene}';motionToggle.checked=true;applyAppearance(true);true")
   started=time.monotonic();samples=[];result['phases'][scene]={'samples':samples}
   while time.monotonic()-started<180:
    assert b.process.poll() is None
    observation=page.js("({scene:root.dataset.scene,hidden:document.hidden,lines:sky.children.length,elements:document.querySelectorAll('*').length,timer:skyTimer!==0,epoch:performance.timeOrigin,activeAnimations:document.getAnimations().filter(a=>a.playState==='running').length})")
    assert observation['epoch']==document_epoch and observation['scene']==scene and observation['lines']<=4 and observation['elements']<=base+4 and not observation['hidden'], {'base_elements':base,'observed':observation}
    if scene=='camp':assert observation['timer']
    else:assert not observation['timer'] and observation['lines']==0
    m=metrics(b.process,3);samples.append({'elapsed_s':round(time.monotonic()-started,1),'page':observation,'metrics':m});save()
    print('Endurance',scene,round(time.monotonic()-started),'s',m['private_commit_mib'],'MiB commit',flush=True)
    time.sleep(min(10,max(0,180-(time.monotonic()-started))))
   commits=[x['metrics']['private_commit_mib'] for x in samples]
   result['phases'][scene]['private_commit_range_mib']=[min(commits),max(commits)]
   result['phases'][scene]['first_to_last_commit_delta_mib']=round(commits[-1]-commits[0],2);save()
  page.js("sceneSelect.value='camp';applyAppearance();true");wait(lambda:page.js('skyTimer!==0'))
  b.command('native_action',command=66);wait(lambda:page.js('document.hidden&&skyTimer===0&&sky.children.length===0'))
  hidden=[];result['phases']['hidden']={'samples':hidden}
  for i in range(4):
   assert page.js("document.hidden&&skyTimer===0&&sky.children.length===0&&[...document.getAnimations()].every(a=>a.playState!=='running')")
   hidden.append(metrics(b.process,3));save();time.sleep(7)
  b.command('native_action',command=33);wait(lambda:page.js('!document.hidden&&skyTimer!==0'))
  for i in range(30):
   scene=['camp','street','terminal'][i%3];page.js(f"sceneSelect.value='{scene}';applyAppearance();true")
   assert page.js('sky.children.length<=1&&document.querySelectorAll("*").length<='+str(base+4))
  result['scene_switches_without_node_accumulation']=30
  page.js("motionToggle.checked=false;applyAppearance();true")
  assert page.js("skyTimer===0&&sky.children.length===0&&[...document.getAnimations()].every(a=>a.playState!=='running')")
  result['phases']['static']={'metrics':metrics(b.process,5)}
  exceptions=[e for e in page.events if e.get('method')=='Runtime.exceptionThrown'];assert not exceptions,exceptions
  result['uncaught_page_exceptions']=0
  b.close();assert b.process.returncode==0;result['clean_exit']=True;result['passed']=True;save();print('Scene endurance passed',flush=True)
 except BaseException as e:result['error']=repr(e);save();raise
 finally:b.close();save()
if __name__=='__main__':main()
