(()=>{
"use strict";
const specs=[
 ["AAC-LC","audio/mp4","mp4a.40.2"],["HE-AAC","audio/mp4","mp4a.40.5"],["MP3","audio/mpeg",""],
 ["Opus · Ogg","audio/ogg","opus"],["Opus · WebM","audio/webm","opus"],
 ["H.264 Baseline","video/mp4","avc1.42E01E"],["H.264 Main","video/mp4","avc1.4D401E"],["H.264 High","video/mp4","avc1.64001F"],
 ["HEVC / H.265","video/mp4","hvc1"],["AV1","video/mp4","av01.0.05M.08"],["VP9","video/webm","vp9"],["VP8","video/webm","vp8"]
];
const $=s=>document.querySelector(s);
const report={formats:[],secureContext:isSecureContext};
const label=b=>b==null?"нет данных":b?"да":"нет";
function render(){
 const dl=$("#status");dl.replaceChildren();
 const row=(k,v,c="")=>{let a=document.createElement("dt"),b=document.createElement("dd");a.textContent=k;b.textContent=v;b.className=c;dl.append(a,b)};
 for(const [i,n] of ["H.264","VP9","Opus"].entries()){
 const r=report.eme?.[i];row("Widevine · "+n,r||"проверка…",r==="ok"?"ok":r?"no":"");
 }
 row("Файл CDM в проверенных папках",label(report.widevine_file_found));
 row("GPU-процесс",label(report.gpu_process_running));
 row("Media Foundation","не определено");
 row("Ошибки доступа EME на сайтах",report.eme_errors_count??0);
 const log=$("#events");log.textContent=report.media_events?.join("\n")||"Событий пока нет";log.scrollTop=log.scrollHeight;
}
window.showProbe=data=>{Object.assign(report,data);render()};
for(const [name,type,codec] of specs){
 const mime=codec?type+'; codecs="'+codec+'"':type;
 const canPlayType=document.createElement(type.split("/")[0]).canPlayType(mime);
 const mse=window.MediaSource?.isTypeSupported(mime)??null;
 report.formats.push({name,mime,canPlayType,mse});
 const tr=$("tbody").insertRow();tr.title=mime;
 tr.insertCell().textContent=name;
 const cell=tr.insertCell();cell.textContent=canPlayType||'""';cell.className=canPlayType==="probably"?"ok":canPlayType?"maybe":"no";
 tr.insertCell().textContent=label(mse);
}
$("#summary").textContent='Пустая строка означает отсутствие заявленной поддержки. MSE показывает возможность передачи потока через MediaSource. Наведите на строку для просмотра MIME.';
const tell=x=>console.info("MST33:"+x);
async function probe(i){
 if(!navigator.requestMediaKeySystemAccess)return "no-api";
 const cfg={initDataTypes:[i===5?"cenc":"webm"],[i===4?"audioCapabilities":"videoCapabilities"]:[{contentType:report.formats[i].mime}]};
 try{return await Promise.race([navigator.requestMediaKeySystemAccess("com.widevine.alpha",[cfg]).then(()=>"ok"),new Promise(r=>setTimeout(()=>r("timeout"),8000))])}
 catch(e){return ["NotSupportedError","SecurityError","NotAllowedError"].includes(e.name)?e.name:"other"}
}
async function run(){
 $("#rerun").disabled=true;report.eme=null;render();
 report.eme=await Promise.all([5,10,4].map(probe));
 tell(JSON.stringify({codecs:report.formats.map(v=>v.canPlayType),eme:report.eme}));
 render();$("#rerun").disabled=false;
}
$("#rerun").onclick=run;
$("#save").onclick=()=>{
 const link=document.createElement("a");link.href=URL.createObjectURL(new Blob([JSON.stringify(report,null,2)],{type:"application/json"}));
 link.download="mayersttly-media.json";link.click();setTimeout(()=>URL.revokeObjectURL(link.href),30000);
};
document.addEventListener("visibilitychange",()=>{if(!document.hidden)tell("refresh")});
setTimeout(()=>tell("refresh"),3000);
run();
})();