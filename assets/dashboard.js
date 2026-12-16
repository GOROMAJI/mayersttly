'use strict';
// Local presentation data only. No network, native bridge, account or telemetry.
(()=>{
 const $=id=>document.getElementById(id),KEY='mayersttly.dashboard.v1',WELCOME='mayersttly.welcome.v1';
 const defaults={clock:true,photo:true,clockStyle:'digital',clockFont:'code',titleStyle:'cycle',photos:[],photoIndex:0};
 function jpeg(p){return typeof p==='string'&&p.length<=220000&&/^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(p);}
 function photoSource(p){return typeof p==='string'?p:p?.type==='gif'?(!gameModeActive&&motionToggle.checked&&!reduced.matches&&!document.hidden&&config.photo?(p.id?gifUrls.get(p.id)||p.poster:p.data):p.poster):'background-camp-pixel.png';}
 function normalize(value){
  const c={...defaults};if(!value||typeof value!=='object')return c;
  for(const key of ['clock','photo'])if(typeof value[key]==='boolean')c[key]=value[key];
  for(const [key,allowed] of Object.entries({clockStyle:['digital','analog','minimal'],clockFont:['code','soft','editorial'],titleStyle:['cycle','classic','terminal','code']}))if(allowed.includes(value[key]))c[key]=value[key];
  if(Array.isArray(value.photos))c.photos=value.photos.filter(p=>jpeg(p)||(p&&p.type==='gif'&&((typeof p.id==='string'&&/^[a-f0-9-]{36}$/.test(p.id))||(typeof p.data==='string'&&p.data.length<=1400000&&/^data:image\/gif;base64,[A-Za-z0-9+/=]+$/.test(p.data)))&&jpeg(p.poster))).slice(0,3);
  if(Number.isInteger(value.photoIndex)&&value.photoIndex>=0)c.photoIndex=c.photos.length?value.photoIndex%c.photos.length:0;
  return c;
 }
 let config={...defaults},timer=0,makerTimer=0,step=0,makerIndex=0,adding=false;
 try{config=normalize(JSON.parse(localStorage.getItem(KEY)||'null'));}catch{}
 const titleSets={classic:['Mayersttly'],terminal:['./mayersttly','mayersttly_','mayersttly://home','$ mayersttly','mayersttly.exe','~/mayersttly','>_ mayersttly','mayersttly: ready','mayersttly.dev','$ mayersttly run'],code:['Mayersttly();','<Mayersttly/>','Mayersttly.init()','use mayersttly;','await Mayersttly','Mayersttly.open()','Mayersttly.run()','Mayersttly.load()','{ Mayersttly }','Mayersttly.render']};
 window.mayersttlyTitles=()=>config.titleStyle==='cycle'?names:titleSets[config.titleStyle];
 function save(){try{localStorage.setItem(KEY,JSON.stringify(config));$('widget-status').textContent='';return true;}catch{$('widget-status').textContent='Не удалось сохранить настройки. Возможно, хранилище профиля заполнено.';return false;}}
 function clock(){
  clearTimeout(timer);timer=0;if(!config.clock||document.hidden)return;
  const now=new Date(),hours=now.getHours(),minutes=now.getMinutes();
  $('clock-time').dateTime=now.toISOString();$('clock-time').textContent=new Intl.DateTimeFormat('ru-RU',{hour:'2-digit',minute:'2-digit'}).format(now);
  $('clock-date').textContent=new Intl.DateTimeFormat('ru-RU',{weekday:'short',day:'numeric',month:'long'}).format(now);
  $('clock-widget').style.setProperty('--hour-angle',((hours%12)*30+minutes*.5)+'deg');$('clock-widget').style.setProperty('--minute-angle',(minutes*6)+'deg');
  timer=setTimeout(clock,60000-now.getSeconds()*1000-now.getMilliseconds()+30);
 }

 const gifUrls=new Map();let gifLoading='',gifEpoch=0;
 function photoDb(){return new Promise((resolve,reject)=>{const r=indexedDB.open('mayersttly.photos',1);r.onupgradeneeded=()=>r.result.createObjectStore('gifs');r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error);});}
 async function gifStore(mode,id,blob){const db=await photoDb();try{return await new Promise((resolve,reject)=>{const tx=db.transaction('gifs',mode==='get'?'readonly':'readwrite'),store=tx.objectStore('gifs'),r=mode==='get'?store.get(id):mode==='put'?store.put(blob,id):store.delete(id);let value;r.onsuccess=()=>value=r.result;tx.oncomplete=()=>resolve(value);tx.onerror=()=>reject(tx.error);tx.onabort=()=>reject(tx.error||new Error('Хранилище недоступно'));});}finally{db.close();}}
 function releaseGifs(){gifEpoch++;gifLoading='';for(const url of gifUrls.values())URL.revokeObjectURL(url);gifUrls.clear();}
 function loadSelectedGif(){const photo=config.photos[config.photoIndex],id=!gameModeActive&&motionToggle.checked&&!reduced.matches&&!document.hidden&&config.photo?photo?.id:null;
  if(!id){if(gifLoading||gifUrls.size)releaseGifs();return;}
  if(gifUrls.has(id)||gifLoading===id)return;releaseGifs();gifLoading=id;const epoch=gifEpoch;
  gifStore('get',id).then(blob=>{if(epoch!==gifEpoch)return;gifLoading='';if(blob instanceof Blob&&blob.type==='image/gif'&&blob.size<=50*1024*1024){gifUrls.set(id,URL.createObjectURL(blob));renderPhotos();}}).catch(()=>{if(epoch===gifEpoch){gifLoading='';$('widget-status').textContent='Не удалось прочитать GIF из профиля.';}});
 }
 let photoKey={items:[],mode:null,index:-1};
 function renderPhotos(){
  loadSelectedGif();
  const img=$('widget-photo'),source=photoSource(config.photos[config.photoIndex]);if(img.getAttribute('src')!==source)img.src=source;img.alt=config.photos.length?'Твоя фотография':'Пиксельный ночной лес';
  $('photo-next').hidden=config.photos.length<2;
  const library=$('photo-library'),mode=!gameModeActive&&motionToggle.checked&&!reduced.matches&&!document.hidden&&config.photo;if(config.photoIndex===photoKey.index&&mode===photoKey.mode&&config.photos.length===photoKey.items.length&&config.photos.every((item,i)=>item===photoKey.items[i]))return;photoKey={items:[...config.photos],mode,index:config.photoIndex};library.replaceChildren();
  config.photos.forEach((source,index)=>{const item=document.createElement('div');item.className='photo-item';const image=document.createElement('img');image.src=source?.id?source.poster:photoSource(source);image.alt='Фотография '+(index+1);const choose=document.createElement('button');choose.type='button';choose.className='photo-choose';choose.setAttribute('aria-label','Показать фотографию '+(index+1));choose.setAttribute('aria-pressed',String(index===config.photoIndex));choose.append(image);choose.addEventListener('click',()=>{config.photoIndex=index;save();renderPhotos();});const remove=document.createElement('button');remove.type='button';remove.textContent='×';remove.setAttribute('aria-label','Удалить фотографию '+(index+1));remove.addEventListener('click',()=>{const removed=config.photos[index];config.photos.splice(index,1);config.photoIndex=0;if(save()&&removed?.id)gifStore('delete',removed.id).catch(()=>{});renderPhotos();});item.append(choose,remove);library.append(item);});
 }
 function render(){
  $('clock-widget').hidden=!config.clock;$('photo-widget').hidden=!config.photo;
  $('clock-widget').className='widget clock-widget clock-'+config.clockStyle+' clock-font-'+config.clockFont;
  root.classList.toggle('with-widgets',config.clock||config.photo);
  $('widget-clock-enabled').checked=config.clock;$('widget-photo-enabled').checked=config.photo;
  $('widget-clock-style').value=config.clockStyle;$('widget-clock-font').value=config.clockFont;$('title-style').value=config.titleStyle;
  $('welcome-clock').checked=config.clock;$('welcome-photo').checked=config.photo;$('welcome-clock-style').value=config.clockStyle;
  $('welcome-motion').checked=motionToggle.checked;
  document.querySelectorAll('[data-welcome-scene]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.welcomeScene===sceneSelect.value)));
  renderPhotos();clock();
 }
 function change(key,value){config[key]=value;save();render();if(key==='titleStyle')applyAppearance();}
 for(const [id,key] of [['widget-clock-enabled','clock'],['widget-photo-enabled','photo'],['welcome-clock','clock'],['welcome-photo','photo']])$(id).addEventListener('change',e=>change(key,e.target.checked));
 for(const [id,key] of [['widget-clock-style','clockStyle'],['widget-clock-font','clockFont'],['title-style','titleStyle'],['welcome-clock-style','clockStyle']])$(id).addEventListener('change',e=>change(key,e.target.value));
 $('photo-next').addEventListener('click',()=>{if(config.photos.length){config.photoIndex=(config.photoIndex+1)%config.photos.length;save();renderPhotos();}});
 $('reset-photos').addEventListener('click',()=>{const removed=config.photos;config.photos=[];config.photoIndex=0;if(save())for(const p of removed)if(p?.id)gifStore('delete',p.id).catch(()=>{});renderPhotos();});
 $('add-photo').addEventListener('click',()=>{if(!adding)$('photo-file').click();});
 // Bounded, page-local diagnostics. The dashboard has no native telemetry bridge.
 const photoStats=window.photoImportDiagnostics={
  image_import_fallback_count:0,image_import_rejected_size_count:0,
  image_import_rejected_file_size_count:0,photo_import_peak_js_heap:0,photo_import_phases:[]
 };
 function phase(name,start){
  const heap=performance.memory?.usedJSHeapSize??null;
  photoStats.photo_import_peak_js_heap=Math.max(photoStats.photo_import_peak_js_heap,heap??0);
  photoStats.photo_import_phases.push({name,ms:performance.now()-start,heap});
 }
 function photoTarget(w,h){
  if(!w||!h||w*h>24000000){
   photoStats.image_import_rejected_size_count++;
   throw new Error('Фотография слишком большая: максимум 24 мегапикселя.');
  }
  const scale=Math.min(1,512/Math.max(w,h));
  return {resizeWidth:Math.max(1,Math.round(w*scale)),resizeHeight:Math.max(1,Math.round(h*scale))};
 }
 async function staticPhoto(file,start){
  const img=new Image(),url=URL.createObjectURL(file);
  let bitmap;
  try{
   // Avoid an explicit full-size decode just to obtain oriented dimensions.
   const loaded=new Promise((resolve,reject)=>{
    img.onload=resolve;img.onerror=()=>reject(new Error('Не удалось прочитать фотографию.'));
   });
   img.src=url;
   await loaded;
   const target=photoTarget(img.naturalWidth,img.naturalHeight);
   phase('dimensions',start);
   // JPEG: Chromium can subsample on direct draw. Forced bitmap resize
   // raised the measured peak. Keep it available for Windows A/B checks.
   if(file.type!=='image/jpeg'||window.photoImportBitmapTrial===true){
    try{
     bitmap=await createImageBitmap(file,{...target,resizeQuality:'high'});
    }catch{
     photoStats.image_import_fallback_count++;
     await img.decode();
    }
    phase(bitmap?'resize':'fallback',start);
   }
   const canvas=document.createElement('canvas');
   canvas.width=target.resizeWidth;canvas.height=target.resizeHeight;
   const context=canvas.getContext('2d',{alpha:false});
   context.fillStyle='#17151e';context.fillRect(0,0,canvas.width,canvas.height);
   context.drawImage(bitmap||img,0,0,canvas.width,canvas.height);
   phase('draw',start);
   const jpeg=canvas.toDataURL('image/jpeg',.82);
   phase('jpeg',start);
   if(jpeg.length>220000)throw new Error('Не удалось уменьшить фото до размера виджета.');
   return jpeg;
  }finally{bitmap?.close();URL.revokeObjectURL(url);}
 }
 async function importPhoto(file){
  const gif=file.type==='image/gif';
  const start=performance.now();
  photoStats.photo_import_phases=[];photoStats.photo_import_peak_js_heap=0;
  phase('before',start);
  if(file.size>(gif?50*1024*1024:8*1024*1024))photoStats.image_import_rejected_file_size_count++;
  if(!['image/jpeg','image/png','image/webp','image/gif'].includes(file.type)||file.size>(gif?50*1024*1024:8*1024*1024))throw new Error('Подойдут JPEG, PNG, WebP до 8 МБ или анимированный GIF до 50 МБ.');
  if(!gif)return staticPhoto(file,start);
  if(gif){const bytes=new Uint8Array(await file.slice(0,10).arrayBuffer());const signature=String.fromCharCode(...bytes.slice(0,6));const width=bytes[6]|bytes[7]<<8,height=bytes[8]|bytes[9]<<8;if(!['GIF87a','GIF89a'].includes(signature)||!width||!height||width*height>1048576)throw new Error('GIF должен быть не больше 1 мегапикселя.');}
  const source=URL.createObjectURL(file),img=new Image();
  try{
   img.src=source;await img.decode();if(img.naturalWidth*img.naturalHeight>24000000)throw new Error('Фотография слишком большая: максимум 24 мегапикселя.');
   const scale=Math.min(1,512/Math.max(img.naturalWidth,img.naturalHeight));const canvas=document.createElement('canvas');canvas.width=Math.max(1,Math.round(img.naturalWidth*scale));canvas.height=Math.max(1,Math.round(img.naturalHeight*scale));
   const context=canvas.getContext('2d',{alpha:false});context.fillStyle='#17151e';context.fillRect(0,0,canvas.width,canvas.height);context.drawImage(img,0,0,canvas.width,canvas.height);
   const jpeg=canvas.toDataURL('image/jpeg',.82);if(jpeg.length>220000)throw new Error('Не удалось уменьшить фото до размера виджета.');if(!gif)return jpeg;
   const id=crypto.randomUUID();await gifStore('put',id,file);return {type:'gif',id,poster:jpeg};
  }finally{URL.revokeObjectURL(source);}
 }
 $('photo-file').addEventListener('change',async()=>{
  if(adding)return;adding=true;$('add-photo').disabled=true;const prepared=[];let committed=false;
  try{
   const files=[...$('photo-file').files];if(files.length+config.photos.length>3)throw new Error('В фотокарточке можно хранить до трёх фотографий.');
   for(const file of files)prepared.push(await importPhoto(file));
   const previous=[...config.photos];const previousIndex=config.photoIndex;config.photoIndex=config.photos.length;config.photos.push(...prepared);
   if(!save()){config.photos=previous;config.photoIndex=previousIndex;throw new Error('Не удалось сохранить фото. Освободи место в хранилище профиля.');}
   committed=true;renderPhotos();$('widget-status').textContent=prepared.length?'Фото и GIF сохранены только на этом устройстве.':'';
  }catch(e){$('widget-status').textContent=e.message||'Не удалось открыть фотографию.';}
  finally{if(!committed)for(const p of prepared)if(p?.id)gifStore('delete',p.id).catch(()=>{});adding=false;$('add-photo').disabled=false;$('photo-file').value='';}
 });
 const widgets=$('widgets-dialog'),welcome=$('welcome-dialog');
 $('edit-widgets').addEventListener('click',()=>{render();widgets.showModal();});$('close-widgets').addEventListener('click',()=>{if(prefs.get('personalize')==='1'){const url=new URL(location.href);url.searchParams.delete('personalize');location.replace(url);}else widgets.close();});
 const credits=[['en','made by goro'],['ru','создано goro'],['fr','créé par goro'],['es','hecho por goro'],['de','von goro gemacht'],['ja','goro が制作'],['ko','goro 제작'],['pt','feito por goro'],['it','creato da goro'],['uk','створено goro']];
 function maker(){
  clearTimeout(makerTimer);makerTimer=0;
  if(!welcome.open||document.hidden||gameModeActive||!motionToggle.checked||reduced.matches)return;
  makerTimer=setTimeout(()=>{makerIndex=(makerIndex+1)%credits.length;const [lang,text]=credits[makerIndex];$('maker-line').lang=lang;$('maker-line').textContent=text;$('maker-line').classList.remove('maker-change');void $('maker-line').offsetWidth;$('maker-line').classList.add('maker-change');maker();},2800);
 }
 const dots=$('welcome-dots');for(let i=0;i<5;i++){const dot=document.createElement('button');dot.type='button';dot.setAttribute('aria-label','Шаг '+(i+1));dot.addEventListener('click',()=>showStep(i));dots.append(dot);}
 function showStep(next,focus=true){
  step=Math.min(4,Math.max(0,next));
  document.querySelectorAll('.welcome-step').forEach(section=>{section.hidden=Number(section.dataset.step)!==step;});
  [...dots.children].forEach((dot,index)=>dot.setAttribute('aria-current',String(index===step)));
  $('welcome-counter').textContent=String(step+1).padStart(2,'0')+' / 05';$('welcome-back').disabled=step===0;$('welcome-next').textContent=step===4?'Начать пользоваться ↗':'Продолжить ↗';
  const heading=document.querySelector('.welcome-step:not([hidden]) h2');welcome.setAttribute('aria-labelledby',heading.id||(heading.id='welcome-heading-'+step));
  if(step!==4)$('feature-video').pause();if(focus)heading.focus();
 }
 function finish(){
  try{localStorage.setItem(WELCOME,'complete');}catch{$('welcome-status').textContent='Настройки первого запуска не удалось сохранить в этом профиле.';}
  save();welcome.close();clearTimeout(makerTimer);makerTimer=0;$('feature-video').pause();$('query').focus();
 }
 function openWelcome(){showStep(0,false);welcome.showModal();maker();}
 $('open-welcome').addEventListener('click',openWelcome);$('welcome-next').addEventListener('click',()=>step===4?finish():showStep(step+1));$('welcome-back').addEventListener('click',()=>showStep(step-1));$('welcome-skip').addEventListener('click',finish);
 welcome.addEventListener('cancel',e=>{e.preventDefault();finish();});welcome.addEventListener('close',()=>{clearTimeout(makerTimer);makerTimer=0;$('feature-video').pause();});
 document.querySelectorAll('[data-welcome-scene]').forEach(b=>b.addEventListener('click',()=>{sceneSelect.value=b.dataset.welcomeScene;applyAppearance(true);render();}));
 $('welcome-motion').addEventListener('change',()=>{motionToggle.checked=$('welcome-motion').checked;applyAppearance(true);render();maker();});
 document.addEventListener('visibilitychange',()=>{clock();maker();renderPhotos();if(document.hidden)$('feature-video').pause();});
 reduced.addEventListener('change',()=>{maker();renderPhotos();});window.addEventListener('mayersttlyappearance',()=>{render();maker();});
 window.addEventListener('storage',e=>{if(e.key===KEY){try{config=normalize(JSON.parse(e.newValue||'null'));render();applyAppearance();}catch{}}});
 // Timers are bounded: one minute-aligned clock timer and one welcome-only credit timer.
 window.addEventListener('pagehide',()=>{releaseGifs();clearTimeout(timer);clearTimeout(makerTimer);});
 render();applyAppearance();let completed=false;try{completed=localStorage.getItem(WELCOME)==='complete';}catch{}
 if(prefs.get('personalize')==='1'){document.title='Оформление главной — Настройки';$('widgets-heading').textContent='Оформление главной';$('close-widgets').textContent='На главную ↗';widgets.show();}else if(!completed)openWelcome();window.dashboardReady=true;
})();
