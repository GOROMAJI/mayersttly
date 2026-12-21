(()=>{
 const old=document.querySelector('dialog[data-mayer-reader]');
 if(old){old.close();old.remove();return 'off'}
 const candidates=[...document.querySelectorAll('article,main,[role="main"]')];
 if(!candidates.length)candidates.push(...document.querySelectorAll('section,div'),document.body);
 const score=e=>e.innerText?.trim().length||0;
 const source=candidates.filter(Boolean).slice(0,600).reduce((a,b)=>a&&score(a)>=score(b)?a:b,null);
 if(!source)return 'empty';
 const skip='nav,aside,footer,form,script,style,button,iframe,[hidden],[aria-hidden=true],[role=navigation],.advertisement,.ads,.sidebar,.menu,.comments,[data-ad]';
 const chunks=[];
 for(const node of source.querySelectorAll('h1,h2,h3,h4,p,li,blockquote,pre,figcaption')){
  if(node.closest(skip)||node.matches('li:has(p),blockquote:has(p)')||node.getClientRects().length===0)continue;
  const text=node.innerText.trim();if(text)chunks.push([node.localName,text]);
  if(chunks.length>=5000)break;
 }
 if(!chunks.length){const clone=source.cloneNode(true);clone.querySelectorAll(skip).forEach(n=>n.remove());chunks.push(['p',clone.textContent.trim()])}
 if(chunks.reduce((n,x)=>n+x[1].length,0)<80)return 'empty';
 const layer=document.createElement('dialog');layer.dataset.mayerReader='';
 layer.style.cssText='position:fixed;inset:0;width:100vw;height:100vh;max-width:none;max-height:none;box-sizing:border-box;margin:0;padding:0;border:0;background:__BG__;color:__FG__;overflow:auto';
 const root=layer.attachShadow?document.createElement('div'):null;
 layer.append(root);const shadow=root.attachShadow({mode:'closed'});
 const css=document.createElement('style');css.textContent=':host{display:block;color:__FG__;background:__BG__}article{max-width:70ch;margin:auto;padding:30px 6vw 10vh;line-height:1.75;font:21px/1.76 Georgia,serif;overflow-wrap:anywhere}h1,h2,h3{font-family:Segoe UI,sans-serif;line-height:1.22}pre{white-space:pre-wrap}button{position:sticky;top:12px;float:right;margin:12px;background:__FG__;color:__BG__;padding:10px 18px;font:15px Segoe UI;border-radius:22px;border:0;cursor:pointer}';
 const close=document.createElement('button');close.textContent='Закрыть   ×';close.onclick=()=>layer.close();
 const article=document.createElement('article');
 if(!chunks.some(x=>x[0]==='h1'))chunks.unshift(['h1',document.title]);
 for(const [tag,text] of chunks){const el=document.createElement(tag);el.textContent=text;article.append(el)}
 shadow.append(css,close,article);document.documentElement.append(layer);
 layer.onclose=()=>layer.remove();layer.showModal();return 'on'
})()