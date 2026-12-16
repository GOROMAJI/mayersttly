'use strict';
const prefs=new URLSearchParams(location.search);
document.documentElement.classList.toggle('light',prefs.get('theme')==='light');
let engine=prefs.get('engine')==='yandex'?'yandex':'google';
const form=document.querySelector('#search'),button=document.querySelector('#engine');
function update(){button.textContent=engine==='yandex'?'Яндекс⌄':'Google⌄';form.action=engine==='yandex'?'https://yandex.ru/search/':'https://www.google.com/search';document.querySelector('#query').name=engine==='yandex'?'text':'q'}
button.addEventListener('click',()=>{engine=engine==='google'?'yandex':'google';update()});update();
form.addEventListener('submit',e=>{e.preventDefault();let q=document.querySelector('#query').value.trim();if(!q)return;let selected=engine;if(/^[gy]\s/.test(q)){selected=q[0]==='y'?'yandex':'google';q=q.slice(2).trim()}if(!q)return;let target;try{const candidate=/^https?:\/\//i.test(q)?q:!q.includes(' ')&&(/^[^/]+\.[^/]+/.test(q)||/^localhost(:\d+)?(\/|$)/.test(q))?'https://'+q:null;if(candidate){const u=new URL(candidate);if(['https:','http:'].includes(u.protocol)&&u.hostname&&!u.username&&!u.password)target=u.href;}}catch{}if(!target){const u=new URL(selected==='yandex'?'https://yandex.ru/search/':'https://www.google.com/search');u.searchParams.set(selected==='yandex'?'text':'q',q);target=u.href}location.assign(target)});
