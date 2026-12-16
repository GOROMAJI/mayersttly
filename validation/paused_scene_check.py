"""Focused regression for the stage 6 pseudo-element pause fix; owned background window."""
import argparse,json,time
from pathlib import Path
from scene_endurance_check import BackgroundBrowser,park_owned_window
from performance_check import metrics
from site_check import wait

def main():
 q=argparse.ArgumentParser();q.add_argument('--app',type=Path,required=True);q.add_argument('--output',type=Path,required=True);a=q.parse_args();out=a.output.resolve();out.mkdir(parents=True,exist_ok=False)
 b=BackgroundBrowser(a.app.resolve(),out/'launch',out/'profile',controlled_foreground=True);checks={};result={'passed':False,'checks':checks,'scope':'New 0.13.0 CSS; pseudo-element pause, native hiding, static and reduced-motion; visible scene smoke, not another six-minute endurance run.'}
 def check(name,value):checks[name]=bool(value);print(name,bool(value),flush=True);assert value,name
 def save():(out/'summary.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
 try:
  p=b.start();park_owned_window(b);p.call('Runtime.enable');epoch=p.js('performance.timeOrigin');result['geometry']=b.state()['native']
  for scene in ['camp','street']:
   p.js(f"sceneSelect.value='{scene}';motionToggle.checked=true;applyAppearance(true);true")
   time.sleep(2);check(scene+' visibly running',p.js("!document.hidden&&document.getAnimations().some(a=>a.playState==='running')&&performance.timeOrigin==="+str(epoch)))
   result[scene+'_metrics']=metrics(b.process,3)
   p.js("motionToggle.checked=false;applyAppearance();true")
   check(scene+' static pauses all animations including pseudo elements',p.js("skyTimer===0&&document.getAnimations().every(a=>a.playState!=='running')"))
  p.js("sceneSelect.value='camp';motionToggle.checked=true;applyAppearance(true);true")
  check('firelight pseudo element runs when enabled',p.js("document.getAnimations().some(a=>a.animationName==='firelight'&&a.effect.pseudoElement==='::before'&&a.playState==='running')"))
  b.command('native_action',command=66);wait(lambda:p.js('document.hidden&&skyTimer===0'))
  check('hidden pauses ordinary and pseudo animations',p.js("document.getAnimations().every(a=>a.playState==='paused')"))
  time.sleep(.3);before=p.js("document.getAnimations().map(a=>({name:a.animationName,pseudo:a.effect.pseudoElement,time:a.currentTime}))")
  time.sleep(10);after=p.js("document.getAnimations().map(a=>({name:a.animationName,pseudo:a.effect.pseudoElement,time:a.currentTime}))")
  result['hidden_animation_times']={'before':before,'after':after};check('hidden animation clocks remain frozen for ten seconds',before==after)
  b.command('native_action',command=33);wait(lambda:p.js('!document.hidden&&skyTimer!==0'))
  check('return resumes firelight and actors',p.js("['firelight','actor-idle'].every(name=>document.getAnimations().some(a=>a.animationName===name&&a.playState==='running'))"))
  p.call('Emulation.setEmulatedMedia',features=[{'name':'prefers-reduced-motion','value':'reduce'}]);wait(lambda:p.js("root.classList.contains('still')"))
  check('reduced motion removes pseudo animations',p.js("!document.getAnimations().some(a=>a.playState==='running')&&skyTimer===0"))
  p.call('Emulation.setEmulatedMedia',features=[]);p.js("motionToggle.checked=false;applyAppearance(true);true")
  check('manual static camp clears sky and pauses pseudo light',p.js("sky.children.length===0&&skyTimer===0&&document.getAnimations().every(a=>a.playState!=='running')"))
  check('no page reload',p.js('performance.timeOrigin==='+str(epoch)))
  check('no uncaught page exceptions',not [e for e in p.events if e.get('method')=='Runtime.exceptionThrown'])
  b.close();check('clean process exit',b.process.returncode==0);result['passed']=True;save();print('Pause fix passed',len(checks),flush=True)
 except BaseException as e:result['error']=repr(e);save();raise
 finally:b.close();save()
if __name__=='__main__':main()
