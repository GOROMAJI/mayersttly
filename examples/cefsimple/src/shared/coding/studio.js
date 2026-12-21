import {basicSetup,EditorView} from 'codemirror'
import {EditorState,Compartment} from '@codemirror/state'
import {syntaxHighlighting,HighlightStyle} from '@codemirror/language'
import {tags as t} from '@lezer/highlight'
import {completeAnyWord} from '@codemirror/autocomplete'
import {rust} from '@codemirror/lang-rust'
import {javascript} from '@codemirror/lang-javascript'
import {python} from '@codemirror/lang-python'
import {html} from '@codemirror/lang-html'
import {css} from '@codemirror/lang-css'
import {json} from '@codemirror/lang-json'
const $=id=>document.getElementById(id),status=s=>$('status').textContent=s
function rpc(op,data={}){return JSON.parse(prompt('studio45',JSON.stringify({op,...data}))||'{"err":"Связь с оболочкой недоступна"}')}
const presets={
Dark:'be9cff 9be5ae 8594ab ffac82 78cbff dce7fe 65e0cf dce7fe 101421 384874 8fe5d6',
Light:'7e32ae 227348 607380 b23d18 045bad 283759 964000 20263c f8faff c6dbff 0066bb',
Monokai:'f92672 e6db74 98998d ae81ff a6e22e f8f8f2 f92672 f8f8f2 272822 49483e f8f8f0',
Solarized:'859900 2aa198 657b83 d33682 268bd2 93a1a1 b58900 93a1a1 002b36 174957 2aa198'}
const langs={Rust:rust,JavaScript:javascript,Python:python,HTML:html,CSS:css,JSON:json,Text:()=>[]}
const colors=k=>presets[k].split(' ').map(s=>'#'+s)
let config={font:'Consolas',size:16,ts:14,shell:'ps',opacity:89,preset:'Dark',colors:colors('Dark')}
let db,src
function store(key,val){return new Promise((ok,fail)=>{
 const tx=db.transaction('studio',val===undefined?'readonly':'readwrite'),s=tx.objectStore('studio')
 const r=val===undefined?s.get(key):s.put(val,key)
 tx.oncomplete=()=>ok(r.result);tx.onabort=()=>fail(tx.error)
})}
function background(file){
 if(src)URL.revokeObjectURL(src)
 $('bg').replaceChildren();if(!file)return
 const video=file.type.startsWith('video/'),el=document.createElement(video?'video':'img')
 if(video)el.autoplay=el.muted=el.loop=true
 el.onerror=()=>status('Формат фона не поддерживается')
 el.src=src=URL.createObjectURL(file);$('bg').append(el)
}
function remember(){if(db)store('config',config).catch(()=>status('Не удалось сохранить настройки'))}
const req=indexedDB.open('mayersttly.coding',1)
req.onupgradeneeded=()=>req.result.createObjectStore('studio')
req.onerror=()=>status('Хранилище недоступно')
req.onsuccess=async()=>{db=req.result;Object.assign(config,await store('config'));refresh();background(await store('background'))}
async function apply(file){
 if(file&&(file.size>50*1024*1024||!file.size||! /^(image\/(png|jpeg|gif|webp)|video\/(mp4|webm))$/.test(file.type))){$('err').textContent='Выберите изображение или видео до 50 МБ';return}
 try{await store('background',file);background(file);rpc('background');$('err').textContent='Фон сохранён'}catch{$('err').textContent='Ошибка сохранения фона'}
}
$('apply').onclick=()=>{const f=$('media').files[0];if(f)apply(f)}
$('remove').onclick=()=>{$('media').value='';apply(null)}
$('settings').onclick=()=>$('prefs').showModal()
$('done').onclick=()=>$('prefs').close()
for(const name of Object.keys(presets))$('preset').add(new Option(name,name))
for(const name of Object.keys(langs))$('lang').add(new Option(name,name))
const style=new Compartment(),language=new Compartment()
function theme(){
 const c=config.colors
 const tags=[t.keyword,t.string,t.comment,t.number,[t.function(t.variableName),t.function(t.definition(t.variableName))],[t.variableName,t.definition(t.variableName)],t.operator]
 return [syntaxHighlighting(HighlightStyle.define(tags.map((tag,i)=>({tag,color:c[i]})))),
 EditorView.theme({'&':{color:c[7]},'.cm-scroller':{fontFamily:config.font+', monospace',fontSize:config.size+'px'},'.cm-gutters':{background:'transparent',color:c[2],border:'none'},'.cm-cursor':{borderLeftColor:c[10]},'&.cm-focused .cm-selectionBackground,.cm-selectionBackground, .cm-content ::selection':{backgroundColor:c[9]+' !important'},'.cm-activeLine,.cm-activeLineGutter':{backgroundColor:'#859bcc13'}},{dark:config.preset!=='Light'})]
}
function refresh(){
 for(const id of ['size','font','ts','shell','opacity','preset'])$(id).value=config[id]
 config.colors.forEach((v,i)=>$('c'+i).value=v)
 for(const [k,v] of Object.entries({ink:config.colors[7],paper:config.colors[8],ts:config.ts+'px',opacity:config.opacity+'%'}))document.body.style.setProperty('--'+k,v)
 if(view)view.dispatch({effects:style.reconfigure(theme())})
}
for(const id of ['size','font','ts','shell','opacity','preset'])$(id).onchange=e=>{
 const x=e.target
 if(!x.checkValidity()||!x.value){refresh();return}
 config[id]=x.value
 if(id==='preset'){config.colors=colors(x.value);rpc('palette')}
 refresh();remember()
}
'Ключевые слова|Строки|Комментарии|Числа|Функции|Переменные|Операторы|Текст|Фон|Выделение|Курсор'.split('|').forEach((name,i)=>{
 let l=document.createElement('label'),x=document.createElement('input');x.type='color';x.id='c'+i;l.append(name,x);$('colors').append(l)
 x.oninput=()=>{config.colors[i]=x.value;refresh()};x.onchange=()=>{remember();rpc('palette')}
})
let files=[],active,view,serial=0
function tabs(){
 $('tabs').replaceChildren()
 for(const f of files){
 const b=document.createElement('button');b.textContent=(f.dirty?'●  ':'')+f.name;b.className=f===active?'active':''
 b.onclick=()=>select(f)
 const close=document.createElement('span');close.textContent='   ×';close.onclick=e=>{
 e.stopPropagation();if(f.dirty&&!confirm('Закрыть без сохранения?'))return
 files.splice(files.indexOf(f),1)
 if(active===f){if(files.length)select(files.at(-1));else create()}else tabs()
 };b.append(close);$('tabs').append(b)
 }}
function select(f){
 if(view){active.state=view.state;view.destroy()}
 active=f;$('lang').value=f.lang;view=new EditorView({parent:$('editor'),state:f.state});refresh();tabs();view.focus()
}
function create(name='untitled-'+(++serial)+'.js',doc='',handle=null){
 const lang=Object.assign(Object.create(null),{rs:'Rust',js:'JavaScript',mjs:'JavaScript',py:'Python',html:'HTML',css:'CSS',json:'JSON'})[name.split('.').pop().toLowerCase()]||'Text'
 const f={name,lang,handle}
 f.state=EditorState.create({doc,extensions:[basicSetup,EditorState.languageData.of(()=>[{autocomplete:completeAnyWord}]),language.of(langs[lang]()),style.of(theme()),EditorView.updateListener.of(u=>{
 if(u.docChanged&&!f.dirty){f.dirty=true;tabs()}
 let p=u.state.selection.main.head,l=u.state.doc.lineAt(p);$('pos').textContent='Стр '+l.number+' · Стлб '+(1+p-l.from)
 })]});files.push(f);select(f)
}
$('lang').onchange=()=>{active.lang=$('lang').value;view.dispatch({effects:language.reconfigure(langs[active.lang]())})}
$('new').onclick=()=>create()
function failure(e){if(e.name!=='AbortError')status('Ошибка файла · '+e.message)}
async function load(file,h){
 if(file.size>16*1024*1024)throw Error('Файл больше 16 МБ')
 const bytes=await file.arrayBuffer(),doc=new TextDecoder('utf-8',{fatal:true}).decode(bytes)
 if(doc.includes('\0'))throw Error('Ожидается текст UTF-8')
 create(file.name,doc,h);active.eol=doc.includes('\r\n')?'\r\n':'\n';active.bom=new Uint8Array(bytes)[0]===239&&new Uint8Array(bytes)[1]===187&&new Uint8Array(bytes)[2]===191;rpc('file')
}
$('open').onclick=async()=>{
 try{for(const h of await showOpenFilePicker({multiple:true}))await load(await h.getFile(),h)}
 catch(e){if(e.name==='AbortError')return
 const x=document.createElement('input');x.type='file';x.multiple=true;x.onchange=async()=>{try{for(const file of x.files)await load(file,null)}catch(e){failure(e)}};x.click()}
}
$('save').onclick=async()=>{
 const f=active,doc=view.state.doc
 try{const text=(f.bom?'\ufeff':'')+doc.toString().replaceAll('\n',f.eol||'\n')
 if(new Blob([text]).size>16*1024*1024)throw Error('Лимит файла 16 МБ')
 const result=rpc('save',{name:f.name,text})
 if(result.cancel)return
 if(!result.name)throw Error(result.err||'Не удалось сохранить')
 f.ticket=result.id;f.name=result.name;f.dirty=doc!==(active===f?view.state:f.state).doc;tabs();status('Сохранено · '+f.name)
 }catch(e){failure(e)}
}
window.addEventListener('keydown',e=>{if(e.ctrlKey&&['KeyS','KeyO'].includes(e.code)){e.preventDefault();$(e.code==='KeyS'?'save':'open').click()}})
window.onbeforeunload=e=>{if(files.some(f=>f.dirty)){e.preventDefault();e.returnValue=true}}
create('hello.js','// MayerSttly · Ctrl+Space для подсказок\nfunction greet(name) {\n  const message = "Привет, " + name;\n  console.log(message);\n}\n\ngreet("мир");\n')
const input=$('cmd'),out=$('out')
let accepted=false,history=[],idx=0
function print(s){out.textContent=(out.textContent+'\n'+s).slice(-300000);out.scrollTop=out.scrollHeight}
let pending=null
$('no').onclick=()=>{$('accept').close();pending=null}
$('script').onclick=()=>{
 if(input.disabled)return
 if(active.dirty||active.ticket==null){status('Сохраните файл через Ctrl+S перед запуском');print('Сохраните файл через Ctrl+S перед запуском');return}
 run(active)
}
$('yes').onclick=()=>{$('accept').close();accepted=true;rpc('accept');run(pending);pending=null}
$('clear').onclick=()=>out.textContent=''
$('copy').onclick=async()=>{try{await navigator.clipboard.writeText(out.textContent);status('Вывод скопирован')}catch{getSelection().selectAllChildren(out);document.execCommand('copy')}}
$('stop').onclick=()=>rpc('stop')
async function run(file=null){
 const line=file?'▶ '+file.name:input.value.trim();if(!line||input.disabled)return
 if(!accepted){pending=file;$('accept').showModal();return}
 input.disabled=true;$('stop').hidden=false;print('❯ '+line)
 try{let r=file?rpc('script',{id:file.ticket}):rpc('run',{line,shell:config.shell});if(!file){history=rpc('history');idx=history.length;input.value=''}
 while(r.busy){await new Promise(ok=>setTimeout(ok,140));r=rpc('poll')}
 if(r.clear)out.textContent=''
 if(r.cwd)$('cwd').textContent=r.cwd
 if(r.out)print(r.out.trimEnd());if(r.err)print(r.err.trimEnd());if(r.code)print('Код выхода · '+r.code)
 }finally{input.disabled=false;$('stop').hidden=true;input.focus()}
}
$('run').onclick=()=>run();input.onkeydown=e=>{
 if(e.key==='Enter')run()
 if(['ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();idx=Math.max(0,Math.min(history.length,idx+(e.key==='ArrowUp'?-1:1)));input.value=history[idx]||''}
}