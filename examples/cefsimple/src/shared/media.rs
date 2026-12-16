//! Media commands from the exact bundled home file only; no accounts or credentials.
use super::*;
#[path = "media_state.rs"]
mod state;
pub(super) use state::Media;
pub(super) fn protections(media:&Media,id:u64)->(bool,bool){
    (media.sessions.contains_key(&id),media.pending.contains_key(&id))
}
pub(super) fn sizes(media: &Media) -> (usize, usize) {
    (media.sessions.len(), media.pending.len())
}
fn trusted(f:&Frame)->bool{f.is_main()!=0&&super::super::media_renderer::trusted(&CefString::from(&f.url()).to_string())}
fn publish(s:&State){let d=s.borrow();if d.private{return}let sessions=d.media.sessions.iter().filter(|(id,_)|d.tabs.iter().any(|t|t.id==**id)).map(|(_,v)|v.clone()).collect::<Vec<_>>();let code=format!("window.mayerPlayerUpdate?.({});",serde_json::to_string(&sessions).unwrap());for t in &d.tabs{if t.id!=d.active{continue}if let Some(f)=t.view.as_ref().and_then(|v|v.browser()).and_then(|b|b.main_frame()){if trusted(&f){f.execute_java_script(Some(&CefString::from(code.as_str())),None,0);}}}}
fn send(f:&Frame,action:&str,token:i32){if let Some(mut message)=process_message_create(Some(&CefString::from("mayer.player.probe"))){if let Some(a)=message.argument_list(){a.set_string(0,Some(&CefString::from(&f.url())));a.set_string(1,Some(&CefString::from(action)));a.set_int(2,token);diagnostics::hit::media_request_sent();f.send_process_message(ProcessId::RENDERER,Some(&mut message));}}}
pub(super) fn reply(s:&State,id:u64,browser:Option<&mut Browser>,frame:Option<&mut Frame>,source:ProcessId,message:Option<&mut ProcessMessage>)->i32{
 let(Some(b),Some(f),Some(m))=(browser,frame,message)else{return 0};let name=CefString::from(&m.name()).to_string();if !matches!(name.as_str(),"mayer.player.control"|"mayer.player.reply"){return 0}if source!=ProcessId::RENDERER||s.borrow().private||f.is_main()==0{return 1}
 let valid={let d=s.borrow();d.tabs.iter().find(|t|t.id==id).and_then(|t|t.view.as_ref()).and_then(|v|v.browser()).map(|v|v.identifier()==b.identifier()).unwrap_or(false)};if !valid{return 1}let Some(a)=m.argument_list()else{return 1};
 if name=="mayer.player.control"{
  if !trusted(f)||s.borrow().active!=id{return 1}let command=CefString::from(&a.string(0)).to_string();
  if command=="snapshot"{let frames={let mut d=s.borrow_mut();if d.media.last.map(|t|t.elapsed().as_millis()<900).unwrap_or(false){return 1}d.media.last=Some(std::time::Instant::now());d.media.serial=d.media.serial.wrapping_add(1);d.media.pending.clear();let token=d.media.serial;let frames=d.tabs.iter().filter_map(|t|{let f=t.view.as_ref()?.browser()?.main_frame()?;let u=CefString::from(&f.url()).to_string();safe_url(&u,"").filter(|_|u.starts_with("https://")||u.starts_with("http://"))?;Some((t.id,f))}).collect::<Vec<_>>();d.media.sessions.retain(|id,_|frames.iter().any(|(i,_)|id==i));for(id,_)in &frames{d.media.pending.insert(*id,token);}frames.into_iter().map(|(_,f)|(f,token)).collect::<Vec<_>>()};publish(s);for(f,token)in frames{send(&f,"snapshot",token);}}
  else if matches!(command.as_str(),"toggle"|"previous"|"next"|"open"){let target=a.int(1)as u64;let frame={let d=s.borrow();if !d.media.sessions.contains_key(&target){return 1}d.tabs.iter().find(|t|t.id==target).and_then(|t|t.view.as_ref()).and_then(|v|v.browser()).and_then(|b|b.main_frame())};if let Some(f)=frame{if command=="open"{activate(s,target)}else{send(&f,&command,0);}}}
 }else{
  diagnostics::hit::media_response_received();
  let token=a.int(0);{let mut d=s.borrow_mut();if d.media.pending.remove(&id)!=Some(token){return 1}}
  let raw=CefString::from(&a.string(1)).to_string();let mut entry=None;
  if raw.len()<=8192{if let Ok(v)=serde_json::from_str::<serde_json::Value>(&raw){let text=|key:&str|max_text(v[key].as_str().unwrap_or(""),240);let art=v["artwork"].as_str().unwrap_or("");let artwork=if art.len()<=4096&&(art.starts_with("https://")||art.starts_with("http://")||(art.starts_with("data:image/")&&art.contains(";base64,"))){art}else{""};let url=CefString::from(&f.url()).to_string();let service=url::Url::parse(&url).ok().and_then(|u|u.host_str().map(str::to_owned)).unwrap_or_default();entry=Some(serde_json::json!({"id":id,"title":text("title"),"artist":text("artist"),"album":text("album"),"service":service,"artwork":artwork,"playing":v["playing"].as_bool().unwrap_or(false),"position":v["position"].as_f64().filter(|v|v.is_finite()&&*v>=0.).unwrap_or(0.),"duration":v["duration"].as_f64().filter(|v|v.is_finite()&&*v>=0.).unwrap_or(0.),"canToggle":v["canToggle"].as_bool().unwrap_or(false),"canPrevious":v["canPrevious"].as_bool().unwrap_or(false),"canNext":v["canNext"].as_bool().unwrap_or(false)}));}}
  {let mut d=s.borrow_mut();if let Some(v)=entry{d.media.sessions.insert(id,v);}else{d.media.sessions.remove(&id);}}if s.borrow().media.pending.is_empty(){publish(s);}
 }1
}
fn max_text(s:&str,n:usize)->String{s.chars().take(n).collect()}
