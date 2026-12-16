import sys,time,json,base64
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'validation'))
from performance_check import Browser,metrics
from site_check import wait
out=P/'reports/living-0.12.0';out.mkdir(exist_ok=True,parents=True)
d=P.parent.parent/'work'/f'terminal-check-{time.time_ns()}'
b=Browser(P/'runtime-0.12.0/velocity_cef.exe',d,d/'profile')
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
 p.js("sceneSelect.value='street';applyAppearance();document.getAnimations().filter(a=>['window-visit','lightning'].includes(a.animationName)).forEach(a=>{a.pause();a.currentTime=14200});true")
 checks['mask_and_lightning_synchronized']=p.js("Number(getComputedStyle(document.querySelector('.haunt')).opacity)>.5&&Number(getComputedStyle(document.querySelector('.lightning')).opacity)>0")
 (out/'street-lightning.png').write_bytes(base64.b64decode(p.call('Page.captureScreenshot',format='png')['data']))
 p.js("motionToggle.checked=false;applyAppearance();true")
 checks['disable_mid_flash_hides_mask']=p.js("getComputedStyle(document.querySelector('.haunt')).opacity==='0'&&getComputedStyle(document.querySelector('.lightning')).display==='none'")
 checks['pixel_backgrounds']=p.js("getComputedStyle(document.querySelector('.street')).backgroundImage.includes('background-street-pixel.png')&&getComputedStyle(document.querySelector('.street')).imageRendering==='pixelated'")

 p.js("sceneSelect.value='camp';motionToggle.checked=true;applyAppearance();window.skyStats={added:0,removed:0,max:0,slots:new Set(),texts:new Set()};window.skyObserver=new MutationObserver(records=>{records.forEach(r=>{skyStats.added+=r.addedNodes.length;skyStats.removed+=r.removedNodes.length;r.addedNodes.forEach(n=>{skyStats.slots.add(n.dataset.slot);skyStats.texts.add(n.textContent)})});skyStats.max=Math.max(skyStats.max,sky.children.length)});skyObserver.observe(sky,{childList:true});true")
 time.sleep(12)
 stats=p.js("({added:skyStats.added,removed:skyStats.removed,max:skyStats.max,texts:skyStats.texts.size,slots:skyStats.slots.size})")
 checks['random_sky_lines_spawn_and_expire']=stats['added']>=2 and stats['removed']>=1 and stats['max']<=4 and stats['texts']>=2 and stats['slots']>=2
 p.js('skyObserver.disconnect();true')
 positions=[]
 for n in range(4):
  p.js(f"document.getAnimations().filter(a=>a.animationName==='actor-idle').forEach(a=>{{a.pause();a.currentTime={n}*1700+600}});true")
  positions.append(p.js("[...document.querySelectorAll('.actor')].map(e=>getComputedStyle(e).backgroundPositionX)"))
  (out/f'camp-frame-{n}.png').write_bytes(base64.b64decode(p.call('Page.captureScreenshot',format='png')['data']))
 checks['both_characters_have_distinct_frames']=all(len(set(row[i] for row in positions))>=3 for i in [0,1])
 # Exercise true visibility through native settings; the hidden page must stop scheduling.
 b.command('native_action',command=66)
 wait(lambda:p.js('document.hidden'))
 checks['hidden_stops_sky_scheduler']=p.js("skyTimer===0&&sky.children.length===0&&document.documentElement.classList.contains('paused')")
 b.command('native_action',command=33)
 wait(lambda:p.js('!document.hidden'))
 checks['visible_resumes_sky_scheduler']=p.js('skyTimer!==0')
 p.js("sceneSelect.value='street';applyAppearance();true")
 rain_before=p.js("getComputedStyle(document.querySelector('.rain-near')).transform")
 time.sleep(.25)
 checks['rain_moves']=p.js("getComputedStyle(document.querySelector('.rain-near')).transform")!=rain_before
 checks['detailed_window_mascot']=p.js("getComputedStyle(document.querySelector('.window-mascot')).backgroundImage.includes('mascot-him-idle.png')&&getComputedStyle(document.querySelector('.haunt')).overflow==='hidden'")
 p.js("motionToggle.checked=false;applyAppearance();true")
 checks['static_stops_every_effect']=p.js("skyTimer===0&&sky.children.length===0&&getComputedStyle(document.querySelector('.rain')).display==='none'&&[...document.getAnimations()].every(a=>a.playState!=='running')")
 p.call('Emulation.setEmulatedMedia',features=[{'name':'prefers-reduced-motion','value':'reduce'}]);p.js("motionToggle.checked=true;applyAppearance();true")
 checks['reduced_motion_hides_rain']=p.js("getComputedStyle(document.querySelector('.rain')).display==='none'&&skyTimer===0")
 assert all(checks.values()),checks
 result={'passed':True,'checks':checks,'scene_metrics':rows,'sky_observation':stats,'method':'Isolated CEF profile, CDP functional checks and screenshots; 3s process-tree samples per scene, warm cache, one run; not a comparative speed benchmark.'}
 (out/'checks.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8');print(json.dumps(checks));print('Passed',len(checks))
finally:b.close()

