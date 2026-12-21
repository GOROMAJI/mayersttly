//! Dedicated local editor. No shell dispatch on the ordinary tab client.
use super::super::startup::record;
use super::{State, diagnostics};
use cef::*;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
#[path = "coding_model.rs"]
mod model;
use model::*;
wrap_resource_handler! {struct Bytes{mime:&'static str,data:&'static [u8],pos:Arc<Mutex<usize>>}impl ResourceHandler{
 fn open(&self,_r:Option<&mut Request>,ok:Option<&mut i32>,_c:Option<&mut Callback>)->i32{if let Some(v)=ok{*v=1}1}
 fn response_headers(&self,r:Option<&mut Response>,len:Option<&mut i64>,_u:Option<&mut CefString>){
 if let Some(r)=r{r.set_status(200);r.set_mime_type(Some(&CefString::from(self.mime)));r.set_charset(Some(&CefString::from("utf-8")));r.set_header_by_name(Some(&CefString::from("Cache-Control")),Some(&CefString::from("no-store")),1);}
 if let Some(v)=len{*v=self.data.len() as i64}}
 fn read(&self,out:*mut u8,n:i32,count:Option<&mut i32>,_c:Option<&mut ResourceReadCallback>)->i32{
 let Some(count)=count else{return 0};*count=0;if out.is_null()||n<=0{return 0}
 let mut p=self.pos.lock().unwrap();let n=(n as usize).min(self.data.len()-*p);
 // CEF supplies a writable buffer of n bytes for this call.
 unsafe{std::ptr::copy_nonoverlapping(self.data[*p..].as_ptr(),out,n)}*p+=n;*count=n as i32;(n>0)as i32}
}}
wrap_resource_request_handler! {struct Local{}impl ResourceRequestHandler{
 fn on_before_resource_load(&self,_b:Option<&mut Browser>,_f:Option<&mut Frame>,_r:Option<&mut Request>,_c:Option<&mut Callback>)->ReturnValue{ReturnValue::CONTINUE}
 fn resource_handler(&self,_b:Option<&mut Browser>,_f:Option<&mut Frame>,r:Option<&mut Request>)->Option<ResourceHandler>{
 let (mime,data)=asset(&CefString::from(&r?.url()).to_string())?;
 Some(Bytes::new(mime,data,Default::default()))}
}}
wrap_request_handler! {struct Guard{}impl RequestHandler{
 fn on_before_browse(&self,_b:Option<&mut Browser>,f:Option<&mut Frame>,r:Option<&mut Request>,_g:i32,_d:i32)->i32{
 (!f.is_some_and(|f|f.is_main()!=0)||!r.is_some_and(|r|CefString::from(&r.url()).to_string()==URL)) as i32}
 fn resource_request_handler(&self,_b:Option<&mut Browser>,_f:Option<&mut Frame>,r:Option<&mut Request>,_nav:i32,_dl:i32,_i:Option<&CefString>,off:Option<&mut i32>)->Option<ResourceRequestHandler>{
 if r.is_some_and(|r|CefString::from(&r.url()).to_string().starts_with("blob:https://coding.mayersttly.invalid/")){return None}
 if let Some(x)=off{*x=1}Some(Local::new())}
}}
wrap_life_span_handler! {struct Life{} impl LifeSpanHandler{
fn on_before_popup(&self,_b:Option<&mut Browser>,_f:Option<&mut Frame>,_p:i32,_t:Option<&CefString>,_n:Option<&CefString>,_d:WindowOpenDisposition,_u:i32,_a:Option<&PopupFeatures>,_i:Option<&mut WindowInfo>,_c:Option<&mut Option<Client>>,_s:Option<&mut BrowserSettings>,_e:Option<&mut Option<DictionaryValue>>,_j:Option<&mut i32>)->i32{1}
}}
type SharedSession = Arc<Mutex<Session>>;
wrap_jsdialog_handler! {struct Bridge{session:SharedSession,state:State}impl JsdialogHandler{
 fn on_jsdialog(&self,b:Option<&mut Browser>,o:Option<&CefString>,kind:JsdialogType,msg:Option<&CefString>,data:Option<&CefString>,cb:Option<&mut JsdialogCallback>,_s:Option<&mut i32>)->i32{
 if kind!=JsdialogType::PROMPT||!msg.is_some_and(|m|m.to_string()=="studio45"){return 0}
 let owner=b.as_deref().and_then(|b|b.host()).map(|h|h.window_handle().0 as *mut std::ffi::c_void).unwrap_or(std::ptr::null_mut());
 let frame=b.and_then(|b|b.main_frame()).map(|f|CefString::from(&f.url()).to_string()).unwrap_or_default();
 let origin=o.map(|o|o.to_string()).unwrap_or_default();
 if let Some(cb)=cb{
 let value=data.map(|s|s.to_string()).filter(|s|s.len()<=104857600&&trusted(&origin,&frame)).and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok()).map(|v|if v["op"]=="save"{save(owner,&v,&self.session)}else{self.session.lock().unwrap().dispatch(v)});
 if let Some(mut v)=value{
 if let Some(page)=v["page"].as_str(){
 if self.state.borrow().tabs.len()>=32{v=serde_json::json!({"err":"Лимит вкладок"});diagnostics::hit::coding_run_errors_count();}
 else{let mut task=Preview::new(self.state.clone(),page.to_owned());post_task(ThreadId::UI,Some(&mut task));v=serde_json::json!({"out":"Открыто в новой вкладке"});}
 }
 cb.cont(1,Some(&CefString::from(v.to_string().as_str())))}else{cb.cont(0,None)}}
 1}
}}
wrap_client! {struct Studio{session:SharedSession,state:State}impl Client{
 fn jsdialog_handler(&self)->Option<JsdialogHandler>{Some(Bridge::new(self.session.clone(),self.state.clone()))}
 fn request_handler(&self)->Option<RequestHandler>{Some(Guard::new())}
 fn life_span_handler(&self)->Option<LifeSpanHandler>{Some(Life::new())}
}}
wrap_browser_view_delegate! {struct ViewStyle{}impl ViewDelegate{}impl BrowserViewDelegate{fn browser_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}}}
wrap_window_delegate! {struct Panel45{state:State}impl ViewDelegate{}impl PanelDelegate{}impl WindowDelegate{
 fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
 fn can_close(&self,w:Option<&mut Window>)->i32{
 let Some(w)=w else{return 1};
 if self.state.borrow().closing || w.child_view_count()==0{return 1}
 w.child_view_at(0).and_then(|v|v.as_browser_view()).and_then(|v|v.browser()).and_then(|b|b.host()).map_or(1,|h|h.try_close_browser())
 }
 fn on_window_created(&self,w:Option<&mut Window>){
 let Some(w)=w else{return};let mut ctx=self.state.borrow().context.clone();
 let mut c=Studio::new(Arc::new(Mutex::new(Session{cwd:std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(||PathBuf::from("C:\\")),..Default::default()})),self.state.clone());
 let mut style=ViewStyle::new();
 let Some(view)=browser_view_create(Some(&mut c),Some(&CefString::from(URL)),Some(&BrowserSettings::default()),None,ctx.as_mut(),Some(&mut style))else{w.close();return};
 self.state.borrow_mut().coding=Some(w.clone());w.set_title(Some(&CefString::from("Кодинг · MayerSttly")));w.set_to_fill_layout();w.add_child_view(Some(&mut View::from(&view)));w.center_window(Some(&Size{width:1140,height:760}));w.show();view.request_focus();diagnostics::hit::coding_tab_opened_count();
 }
 fn on_window_destroyed(&self,_w:Option<&mut Window>){self.state.borrow_mut().coding=None;}
}}
pub(super) fn open(s: &State) {
    let existing = s.borrow().coding.clone();
    if let Some(w) = existing {
        w.activate();
        return;
    }
    let mut d = Panel45::new(s.clone());
    window_create_top_level(Some(&mut d));
}
pub(super) fn close(s: &State) {
    let existing = s.borrow_mut().coding.take();
    if let Some(w) = existing {
        w.close();
    }
}

// The renderer supplies only text and a suggested leaf. The destination
// always comes from the owner's native Save As dialog.
wrap_task!{struct Preview{state:State,url:String}impl Task{fn execute(&self){
 if !self.state.borrow().closing{super::new_tab(&self.state,super::SavedTab{url:self.url.clone(),title:"HTML".into(),group_id:None,pinned:false},true)}
}}}
fn save(owner: *mut std::ffi::c_void, v: &serde_json::Value,session:&SharedSession) -> serde_json::Value {
    use serde_json::json;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let Some(text) = v["text"].as_str().filter(|s| s.len() <= 16 * 1024 * 1024) else {
        return json!({"err":"Лимит файла 16 МБ"});
    };
    let name = v["name"]
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() < 240
                && !s.contains(['\\', '/', ':', '\0', '*', '?', '"', '<', '>', '|'])
                && !s.starts_with('.')
        })
        .unwrap_or("code.txt");
    let mut file = vec![0u16; 32768];
    for (a, b) in file.iter_mut().zip(name.encode_utf16()) {
        *a = b
    }
    let filter: Vec<_> = "Все файлы\0*.*\0\0".encode_utf16().collect();
    let mut args = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        Flags: OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_EXPLORER,
        ..Default::default()
    };
    // Pointers above refer to live buffers throughout this modal call.
    if unsafe { GetSaveFileNameW(&mut args) } == 0 {
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 {
            json!({"cancel":true})
        } else {
            json!({"err":format!("Ошибка диалога {code}")})
        };
    }
    use std::os::windows::ffi::OsStringExt;
    let end = file.iter().position(|x| *x == 0).unwrap_or(file.len());
    let path = PathBuf::from(std::ffi::OsString::from_wide(&file[..end]));
    match model::write_document(&path, text) {
        Ok(()) => {let mut s=session.lock().unwrap();let id=s.saved.len();s.saved.push(path.clone());json!({"id":id,"name":path.file_name().unwrap_or_default().to_string_lossy()})},
        Err(e) => json!({"err":e.to_string()}),
    }
}
