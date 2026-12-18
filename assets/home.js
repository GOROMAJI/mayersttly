'use strict';
// Shared motion gate, with a separate polling multiplier for Eco.
let gameModeActive=false,ecoModeActive=false;
window.mayerGameMode=(game,eco=false)=>{
 const on=game||eco;
 if(gameModeActive===on&&ecoModeActive===eco)return;
 ecoModeActive=eco;
 gameModeActive=on;
 root.classList.toggle('game-mode',on);
 applyAppearance();
};
const prefs=new URLSearchParams(location.search),root=document.documentElement;
root.classList.toggle('personalizing',prefs.get('personalize')==='1');
root.classList.toggle('light',prefs.get('theme')==='light');
root.classList.add('mascots-'+(['both','her','him','none'].includes(prefs.get('mascots'))?prefs.get('mascots'):'both'));
root.classList.toggle('no-decor',prefs.get('decor')==='0');
const ddgUrl='https://duckduckgo.com/';
let engine=prefs.get('engine')==='duckduckgo'?'duckduckgo':prefs.get('engine')==='yandex'?'yandex':'google';
const form=document.querySelector('#search'),button=document.querySelector('#engine');
const engineKey='mayer.home.search.v1';
const configured=engine;
try {
  const saved=JSON.parse(localStorage.getItem(engineKey));
  if(saved?.base===configured && ['google','yandex','duckduckgo'].includes(saved.value)) engine=saved.value;
  else if(saved) localStorage.removeItem(engineKey);
} catch {}
function update(){
  button.value=engine;
  form.action=engine==='duckduckgo'?ddgUrl:engine==='yandex'?'https://yandex.ru/search/':'https://www.google.com/search';
  document.querySelector('#query').name=engine==='yandex'?'text':'q';
}
button.addEventListener('change',()=>{
  engine=button.value;
  try {localStorage.setItem(engineKey,JSON.stringify({base:configured,value:engine}))} catch {}
  update();
});
update();
form.addEventListener('submit',e=>{e.preventDefault();let q=document.querySelector('#query').value.trim();if(!q)return;if(/^d\s/.test(q)){const url=new URL(ddgUrl);url.searchParams.set('q',q.slice(2).trim());location.assign(url.href);return}let selected=engine;if(/^[gy]\s/.test(q)){selected=q[0]==='y'?'yandex':'google';q=q.slice(2).trim()}if(!q)return;let target;try{const candidate=/^https?:\/\//i.test(q)?q:!q.includes(' ')&&(/^[^/]+\.[^/]+/.test(q)||/^localhost(:\d+)?(\/|$)/.test(q))?'https://'+q:null;if(candidate){const u=new URL(candidate);if(['https:','http:'].includes(u.protocol)&&u.hostname&&!u.username&&!u.password)target=u.href;}}catch{}if(!target){const u=new URL(selected==='duckduckgo'?ddgUrl:selected==='yandex'?'https://yandex.ru/search/':'https://www.google.com/search');u.searchParams.set(selected==='yandex'?'text':'q',q);target=u.href}location.assign(target)});


// Only presentation preferences are stored here. Private tabs use their isolated storage.
const sceneSelect=document.querySelector('#scene'),motionToggle=document.querySelector('#motion');
const reduced=matchMedia('(prefers-reduced-motion: reduce)');
let stored={};try{stored=JSON.parse(localStorage.getItem('mayersttly.appearance')||'{}')||{}}catch{}
const scenes=['terminal','codeflow','camp','creation','mask','eye'];
sceneSelect.value=scenes.includes(stored.scene)?stored.scene:stored.scene==='street'?'camp':'terminal';
motionToggle.checked=stored.motion!==false&&!reduced.matches;
let titleTimer=0,bootTimer=0,titleStep=0;
const wordmark=document.querySelector('#wordmark'),names=["Mayersttly", "mayersttly_", "./mayersttly", "MAYERSTTLY", "Mayersttly();", "<Mayersttly/>", "mayersttly://home", "[mayersttly]", "Mayersttly.init()", "$ mayersttly", "mayersttly.exe", "use mayersttly;", "Mayersttly / you", "mayersttly.online", "hello, Mayersttly", "Mayersttly_01", "mayersttly.dev", "Mayersttly.load()", "await Mayersttly", "~/mayersttly", "{ Mayersttly }", "Mayersttly.ready", "mayersttly://you", "Mayersttly.core", "run Mayersttly", "Mayersttly.open()", "Mayersttly.space", "mayersttly / night", ">_ mayersttly", "Mayersttly.local", "Mayersttly.render", "[ MAYERSTTLY ]", "Mayersttly.flow", "Mayersttly.next", "mayersttly / calm", "Mayersttly.boot", "Mayersttly.studio", "Mayersttly.run()", "Mayersttly / home", "mayersttly: ready"];
function scheduleTitle(){clearTimeout(titleTimer);const variants=window.mayersttlyTitles?.()||names;if(variants.length===1){wordmark.textContent=variants[0];return;}if(document.hidden||gameModeActive||!motionToggle.checked||reduced.matches)return;
 titleTimer=setTimeout(()=>{titleStep=(titleStep+1)%variants.length;const next=variants[titleStep];let i=0;wordmark.textContent='';
 function type(){if(document.hidden||gameModeActive||!motionToggle.checked||reduced.matches){wordmark.textContent='Mayersttly';return}wordmark.textContent=next.slice(0,++i);if(i<next.length)titleTimer=setTimeout(type,45);else scheduleTitle()}type();},3800)}
function applyAppearance(save=false){root.dataset.scene=sceneSelect.value;const animate=!gameModeActive&&motionToggle.checked&&!reduced.matches;root.classList.toggle('still',!animate);clearTimeout(titleTimer);wordmark.textContent='Mayersttly';scheduleTitle();syncLivingScene();window.dispatchEvent(new Event('mayersttlyappearance'));if(save)try{localStorage.setItem('mayersttly.appearance',JSON.stringify({scene:sceneSelect.value,motion:motionToggle.checked}))}catch{}}
sceneSelect.addEventListener('change',()=>applyAppearance(true));motionToggle.addEventListener('change',()=>applyAppearance(true));
document.addEventListener('visibilitychange',()=>{root.classList.toggle('paused',document.hidden);applyAppearance()});
reduced.addEventListener('change',()=>applyAppearance());
// Cosmetic, nonblocking welcome, once per browser session, never a fake engine loading bar.
try{if(!sessionStorage.getItem('mayersttly.welcomed')&&!gameModeActive&&motionToggle.checked&&!reduced.matches){root.classList.add('welcoming');sessionStorage.setItem('mayersttly.welcomed','1');bootTimer=setTimeout(()=>root.classList.remove('welcoming'),650)}}catch{}
window.fixtureReady=true;

// Bounded ambient scheduler: at most four lines, no background or static-mode timers.
const sky=document.querySelector('#sky-code');
const snippets=['const night = await silence();','let stars = dreams.collect();','while (awake) { imagine(); }','fn breathe() -> Calm { fire() }','render({ moon: true });','// no noise, just the night','await forest.listen();','if (rain) { stay_inside(); }','git commit -m "midnight"','memory.release(worries);','let tomorrow = Some(hope);','scene.tick(Duration::NIGHT);'];
let skyTimer=0,lastSnippet=-1,sceneRunning=false;
function ambientAllowed(){return sceneSelect.value==='camp'&&!gameModeActive&&motionToggle.checked&&!reduced.matches&&!document.hidden}
function clearSky(){clearTimeout(skyTimer);skyTimer=0;sky.replaceChildren()}
function spawnSkyLine(){if(!ambientAllowed()){clearSky();return}
 const occupied=new Set([...sky.children].map(n=>n.dataset.slot));
 const slots=[0,1,2,3,4,5].filter(n=>!occupied.has(String(n)));
 if(sky.children.length<4&&slots.length){let index;do{index=Math.floor(Math.random()*snippets.length)}while(index===lastSnippet);lastSnippet=index;
 const slot=slots[Math.floor(Math.random()*slots.length)],line=document.createElement('span');line.className='sky-line slot-'+slot;line.dataset.slot=String(slot);line.textContent=snippets[index];line.addEventListener('animationend',()=>line.remove(),{once:true});sky.append(line)}
 skyTimer=setTimeout(spawnSkyLine,1600+Math.floor(Math.random()*2600));
}
function syncLivingScene(){const enabled=ambientAllowed();if(enabled&&!sceneRunning){clearSky();sceneRunning=true;spawnSkyLine()}else if(!enabled){sceneRunning=false;clearSky()}}
applyAppearance(stored.scene==='street');

window.addEventListener('storage',e=>{if(e.key==='mayersttly.appearance'){try{const next=JSON.parse(e.newValue||'{}');if(scenes.includes(next.scene))sceneSelect.value=next.scene;motionToggle.checked=next.motion!==false;applyAppearance();}catch{}}});
