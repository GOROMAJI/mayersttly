'use strict';
// Decorative terminal code, bounded to six nodes and one low-frequency timer.
(()=>{
 const field=document.querySelector('#terminal-code');let timer=0,running=false,last=-1;
 const lines=[
  'let focus = true;', 'const noise = 0;', 'await browser.ready();',
  'fn main() { explore(); }', 'tabs.restore().lazy();', 'render({ mood: night });',
  'memory.release(idle);', 'const home = your.space;', 'git switch imagination',
  '// no rush. just flow.', 'scene.play("terminal");', 'let tomorrow = Some(you);',
  'await silence.listen();', 'while (curious) { open(); }', 'clock.tick(minutes);',
  'photo.save(LocalOnly);', 'const pace = yours;', 'theme.use("graphite");',
  'fn breathe() -> Calm {}', 'widgets.mount([clock]);', 'let pixels = alive;',
  'code.write("hello");', 'new Tab({ dream: true });', 'import { night } from sky;'
 ];
 function allowed(){return sceneSelect.value==='terminal'&&!gameModeActive&&motionToggle.checked&&!reduced.matches&&!document.hidden&&prefs.get('decor')!=='0';}
 function clear(){clearTimeout(timer);timer=0;field.replaceChildren();running=false;}
 function spawn(){
  if(!allowed()){clear();return;}
  const taken=new Set([...field.children].map(n=>Number(n.dataset.slot))),slots=[0,1,2,3,4,5].filter(n=>!taken.has(n));
  if(field.children.length<6&&slots.length){
   let index;do{index=Math.floor(Math.random()*lines.length);}while(index===last);last=index;
   const slot=slots[Math.floor(Math.random()*slots.length)],line=document.createElement('span');line.className='terminal-stream-line stream-slot-'+slot;line.dataset.slot=String(slot);line.textContent=lines[index];line.style.setProperty('--characters',String(lines[index].length));
   line.addEventListener('animationend',e=>{if(e.animationName==='terminal-code-life')line.remove();});field.append(line);
  }
  timer=setTimeout(spawn,550+Math.floor(Math.random()*200));
 }
 function sync(){if(allowed()){if(!running){running=true;spawn();}}else clear();}
 window.addEventListener('mayersttlyappearance',sync);document.addEventListener('visibilitychange',sync);reduced.addEventListener('change',sync);window.addEventListener('pagehide',clear);sync();
})();

// Twelve fixed columns, duplicated once for a seamless GPU-composited loop.
(()=>{
 const field=document.querySelector('#codeflow');
 const snippets=['use mayersttly::browser;','async fn explore() {','  let tabs = session.restore();','  render(frame.next());','  await pages.ready();','  memory.release(idle);','  theme.apply("midnight");','  return Ok(quiet);','}','// local. open. yours.','const motion = pixels.flow();','while (curious) { open(); }','git switch imagination','let focus = Some(now);','widgets.mount(clock);','cache.keep(recent);','request.paint();','fn main() -> Result<()> {','  browser.run().await','}'];
 function sync(){
  const visible=!gameModeActive&&sceneSelect.value==='codeflow'&&!document.hidden&&prefs.get('decor')!=='0';
  if(!visible){field.replaceChildren();return;}
  if(field.children.length)return;
  for(let col=0;col<12;col++){
   const lane=document.createElement('div');lane.className='codeflow-lane';lane.style.setProperty('--duration',(24+col*2)+'s');lane.style.setProperty('--delay',(-col*3)+'s');
   const text=Array.from({length:36},(_,row)=>String(row+1).padStart(3,'0')+'  '+snippets[(row+col*3)%snippets.length]).join('\n');
   for(let copy=0;copy<2;copy++){const block=document.createElement('pre');block.textContent=text;lane.append(block);}field.append(lane);
  }
 }
 window.addEventListener('mayersttlyappearance',sync);document.addEventListener('visibilitychange',sync);window.addEventListener('pagehide',()=>field.replaceChildren());sync();
})();
