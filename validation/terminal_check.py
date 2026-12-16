import sys,time,json,base64
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from performance_check import Browser,metrics
from site_check import wait
out=P/'reports/terminal-0.11.0';out.mkdir(exist_ok=True,parents=True)
d=P.parent.parent/'work'/f'terminal-check-{time.time_ns()}'
b=Browser(P/'runtime-0.11.0/velocity_cef.exe',d,d/'profile')
checks={}
try:
 p=b.start();wait(lambda:p.js('[...document.images].every(i=>i.complete&&i.naturalWidth>0)'))
 checks['default_static_terminal']=p.js("document.documentElement.dataset.scene==='terminal'&&getComputedStyle(document.querySelector('.mascot')).display==='none'")
 time.sleep(.8);checks['welcome_dismissed']=p.js("!document.documentElement.classList.contains('welcoming')")
 for scene in ['terminal','camp','street']:
  p.js(f"sceneSelect.value='{scene}';sceneSelect.dispatchEvent(new Event('change'));true")
  checks[scene+'_selected']=p.js(f"document.documentElement.dataset.scene==='{scene}'")
  time.sleep(.3)
  (out/f'{scene}.png').write_bytes(base64.b64decode(p.call('Page.captureScreenshot',format='png')['data']))
 p.js("motionToggle.checked=false;motionToggle.dispatchEvent(new Event('change'));true")
 checks['motion_disabled']=p.js("document.documentElement.classList.contains('still')&&[...document.getAnimations()].every(a=>a.playState!=='running')")
 p.call('Page.reload');wait(lambda:p.js("window.fixtureReady===true&&document.documentElement.dataset.scene==='street'"))
 checks['preferences_survive_reload']=p.js("document.documentElement.classList.contains('still')")
 p.call('Emulation.setEmulatedMedia',features=[{'name':'prefers-reduced-motion','value':'reduce'}]);p.js("motionToggle.checked=true;motionToggle.dispatchEvent(new Event('change'));true")
 checks['reduced_motion']=p.js("document.documentElement.classList.contains('still')")
 for w,h in [(800,500),(1280,720),(480,750)]:
  p.call('Emulation.setDeviceMetricsOverride',width=w,height=h,deviceScaleFactor=1,mobile=False)
  checks[f'no_horizontal_overflow_{w}']=p.js('document.documentElement.scrollWidth<=innerWidth')
 p.call('Emulation.clearDeviceMetricsOverride');p.call('Emulation.setEmulatedMedia',features=[])
 checks['search_google']=p.js("form.action==='https://www.google.com/search'")
 p.js("button.click();true");checks['search_yandex']=p.js("form.action==='https://yandex.ru/search/'&&document.querySelector('#query').name==='text'")
 checks['no_network_animation']=p.js("!document.querySelector('canvas,video,iframe')&&[...document.images].every(i=>new URL(i.src).protocol==='file:')")
 rows={}
 for scene in ['terminal','camp','street']:
  p.js(f"sceneSelect.value='{scene}';motionToggle.checked=true;applyAppearance();true");time.sleep(1)
  rows[scene]=metrics(b.process,3)
 p.js("sceneSelect.value='camp';motionToggle.checked=true;applyAppearance();true")
 checks['pixel_fire_steps']=p.js("getComputedStyle(document.querySelector('.fire')).animationTimingFunction==='steps(4)'")
 p.js("sceneSelect.value='street';applyAppearance();document.getAnimations().filter(a=>['mask-visit','lightning'].includes(a.animationName)).forEach(a=>{a.pause();a.currentTime=14200});true")
 checks['mask_and_lightning_synchronized']=p.js("Number(getComputedStyle(document.querySelector('.haunt')).opacity)>.5&&Number(getComputedStyle(document.querySelector('.lightning')).opacity)>0")
 (out/'street-lightning.png').write_bytes(base64.b64decode(p.call('Page.captureScreenshot',format='png')['data']))
 p.js("motionToggle.checked=false;applyAppearance();true")
 checks['disable_mid_flash_hides_mask']=p.js("getComputedStyle(document.querySelector('.haunt')).opacity==='0'&&getComputedStyle(document.querySelector('.lightning')).display==='none'")
 checks['pixel_backgrounds']=p.js("getComputedStyle(document.querySelector('.street')).backgroundImage.includes('background-street-pixel.png')&&getComputedStyle(document.querySelector('.street')).imageRendering==='pixelated'")
 assert all(checks.values()),checks
 result={'passed':True,'checks':checks,'scene_metrics':rows,'method':'Isolated CEF profile, CDP functional checks and screenshots; 3s process-tree samples per scene, warm cache, one run; not a comparative speed benchmark.'}
 (out/'checks.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8');print(json.dumps(checks));print('Passed',len(checks))
finally:b.close()
