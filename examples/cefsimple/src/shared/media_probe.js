(()=>{
 'use strict';
 if(window.__mayerMediaProbe)return;
 const handlers=new Map(),session=navigator.mediaSession;
 if(session){const original=session.setActionHandler.bind(session);session.setActionHandler=(name,handler)=>{original(name,handler);if(handler)handlers.set(name,handler);else handlers.delete(name);};}
 const elements=()=>[...document.querySelectorAll('audio,video')].filter(e=>e.currentSrc||e.src||e.srcObject);
 function current(){const all=elements();return all.find(e=>!e.paused&&!e.ended)||all.find(e=>e.currentTime>0)||all[0];}
 Object.defineProperty(window,'__mayerMediaProbe',{value:(action)=>{
  const media=current(),meta=session?.metadata,playing=session?.playbackState==='playing'||Boolean(media&&!media.paused&&!media.ended);
  if(action!=='snapshot'){
   const name=action==='toggle'?(playing?'pause':'play'):action==='previous'?'previoustrack':action==='next'?'nexttrack':'';
   if(name&&handlers.has(name)){try{handlers.get(name)({action:name});}catch{} }
   else if(media&&name==='pause')media.pause();
   else if(media&&name==='play')media.play().catch(()=>{});
   return '';
  }
  if(!media&&!meta)return '';
  const clean=s=>String(s||'').slice(0,240),art=meta?.artwork?.find(a=>{try{return ['https:','http:','data:'].includes(new URL(a.src,location.href).protocol);}catch{return false;}});
  let artwork='';if(art){try{const u=new URL(art.src,location.href);if(u.protocol==='https:'||u.protocol==='http:')artwork=u.href;else if(/^data:image\/(png|jpeg|webp);base64,/.test(art.src)&&art.src.length<4096)artwork=art.src;}catch{}}
  return JSON.stringify({title:clean(meta?.title||document.title),artist:clean(meta?.artist),album:clean(meta?.album),artwork,playing,position:Number.isFinite(media?.currentTime)?media.currentTime:0,duration:Number.isFinite(media?.duration)?media.duration:0,canToggle:Boolean(media||handlers.has('play')||handlers.has('pause')),canPrevious:handlers.has('previoustrack'),canNext:handlers.has('nexttrack')});
 },configurable:false,writable:false});
})();