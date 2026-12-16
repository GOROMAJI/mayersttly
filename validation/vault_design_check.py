import sys,time,json,subprocess,argparse,hashlib,socket
from pathlib import Path
PROJECT=Path(__file__).resolve().parents[1];R=PROJECT.parent.parent;sys.path.insert(0,str(PROJECT/'validation'))
from performance_check import Browser
from site_check import wait
parser=argparse.ArgumentParser();parser.add_argument('--scales',nargs='+',default=['1','1.25','1.5','2']);args=parser.parse_args()
out=PROJECT/'reports/stage5-0.10.0';out.mkdir(exist_ok=True)
class ScaleBrowser(Browser):
 def start(self,url=None,native_only=False):
  self.directory.mkdir(parents=True,exist_ok=False);self.control=self.directory/'control';self.control.mkdir();sock=socket.socket();sock.bind(('127.0.0.1',0));self.port=sock.getsockname()[1];sock.close()
  flags=[str(self.app),'--velocity-profile='+str(self.profile),'--velocity-site-check='+str(self.control),'--remote-debugging-address=127.0.0.1','--remote-debugging-port='+str(self.port),*self.extra_args]
  self.log=(self.directory/'process.log').open('w',encoding='utf-8');self.process=subprocess.Popen(flags,stdout=self.log,stderr=self.log)
  wait(lambda:self.state().get('native'));self.initial_native=self.state()['native'];self.command('focus')
  if native_only:return None
  wait(lambda:self.targets());p=self.page(self.targets()[0]['url']);wait(lambda:p.js('window.fixtureReady===true'));return p
checks=[];runs=[]
def check(n,v):checks.append({'check':n,'passed':bool(v)});assert v,n
for scale in args.scales:
 run=R/'work'/f'stage3-08-{scale}-{time.time_ns()}';profile=run/'profile';profile.mkdir(parents=True)
 seed={'history':[{'url':'https://example.com/a','title':'Rust Handbook 42','visited':int(time.time())},{'url':'https://example.com/b','title':'Music','visited':int(time.time())}], 'bookmarks':[{'url':'https://example.com/a','title':'Rust Handbook 42','visited':1},{'url':'https://example.com/b','title':'Music','visited':2}], 'downloads':[]}
 (profile/'library.json').write_text(json.dumps(seed),encoding='utf-8')
 b=ScaleBrowser(PROJECT/'runtime-0.10.0/velocity_cef.exe',run/'launch',profile,extra_args=('--force-device-scale-factor='+scale,'--velocity-ui-check=1'))
 try:
  p=b.start();b.command('resize',width=1000,height=760);b.command('focus')
  check(scale+' CEF scale',abs(b.state()['ui']['device_scale_factor']-float(scale))<.01)
  b.command('browser_key',key=188,flags=4);wait(lambda:b.state()['ui']['settings_open'])
  check(scale+' Ctrl+, settings',len(b.state()['tabs'])==2)
  check(scale+' settings adds no renderer',b.state()['resident_views']==1 and len(b.targets())==1)
  fit_width=max(800,int(1700/float(scale)));fit_height=max(500,int(1000/float(scale)));b.command('resize',width=fit_width,height=fit_height)
  wait(lambda:len(b.state()['ui']['settings_buttons'])>=9)
  for section in range(8):
   b.command('native_action',command=66 if section==7 else 54 if section==6 else 40+section);time.sleep(.12)
   check(scale+' settings section '+str(section),b.state()['ui']['settings_section']==section)
   ui=b.state()['ui'];client=b.state()['native']['client']
   check(scale+' controls fit '+str(section),all(v['rect'][0]>=0 and v['rect'][1]>=86 and v['rect'][0]+v['rect'][2]<=client[0]+1 and v['rect'][1]+v['rect'][3]<=client[1]+1 for v in ui['settings_buttons'] if v['drawn']))
  b.command('native_action',command=66);b.command('native_action',command=67)
  imported=run/'ui-fixture.csv';imported.write_text('url,username,password\n'+''.join(f'https://fixture-{i}.test,user-{i},Fixture-only-pass-{i}\n'for i in range(8)),encoding='utf-8')
  b.command('vault_import',path=str(imported),passwords=True);wait(lambda:b.state()['vault']['dialog']);b.command('native_action',command=77);wait(lambda:b.state()['vault']['count']==8)
  b.command('resize',width=800,height=500);time.sleep(.4);ui=b.state()['ui'];client=b.state()['native']['client']
  check(scale+' unlocked vault controls fit minimum window',all(v['rect'][0]>=0 and v['rect'][1]>=86 and v['rect'][0]+v['rect'][2]<=client[0]+1 and v['rect'][1]+v['rect'][3]<=client[1]+1 for v in ui['settings_buttons'] if v['drawn']and v['id']<6000))
  b.command('native_action',command=76);b.command('vault_select',index=0);check(scale+' vault next page selects original record',b.state()['vault']['selected']==6)
  b.command('native_action',command=68);check(scale+' vault lock removes records',not b.state()['vault']['unlocked'])
  b.command('resize',width=1000,height=760)
  b.command('native_action',command=40)
  if scale=='1':
   subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(PROJECT/'validation/Inspect-DesignUI.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'uia-settings.json'),'-InvokeName','Светлая тема'],check=True,timeout=20)
   wait(lambda:b.state()['ui']['appearance']['light']);check('UIA invokes real light-theme button',True)
  else:b.command('native_action',command=29)
  b.command('native_action',command=41);b.command('native_action',command=48);b.command('native_action',command=31)
  check(scale+' appearance applied',b.state()['ui']['appearance']=={'light':True,'mascots':3,'decor':False})
  b.command('native_action',command=42);b.command('native_action',command=50)
  b.command('focus');before=b.state()['ui']['focused'];b.command('native_key',key=9,flags=0)
  wait(lambda:b.state()['ui']['focused'] is not None and b.state()['ui']['focused']!=before)
  focused1=b.state()['ui']['focused'];b.command('native_key',key=9,flags=0);wait(lambda:b.state()['ui']['focused'] is not None and b.state()['ui']['focused']!=focused1);focused2=b.state()['ui']['focused'];check(scale+' Tab moves focus',focused1['rect']!=focused2['rect'])
  b.command('native_key',key=9,flags=2);wait(lambda:b.state()['ui']['focused']['rect']==focused1['rect']);check(scale+' Shift+Tab returns',True)
  b.command('native_key',key=87,flags=4);wait(lambda:not b.state()['ui']['settings_open']);check(scale+' Ctrl+W closes native settings tab',len(b.state()['tabs'])==1)
  b.command('resize',width=1400,height=850);b.command('native_key',key=72,flags=4);wait(lambda:b.state()['ui']['library']['open'])
  expected_overlay=False;check(scale+' panel follows actual available width',b.state()['ui']['library']['overlay']==expected_overlay)
  wait(lambda:b.state()['ui']['focused'] is not None and b.state()['ui']['focused']['id']==900);time.sleep(.6)
  for key in [52,50]:b.command('native_key',key=key,flags=0)
  wait(lambda:b.state()['ui']['library']['filter']=='42');check(scale+' filter matches right history',b.state()['ui']['library']['matches']==1 and 'Rust' in b.state()['ui']['library']['rows'][0])
  if scale=='1':
   b.command('native_action',command=21)
   wait(lambda:b.state()['ui']['focused'] is not None and b.state()['ui']['focused']['id']==900);time.sleep(.6)
   for key in [52,50]:b.command('native_key',key=key,flags=0)
   wait(lambda:b.state()['ui']['library']['matches']==1 and b.state()['ui']['library']['filter']=='42')
   subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(PROJECT/'validation/Inspect-DesignUI.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/'uia-filtered-bookmark.json'),'-InvokeName','Удалить'],check=True,timeout=20)
   wait(lambda:[x['title'] for x in json.loads((profile/'library.json').read_text(encoding='utf-8'))['bookmarks']]==['Music']);check('Filtered bookmark delete removes correct original record',True)
   b.command('native_action',command=20)
   wait(lambda:b.state()['ui']['focused'] is not None and b.state()['ui']['focused']['id']==900);time.sleep(.6)
   for key in [52,50]:b.command('native_key',key=key,flags=0)
   wait(lambda:b.state()['ui']['library']['matches']==1)
  b.command('resize',width=1000,height=760);wait(lambda:not b.state()['ui']['library']['overlay']);check(scale+' narrow panel docks',True)
  time.sleep(.7);panel=b.state()['ui']['library'];check(scale+' overlay keeps actual full height',panel['shown'] and panel['rect'][3]>=b.state()['native']['client'][1]-87)
  b.command('native_key',key=122,flags=0);wait(lambda:b.state()['native']['fullscreen']);wait(lambda:not b.state()['ui']['library']['rows']);check(scale+' fullscreen hides overlay rows',True)
  b.command('native_key',key=27,flags=0);wait(lambda:not b.state()['native']['fullscreen'] and bool(b.state()['ui']['library']['rows']));check(scale+' Esc restores overlay',True)
  b.command('resize',width=1400,height=850);time.sleep(.6);expected_overlay=False;wait(lambda:b.state()['ui']['library']['overlay']==expected_overlay);check(scale+' panel adapts back to available width',True)
  b.command('native_key',key=27,flags=0);wait(lambda:not b.state()['ui']['library']['open']);check(scale+' Esc closes panel',True)
  b.command('native_action',command=37);wait(lambda:b.state()['ui']['menu_open']);b.command('native_key',key=27,flags=0);wait(lambda:not b.state()['ui']['menu_open']);check(scale+' menu opens and Esc closes',True)
  for attempt in range(3):
   b.command('focus');wait(lambda:b.state()['native']['active']);wait(lambda:p.js('document.hasFocus()'));time.sleep(.6);b.command('native_key',key=188,flags=4)
   try:wait(lambda:b.state()['ui']['settings_open'],3);break
   except AssertionError:
    if attempt==2:raise;b.command('native_action',command=40)
  b.command('native_action',command=28)
  b.command('resize',width=fit_width,height=fit_height);b.command('focus');time.sleep(.4)
  subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(PROJECT/'validation/Capture-TestWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/f'settings-scale-{scale}.png')],check=True,timeout=20)
  row={'initial_native':b.initial_native,'scale':scale,'native':b.state()['native'],'ui':b.state()['ui'],'profile':str(profile)};runs.append(row)
  if scale!='1':b.command('native_key',key=87,flags=4);wait(lambda:len(b.state()['tabs'])==1)
  b.close()
  b=ScaleBrowser(PROJECT/'runtime-0.10.0/velocity_cef.exe',run/'restart',profile,extra_args=('--force-device-scale-factor='+scale,'--velocity-ui-check=1'));p=b.start(native_only=scale=='1')
  if scale=='1':
   check('Native settings tab restores',b.state()['ui']['settings_open'])
   check('Native restore has no resident web page',b.state()['resident_views']==0)
   b.command('native_key',key=84,flags=4);wait(lambda:bool(b.targets()));wait(lambda:b.state()['resident_views']==1);check('Ctrl+T after native-only restore opens web view',True)
  check(scale+' preferences survive restart',b.state()['ui']['appearance']=={'light':False,'mascots':3,'decor':False} and b.state()['ui']['engine']=='yandex')
  print('Scale completed',scale,flush=True)
 finally:
  b.close();(out/'ui-checks.json').write_text(json.dumps({'checks':checks,'runs':runs,'passed':len(runs)==len(args.scales) and all(c['passed']for c in checks),'scale_method':'CEF process force-device-scale-factor; system Windows scale unchanged; no physical monitor transition claimed'},ensure_ascii=False,indent=2),encoding='utf-8')
print('Passed',len(checks),flush=True)
