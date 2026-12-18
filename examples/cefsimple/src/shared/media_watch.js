(()=>{
 if(window.__mst33 || !["open.spotify.com","music.yandex.ru","music.yandex.com"].includes(location.hostname))return;
 window.__mst33=true;
 const listeners=new AbortController(),restore=[];
 window.__mst33Stop=()=>{remaining=0;listeners.abort();restore.forEach(f=>f());delete window.__mst33;delete window.__mst33Stop};
 const log=console.info.bind(console);
 let remaining=120;
 const emit=event=>{if(remaining-->0)log("MST33:"+event)};
 for(const name of ["encrypted","waitingforkey","playing","loadedmetadata","error"]){
 document.addEventListener(name,e=>{
 if(!(e.target instanceof HTMLMediaElement))return;
 emit(name==="error"?["error","MEDIA_ERR_ABORTED","MEDIA_ERR_NETWORK","MEDIA_ERR_DECODE","MEDIA_ERR_SRC_NOT_SUPPORTED"][e.target.error?.code]||"error":name);
 },{capture:true,signal:listeners.signal});
 }
 // Only observe calls in the tab opened explicitly from diagnostics.
 const watch=(obj,key,observe)=>{
 if(typeof obj?.[key]!=="function")return;
 try{const old=Object.getOwnPropertyDescriptor(obj,key);const proxy=new Proxy(obj[key],{apply(fn,self,args){
 const value=Reflect.apply(fn,self,args);
 try{observe(args,value)}catch{}
 return value;
 } });obj[key]=proxy;restore.push(()=>{if(obj[key]===proxy){if(old)Object.defineProperty(obj,key,old);else delete obj[key]}})}catch{}
 };
 const seen=new Set();
 const hint=([type])=>{
 if(typeof type!=="string")return;
 const kind=/mp4a|audio\/aac/i.test(type)?"AAC":/opus/i.test(type)?"Opus":/audio\/mpeg/i.test(type)?"MP3":/avc1/i.test(type)?"H264":/vp9|vp09/i.test(type)?"VP9":null;
 if(kind&&!seen.has(kind)){seen.add(kind);emit("probe "+kind)}
 };
 watch(window.MediaSource,"isTypeSupported",hint);
 watch(HTMLMediaElement.prototype,"canPlayType",hint);
 watch(window.MediaSource?.prototype,"addSourceBuffer",([type])=>{
 if(typeof type==="string")emit("MSE "+(/mp4a/i.test(type)?"AAC":/opus/i.test(type)?"Opus":/mpeg/i.test(type)?"MP3":/avc1/i.test(type)?"H264":/vp9|vp09/i.test(type)?"VP9":"other"));
 });
 watch(navigator,"requestMediaKeySystemAccess",(_,promise)=>{
 promise.then(()=>emit("EME ok"),e=>emit("EME "+(["SecurityError","NotAllowedError","NotSupportedError"].includes(e?.name)?e.name:"other")));
 });
})();