'use strict';
const prefs=new URLSearchParams(location.search);
document.documentElement.classList.toggle('light',prefs.get('theme')==='light');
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
