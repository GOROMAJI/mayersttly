"""0.14 visual regression, isolated profile; refuses virtual-desktop switching."""
import sys,time,json,base64,threading,subprocess
from pathlib import Path
P=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(P/'validation'))
from desktop_guard import DesktopGuard
from performance_check import Browser
from site_check import wait
guard=DesktopGuard();original=subprocess.Popen
class GuardedPopen(original):
 def __init__(self,args,*pargs,**kw):
  owned=isinstance(args,list) and str(args[0]).lower().endswith('velocity_cef.exe')
  if owned:guard.ensure_current()
  super().__init__(args,*pargs,**kw)
subprocess.Popen=GuardedPopen
out=P/'reports/polish-0.14.0';out.mkdir(parents=True,exist_ok=True)
work=P/'work'/('polish-'+str(time.time_ns()))
b=Browser(P/'runtime-0.14.0/velocity_cef.exe',work,work/'profile',extra_args=('--velocity-ui-check=1',));checks={};failures=[];stop=threading.Event()
def monitor():
 local=DesktopGuard()
 if local.desktop!=guard.desktop:
  failures.append('Monitor anchored on a different desktop');return
 while not stop.wait(.25):
  try:local.ensure_current();local.check_owned(b,startup=True)
  except Exception as e:
   failures.append(str(e))
   if b.process and b.process.poll() is None:b.process.terminate()
   return
threading.Thread(target=monitor,daemon=True).start()
try:
 p=b.start();guard.check_owned(b)
 checks['only_two_scenes']=p.js("[...sceneSelect.options].map(x=>x.value).join(',')==='terminal,camp'")
 p.js("sceneSelect.value='camp';motionToggle.checked=true;applyAppearance();true")
 checks['glass']=p.js("getComputedStyle(form).backdropFilter.includes('blur')")
 checks['atlas']=p.js("getComputedStyle(document.querySelector('.actor')).backgroundImage.includes('mascots-idle-8.png')")
 checks['eight_poses']=p.js("document.getAnimations().filter(x=>x.animationName==='actor-idle-eight').every(a=>a.effect.getKeyframes().length===9)")
 wait(lambda:p.js("[...document.images].every(i=>i.complete&&i.naturalWidth>0)"))
 for scene in ['terminal','camp']:
  p.js(f"sceneSelect.value='{scene}';applyAppearance();true");time.sleep(.4)
  (out/(scene+'.png')).write_bytes(base64.b64decode(p.call('Page.captureScreenshot',format='png')['data']))
 p.js("motionToggle.checked=false;applyAppearance();true")
 checks['static_paused']=p.js("document.getAnimations().every(x=>x.playState==='paused'||x.playState==='finished')")
 checks['static_no_blur']=p.js("getComputedStyle(form).backdropFilter==='none'")
 p.js("motionToggle.checked=true;applyAppearance();true")
 p.call('Emulation.setEmulatedMedia',features=[{'name':'prefers-reduced-motion','value':'reduce'}])
 wait(lambda:p.js("document.documentElement.classList.contains('still')"));checks['reduced_motion']=True
 p.call('Emulation.setEmulatedMedia',features=[])
 p.js("localStorage.setItem('mayersttly.appearance',JSON.stringify({scene:'street',motion:false}));location.reload();true")
 time.sleep(.4);wait(lambda:p.js("window.fixtureReady===true"))
 checks['legacy_street_migration']=p.js("sceneSelect.value==='camp'&&JSON.parse(localStorage.getItem('mayersttly.appearance')).scene==='camp'")
 # Native command path exercises settings without giving web pages a privileged bridge.
 for command in [27,28,29,40,41,42,43,44,45,54,66]:
  guard.ensure_current();b.command('native_action',command=command);guard.check_owned(b)
  if command in [40,41,42,43,44,45,54,66]:
   expected={40:0,41:1,42:2,43:3,44:4,45:5,54:6,66:7}[command]
   checks['native_section_'+str(expected)]=b.state()['ui']['settings_section']==expected
  if command==40:
   for theme,action in [('light',29),('dark',28)]:
    b.command('native_action',command=action);guard.check_owned(b)
    subprocess.run(['powershell.exe','-NoProfile','-File',str(P/'validation/Capture-OwnWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/('native-settings-'+theme+'.png'))],check=True,creationflags=subprocess.CREATE_NO_WINDOW)
 for i in range(10):
  b.command('native_action',command=28+i%2);guard.check_owned(b)
 checks['theme_toggle_ten_times']=b.process.poll() is None
 for command in [20,21,22]:
  b.command('native_action',command=command)
  for theme in [28,29]:b.command('native_action',command=theme)
  checks['library_theme_'+str(command)]=b.process.poll() is None and b.state()['ui']['library']['shown']
 checks['desktop']=not failures
finally:
 stop.set();b.close()
 (out/'checks.json').write_text(json.dumps({'checks':checks,'desktop_failures':failures,'desktop':guard.desktop},ensure_ascii=False,indent=2),encoding='utf-8')
print(json.dumps(checks))
assert checks and all(checks.values()) and not failures
