 'use strict';
(()=>{
 const $=id=>document.getElementById(id),KEY='mayersttly.player.v1';let enabled=true,selected=0,sessions=[],timer=0,background=null,blobURL='',loading=0;
 function read(){try{enabled=JSON.parse(localStorage.getItem(KEY)||'{}').enabled!==false;}catch{enabled=true;}$('player-enabled').checked=enabled;$('music-widget').hidden=!enabled;}
 const animate=()=>enabled&&!document.hidden&&!gameModeActive&&motionToggle.checked&&!reduced.matches&&prefs.get('personalize')!=='1';
 function request(action,id=selected){if(typeof window.mayerPlayer==='function')window.mayerPlayer(action,Number(id)||0);}
 function poll(){clearTimeout(timer);timer=0;if(!enabled||document.hidden||prefs.get('personalize')==='1')return;request('snapshot');timer=setTimeout(poll,(sessions.length?2000:6000)*(ecoModeActive?2.5:gameModeActive?5:1));}
 function time(v){v=Math.max(0,Number(v)||0);return Math.floor(v/60)+':'+String(Math.floor(v%60)).padStart(2,'0');}
 function render(){
  const track=sessions.find(s=>s.id===selected)||sessions.find(s=>s.playing)||sessions[0];selected=track?.id||0;
  const select=$('player-source'),key=sessions.map(s=>s.id+':'+s.service).join('|');
  if(select.dataset.key!==key){select.replaceChildren();for(const s of sessions){const option=document.createElement('option');option.value=String(s.id);option.textContent=s.service+' · '+s.title;select.append(option);}select.dataset.key=key;}
  select.value=String(selected);select.hidden=sessions.length<2;
  $('player-title').textContent=track?.title||'Твой саундтрек';$('player-artist').textContent=track?.artist|| (track?'Музыка из открытой вкладки':'Открой YouTube Music и включи музыку');$('player-service').textContent=track?.service||'Музыка из твоих вкладок';
  const cover=$('player-cover'),art=track?.artwork||'';let valid=false;try{const u=new URL(art);valid=['https:','http:'].includes(u.protocol)||/^data:image[/](jpeg|png|webp);base64,/.test(art);}catch{}
  if(valid){if(cover.getAttribute('src')!==art)cover.src=art;cover.hidden=false;$('player-art-empty').hidden=true;}else{cover.removeAttribute('src');cover.hidden=true;$('player-art-empty').hidden=false;}
  $('player-dot').classList.toggle('playing',Boolean(track?.playing));$('player-toggle').disabled=!track?.canToggle;$('player-previous').disabled=!track?.canPrevious;$('player-next').disabled=!track?.canNext;$('player-open').disabled=!track;
  $('player-toggle').setAttribute('aria-label',track?.playing?'Пауза':'Воспроизвести');$('player-toggle-icon').src=track?.playing?'player-pause.svg':'player-play.svg';
  $('player-timeline').hidden=!(track?.duration>0);$('player-progress').value=track?.duration>0?Math.min(100,track.position/track.duration*100):0;$('player-position').textContent=time(track?.position);$('player-duration').textContent=time(track?.duration);
  $('player-services').hidden=Boolean(track);
 }
 window.mayerPlayerUpdate=value=>{if(Array.isArray(value)){sessions=value.slice(0,32);render();}};
 for(const action of ['previous','toggle','next','open'])$('player-'+action).addEventListener('click',()=>{request(action);clearTimeout(timer);timer=setTimeout(poll,350);});
 $('player-source').addEventListener('change',()=>{selected=Number($('player-source').value);render();});$('player-cover').addEventListener('error',()=>{$('player-cover').hidden=true;$('player-art-empty').hidden=false;});
 $('player-enabled').addEventListener('change',()=>{enabled=$('player-enabled').checked;try{localStorage.setItem(KEY,JSON.stringify({enabled}));}catch{$('player-background-status').textContent='Не удалось сохранить настройку.';}read();sync();});
 // Files stay in IndexedDB as Blobs, outside the small localStorage quota.
 function db(){return new Promise((resolve,reject)=>{const open=indexedDB.open('mayersttly.player.media',1);open.onupgradeneeded=()=>open.result.createObjectStore('background');open.onsuccess=()=>resolve(open.result);open.onerror=()=>reject(open.error);});}
 async function storage(mode,value){const database=await db();try{return await new Promise((resolve,reject)=>{const tx=database.transaction('background',mode==='read'?'readonly':'readwrite'),store=tx.objectStore('background');const task=mode==='read'?store.get('banner'):mode==='delete'?store.delete('banner'):store.put(value,'banner');let result;task.onsuccess=()=>result=task.result;tx.oncomplete=()=>resolve(result);tx.onerror=()=>reject(tx.error);tx.onabort=()=>reject(tx.error||new Error('Хранилище недоступно'));});}finally{database.close();}}
 function showBackground(){
  const image=$('player-bg-image'),video=$('player-bg-video');video.pause();
  if(blobURL){URL.revokeObjectURL(blobURL);blobURL='';}image.removeAttribute('src');video.removeAttribute('src');video.load();image.hidden=video.hidden=true;
  if(!background)return;
  image.src=background.poster;image.hidden=false;
  if(!animate())return;
  blobURL=URL.createObjectURL(background.blob);
  if(background.kind==='video'){video.src=blobURL;video.hidden=false;video.play().catch(()=>{video.hidden=true;});}else image.src=blobURL;
 }
 async function loadBackground(){const serial=++loading;try{const value=await storage('read');if(serial!==loading)return;background=value&&['gif','video'].includes(value.kind)&&value.blob instanceof Blob&&value.blob.size<=(value.kind==='gif'?50:24)*1024*1024&&typeof value.poster==='string'&&value.poster.startsWith('data:image/jpeg;')?value:null;showBackground();}catch{$('player-background-status').textContent='Фон недоступен: не удалось открыть локальное хранилище.';}}
 async function prepare(file){
  const gif=file.type==='image/gif',video=['video/mp4','video/webm'].includes(file.type);if(!gif&&!video)throw new Error('Выбери GIF, MP4 или WebM.');if(file.size>(gif?50:24)*1024*1024)throw new Error(gif?'GIF должен быть до 50 МБ.':'Видео должно быть до 24 МБ.');
  const url=URL.createObjectURL(file),element=gif?new Image():document.createElement('video');
  try{
   if(gif){element.src=url;await element.decode();if(element.naturalWidth*element.naturalHeight>4000000)throw new Error('GIF должен быть до 4 мегапикселей.');}
   else{element.muted=true;element.preload='metadata';element.src=url;await new Promise((resolve,reject)=>{const timeout=setTimeout(()=>reject(new Error('Не удалось прочитать видео.')),12000);element.onloadeddata=()=>{clearTimeout(timeout);resolve();};element.onerror=()=>{clearTimeout(timeout);reject(new Error('Этот видеоформат не поддерживается движком. Попробуй WebM.'));};element.load();});if(!Number.isFinite(element.duration)||element.duration>90||element.videoWidth*element.videoHeight>3840*2160)throw new Error('Видео: до 90 секунд и 3840 × 2160.');}
   const canvas=document.createElement('canvas'),width=gif?element.naturalWidth:element.videoWidth,height=gif?element.naturalHeight:element.videoHeight;if(!width||!height)throw new Error('У файла нет изображения.');const scale=Math.min(1,640/width);canvas.width=Math.round(width*scale);canvas.height=Math.round(height*scale);canvas.getContext('2d').drawImage(element,0,0,canvas.width,canvas.height);return {kind:gif?'gif':'video',blob:file,poster:canvas.toDataURL('image/jpeg',.78),name:file.name.slice(0,100)};
  }finally{if(video){element.pause();element.removeAttribute('src');element.load();}URL.revokeObjectURL(url);}
 }
 $('check-music-support').addEventListener('click',async()=>{const button=$('check-music-support');button.disabled=true;const audio=document.createElement('audio'),aac=Boolean(audio.canPlayType('audio/mp4; codecs="mp4a.40.2"'));let protectedPlayback=false;try{await navigator.requestMediaKeySystemAccess('com.widevine.alpha',[{initDataTypes:['cenc'],audioCapabilities:[{contentType:'audio/mp4; codecs="mp4a.40.2"'}]}]);protectedPlayback=true;}catch{}$('music-support-status').textContent='AAC: '+(aac?'поддерживается':'не поддерживается')+'. Защищённое воспроизведение: '+(protectedPlayback?'доступно':'недоступно')+'. '+(!aac||!protectedPlayback?'Некоторые музыкальные сервисы пока не смогут воспроизводить треки в этой сборке.':'Воспроизведение также зависит от требований сайта и аккаунта.');button.disabled=false;});
 $('player-background-add').addEventListener('click',()=>$('player-background-file').click());
 $('player-background-file').addEventListener('change',async()=>{const file=$('player-background-file').files[0];if(!file)return;$('player-background-add').disabled=true;try{const value=await prepare(file);await storage('write',value);background=value;showBackground();$('player-background-status').textContent='Баннер сохранён только на этом устройстве: '+value.name;try{localStorage.setItem('mayersttly.player.banner',String(Date.now()));}catch{}}catch(e){$('player-background-status').textContent=e.message||'Не удалось сохранить фон.';}finally{$('player-background-add').disabled=false;$('player-background-file').value='';}});
 $('player-background-reset').addEventListener('click',async()=>{try{await storage('delete');background=null;showBackground();$('player-background-status').textContent='Фон плеера сброшен.';localStorage.setItem('mayersttly.player.banner',String(Date.now()));}catch{$('player-background-status').textContent='Не удалось удалить фон.';}});
 function sync(){poll();showBackground();}
 window.addEventListener('mayersttlyappearance',sync);document.addEventListener('visibilitychange',sync);reduced.addEventListener('change',sync);window.addEventListener('storage',e=>{if(e.key===KEY){read();sync();}if(e.key==='mayersttly.player.banner')loadBackground();});window.addEventListener('pagehide',()=>{clearTimeout(timer);$('player-bg-video').pause();if(blobURL)URL.revokeObjectURL(blobURL);});
 read();render();poll();loadBackground();window.playerReady=true;
})();
