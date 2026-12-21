//! Site integration uses native Views and CEF callbacks, never a page bridge.
use super::*;
use std::collections::HashMap;

#[path = "site_discard.rs"]
mod site_discard;

#[derive(Default)]
pub(super) struct Sites {
    pub browsers: HashMap<i32, u64>,
    pub pending: HashMap<(u64, i32), u64>,
    pub notices: HashMap<u64, String>,
    pub last_command:u64,
    discard_result: Option<serde_json::Value>,
    pub last_accelerator:i32,
    prompts: Vec<Shared<RefCell<Prompt>>>,
}
enum Reply {
    Media(MediaAccessCallback, u32),
    Permission(PermissionPromptCallback),
    Unload(JsdialogCallback),
}
struct Prompt {
    tab: u64,
    browser: Browser,
    url: String,
    origin: String,
    description: String,
    key: Option<u64>,
    reply: Option<Reply>,
    window: Option<Window>,
}
fn origin(value: &str) -> String {
    url::Url::parse(value)
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_else(|_| "неизвестный источник".into())
}
fn secure(value: &str) -> bool {
    url::Url::parse(value)
        .map(|u| {
            u.scheme() == "https"
                || (u.scheme() == "http"
                    && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
        })
        .unwrap_or(false)
}
fn finish(reply: Reply, allow: bool) {
    match reply {
        Reply::Media(cb, mask) => cb.cont(if allow { mask } else { 0 }),
        Reply::Permission(cb) => cb.cont(if allow {
            PermissionRequestResult::ACCEPT
        } else {
            PermissionRequestResult::DENY
        }),
        Reply::Unload(cb) => cb.cont(allow.into(), None),
    }
}
fn present(
    s: &State,
    tab: u64,
    browser: Browser,
    request_origin: String,
    description: String,
    key: Option<u64>,
    reply: Reply,
) {
    let url = browser
        .main_frame()
        .map(|f| CefString::from(&f.url()).to_string())
        .unwrap_or_default();
    let deny = {
        let d = s.borrow();
        d.site.prompts.len() >= 8
            || !d.tabs.iter().any(|t| t.id == tab)
            || (d.closing && !matches!(&reply, Reply::Unload(_)))
    };
    if deny {
        if matches!(&reply,Reply::Unload(_)){cancel_user_close(s,tab);}
        finish(reply, false);
        return;
    }
    let p = Shared::new(RefCell::new(Prompt {
        tab,
        browser,
        url,
        origin: request_origin,
        description,
        key,
        reply: Some(reply),
        window: None,
    }));
    s.borrow_mut().site.prompts.push(p.clone());
    let mut delegate = PromptWindow::new(s.clone(), p);
    window_create_top_level(Some(&mut delegate));
}
fn decide(s: &State, p: &Shared<RefCell<Prompt>>, allow: bool) {
    let (reply, w, valid) = {
        let mut p = p.borrow_mut();
        let valid = p
            .browser
            .main_frame()
            .map(|f| CefString::from(&f.url()).to_string() == p.url)
            .unwrap_or(false);
        (p.reply.take(), p.window.clone(), valid)
    };
    if let Some(reply) = reply {
        if matches!(&reply, Reply::Unload(_)) && !(allow && valid) {
            let tab = p.borrow().tab;
            cancel_user_close(s,tab);
            if s.borrow().tabs.iter().any(|t| t.id == tab) {
                activate(s, tab);
            }
            dirty(s);
        }
        finish(reply, allow && valid);
    }
    if let Some(w) = w {
        w.close();
    }
}
pub(super) fn cancel(s: &State, tab: u64) {
    let prompts = s
        .borrow()
        .site
        .prompts
        .iter()
        .filter(|p| p.borrow().tab == tab)
        .cloned()
        .collect::<Vec<_>>();
    for p in prompts {
        decide(s, &p, false);
    }
}
fn dismissed(s: &State, tab: u64, key: u64) {
    let prompts = s
        .borrow()
        .site
        .prompts
        .iter()
        .filter(|p| {
            let p = p.borrow();
            p.tab == tab && p.key == Some(key)
        })
        .cloned()
        .collect::<Vec<_>>();
    for p in prompts {
        let w = {
            let mut p = p.borrow_mut();
            p.reply = None;
            p.window.clone()
        };
        if let Some(w) = w {
            w.close();
        }
    }
}
pub(super) fn error(s: &State, tab: u64, url: &str, code: Errorcode, certificate: bool) {
    if code!=Errorcode::ABORTED && s.borrow().probe.watched.contains(&tab){media_diagnostics::status(s,tab,url,0);}
    if code == Errorcode::ABORTED {
        return;
    }
    let message = format!(
        "{} · {} · {:?}. Повторить: F5",
        if certificate {
            "Сертификат не прошёл проверку — соединение заблокировано"
        } else {
            "Не удалось загрузить страницу"
        },
        origin(url),
        code
    );
    {
        let mut d = s.borrow_mut();
        if let Some(t) = d.tabs.iter_mut().find(|t| t.id == tab) {
            if let Some(u) = safe_url(url, "") {
                t.data.url = u;
            }
        }
        d.site.notices.insert(tab, message);
    }
    invalidate(s,|u|{u.url();u.layout=true;});

    dirty(s);
}
pub(super) fn started(s: &State, tab: u64) {
    cancel(s, tab);
    let removed=s.borrow_mut().site.notices.remove(&tab).is_some();
    if removed {invalidate(s,|u|u.layout=true);}

}

wrap_textfield_delegate! {struct ReadOnly{}impl ViewDelegate{}impl TextfieldDelegate{}}
wrap_button_delegate! {struct Answer{state:State,prompt:Shared<RefCell<Prompt>>,allow:bool}impl ViewDelegate{fn preferred_size(&self,_view:Option<&mut View>)->Size{Size{width:225,height:38}}}impl ButtonDelegate{fn on_button_pressed(&self,_button:Option<&mut Button>){decide(&self.state,&self.prompt,self.allow);}}}
wrap_window_delegate! {struct PromptWindow{state:State,prompt:Shared<RefCell<Prompt>>}impl ViewDelegate{
    fn preferred_size(&self,_view:Option<&mut View>)->Size{Size{width:780,height:250}}
}impl PanelDelegate{}impl WindowDelegate{
    fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
    fn can_close(&self,_window:Option<&mut Window>)->i32{1}
    fn on_window_created(&self,window:Option<&mut Window>){let Some(w)=window else{return};design::window_icon(w);design::window_frame(w,&self.state.borrow().appearance);self.prompt.borrow_mut().window=Some(w.clone());w.set_background_color(design::colors(&self.state.borrow().appearance).0);w.set_title(Some(&CefString::from("Запрос сайта — Mayersttly")));w.set_to_box_layout(Some(&box_settings(false)));
        let p=self.prompt.borrow();let unload=matches!(&p.reply,Some(Reply::Unload(_)));let strings=[p.description.clone(),format!("Источник: {}",p.origin),format!("Страница: {}",origin(&p.url))];drop(p);
        for text in strings{let mut delegate=ReadOnly::new();if let Some(t)=textfield_create(Some(&mut delegate)){t.set_read_only(1);diagnostics::hit::cef_set_text_count();t.set_text(Some(&CefString::from(text.as_str())));let row=make_bar(42);row.add_child_view(Some(&mut View::from(&t)));if let Some(l)=row.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&t)),1);}w.add_child_view(Some(&mut View::from(&row)));}}
        let answers=make_bar(48);w.add_child_view(Some(&mut View::from(&answers)));for(_i,(allow,text))in [(false,if unload{"Остаться"}else{"Запретить"}),(true,if unload{"Покинуть страницу"}else{"Разрешить"})].into_iter().enumerate(){let mut d=Answer::new(self.state.clone(),self.prompt.clone(),allow);if let Some(b)=label_button_create(Some(&mut d),Some(&CefString::from(text))){design::button(&b,&self.state.borrow().appearance,allow);answers.add_child_view(Some(&mut View::from(&b)));if !allow{b.request_focus();}}}w.show();
    }
    fn on_window_destroyed(&self,_window:Option<&mut Window>){let reply={let mut p=self.prompt.borrow_mut();p.window=None;p.reply.take()};self.state.borrow_mut().site.prompts.retain(|p|!Shared::ptr_eq(p,&self.prompt));if let Some(r)=reply{if matches!(&r,Reply::Unload(_)){let tab=self.prompt.borrow().tab;cancel_user_close(&self.state,tab);dirty(&self.state);}finish(r,false);}}
}}
wrap_permission_handler! {pub struct Permissions{state:State,tab:u64}impl PermissionHandler{
    fn on_request_media_access_permission(&self,browser:Option<&mut Browser>,_frame:Option<&mut Frame>,requesting_origin:Option<&CefString>,requested_permissions:u32,callback:Option<&mut MediaAccessCallback>)->i32{
        let Some(cb)=callback else{return 0};let o=requesting_origin.map(|o|o.to_string()).unwrap_or_default();
        if requested_permissions==0 || requested_permissions&!3!=0 || !secure(&o) || privacy::denied(&self.state,&o,((requested_permissions&1)<<12)|((requested_permissions&2)<<1)){cb.cont(0);return 1}
        if let Some(b)=browser{let description=match requested_permissions{1=>"Доступ к микрофону",2=>"Доступ к камере",_=>"Доступ к камере и микрофону"};present(&self.state,self.tab,b.clone(),origin(&o),description.into(),None,Reply::Media(cb.clone(),requested_permissions));}else{cb.cont(0);}1
    }
    fn on_show_permission_prompt(&self,browser:Option<&mut Browser>,prompt_id:u64,requesting_origin:Option<&CefString>,requested_permissions:u32,callback:Option<&mut PermissionPromptCallback>)->i32{
        let Some(cb)=callback else{return 0};let o=requesting_origin.map(|o|o.to_string()).unwrap_or_default();let supported=(1<<2)|(1<<8)|(1<<12)|(1<<15);
        if requested_permissions==0 || requested_permissions&!supported!=0 || !secure(&o) || privacy::denied(&self.state,&o,requested_permissions){cb.cont(PermissionRequestResult::DENY);return 1}
        if let Some(b)=browser{let labels=[(1<<2,"камера"),(1<<8,"местоположение"),(1<<12,"микрофон"),(1<<15,"уведомления")].into_iter().filter(|(bit,_)|requested_permissions&bit!=0).map(|(_,label)|label).collect::<Vec<_>>().join(", ");present(&self.state,self.tab,b.clone(),origin(&o),format!("Сайт запрашивает: {labels}"),Some(prompt_id),Reply::Permission(cb.clone()));}else{cb.cont(PermissionRequestResult::DENY);}1
    }
    fn on_dismiss_permission_prompt(&self,_browser:Option<&mut Browser>,prompt_id:u64,_result:PermissionRequestResult){dismissed(&self.state,self.tab,prompt_id);}
}}
wrap_request_handler! {pub struct Requests{state:State,tab:u64}impl RequestHandler{
    fn on_before_browse(&self,_browser:Option<&mut Browser>,_frame:Option<&mut Frame>,request:Option<&mut Request>,_gesture:i32,_redirect:i32)->i32{
        let Some(r)=request else{return 0};
        if str_utils::has_scheme(&CefString::from(&r.url()).to_string(),"mayersttly:"){return 1}
        if let (Some(b),Some(f))=(_browser,_frame) && f.is_main()!=0 {
            let post=CefString::from(&r.method()).to_string().eq_ignore_ascii_case("POST");
            scroll::before(&self.state,self.tab,b,post);
        }
        0
    }
    fn on_certificate_error(&self,_browser:Option<&mut Browser>,cert_error:Errorcode,request_url:Option<&CefString>,_ssl_info:Option<&mut Sslinfo>,_callback:Option<&mut Callback>)->i32{let _=(cert_error,request_url);0}
    fn on_render_process_terminated(&self,_browser:Option<&mut Browser>,_status:TerminationStatus,_error_code:i32,_error_string:Option<&CefString>){
        {let d=self.state.borrow();if d.closing||!d.tabs.iter().any(|t|t.id==self.tab){return}}
        cancel(&self.state,self.tab);
        self.state.borrow_mut().site.notices.insert(self.tab,"Процесс страницы завершил работу. Нажмите F5, чтобы загрузить страницу снова.".into());
        super::super::startup::record("renderer_terminated");invalidate(&self.state,|u|{u.navigation=true;u.layout=true;});
    }
}}
wrap_jsdialog_handler! {pub struct Dialogs{state:State,tab:u64}impl JsdialogHandler{
    fn on_before_unload_dialog(&self,browser:Option<&mut Browser>,_message_text:Option<&CefString>,_is_reload:i32,callback:Option<&mut JsdialogCallback>)->i32{if let(Some(b),Some(cb))=(browser,callback){let url=b.main_frame().map(|f|CefString::from(&f.url()).to_string()).unwrap_or_default();present(&self.state,self.tab,b.clone(),origin(&url),"Покинуть страницу? Несохранённые изменения могут быть потеряны.".into(),None,Reply::Unload(cb.clone()));return 1}0}
}}

pub(super) fn popup(
    s: &State,
    parent: u64,
    popup: i32,
    url: &str,
    gesture: i32,
    client: Option<&mut Option<Client>>,
) -> i32 {
    if str_utils::has_scheme(url, "mayersttly:") || gesture == 0 || s.borrow().closing || s.borrow().tabs.len() >= 32 {
        return 1;
    }
    let Some(client) = client else { return 1 };
    let url = if url.is_empty() || url == "about:blank" {
        "about:blank".into()
    } else if let Some(u) = safe_url(url, "") {
        u
    } else {
        return 1;
    };
    let id = s.borrow().next_id;
    new_tab(
        s,
        SavedTab { group_id:None, pinned:false,
            url,
            title: "Новое окно".into(),
        },
        false,
    );
    let target={s.borrow().tabs.iter().find(|t|t.id==id).map(|t|t.data.url.clone())};
    if let Some(target)=target{media_diagnostics::watch(s,parent,id,&target);}
    s.borrow_mut().site.pending.insert((parent, popup), id);
    *client = Some(ShellClient::new(s.clone(), id));
    0
}
pub(super) fn attach(s: &State, view: &BrowserView) -> i32 {
    let Some(b) = view.browser() else { return 0 };
    let id = s.borrow().site.browsers.get(&b.identifier()).copied();
    let Some(id) = id else { return 0 };
    let window = {
        let mut d = s.borrow_mut();
        if let Some(t) = d.tabs.iter_mut().find(|t| t.id == id) {
            if t.lifecycle!=TabLifecycle::Dormant{return 0}
            t.view = Some(view.clone());
            t.lifecycle=TabLifecycle::Background;
            debug_assert!(t.lifecycle.valid(t.view.is_some(),false));
        } else {
            return 0;
        }
        sync_lifecycle(&d);
        d.site.pending.retain(|_, v| *v != id);
        d.content.clone()
    };
    if let Some(w) = window {
        w.add_child_view(Some(&mut View::from(view)));
    }
    activate(s, id);
    1
}

// Test-only local command file. No polling, endpoint or bridge in normal launches.
pub(super) fn check(s: &State) {
    if !global_switch("velocity-site-check").is_empty() {
        let mut task = SiteCheck::new(s.clone(), 0);
        post_delayed_task(ThreadId::UI, Some(&mut task), 500);
    }
}
wrap_task! {struct SiteCheck{state:State,tick:u32}impl Task{fn execute(&self){
    if self.state.borrow().window.is_none(){return}
    let root=PathBuf::from(global_switch("velocity-site-check"));let id=self.state.borrow().window_id;let path=if id==1{root}else{root.join(format!("window-{id}"))};let _=fs::create_dir_all(&path);
    let command=path.join("command.json");if let Ok(bytes)=fs::read(&command){let _=fs::remove_file(command);if let Ok(v)=serde_json::from_slice::<serde_json::Value>(&bytes){
        self.state.borrow_mut().site.discard_result = None;
        match v["action"].as_str().unwrap_or(""){
        "allow"|"deny"=>{let p=self.state.borrow().site.prompts.first().cloned();if let Some(p)=p{decide(&self.state,&p,v["action"]=="allow");}},
        "focus"=>{let w=self.state.borrow().window.clone();if let Some(w)=w{w.activate();}focus_current(&self.state);},"fullscreen"=>action(&self.state,12),"escape"=>action(&self.state,13),
        "resize"=>{let w=self.state.borrow().window.clone();if let Some(w)=w{w.set_size(Some(&Size{width:v["width"].as_i64().unwrap_or(1100)as i32,height:v["height"].as_i64().unwrap_or(800)as i32}));}},"reload"=>action(&self.state,3),
        "browser_key"=>{if global_switch("velocity-ui-check")=="1"{if let Some(h)=current(&self.state).and_then(|b|b.host()){let event=KeyEvent{type_:KeyEventType::RAWKEYDOWN,windows_key_code:v["key"].as_i64().unwrap_or(0)as i32,modifiers:v["flags"].as_u64().unwrap_or(0)as u32,..Default::default()};h.send_key_event(Some(&event));h.send_key_event(Some(&KeyEvent{type_:KeyEventType::KEYUP,..event}));}}},
        "native_key"=>{let w=self.state.borrow().window.clone();if let Some(w)=w{let key=v["key"].as_i64().unwrap_or(27)as i32;let flags=v["flags"].as_u64().unwrap_or(0)as u32;let web=w.focused_view().and_then(|v|v.as_browser_view()).is_some();if web{if let Some(h)=current(&self.state).and_then(|b|b.host()){let e=KeyEvent{type_:KeyEventType::RAWKEYDOWN,windows_key_code:key,modifiers:flags,..Default::default()};h.send_key_event(Some(&e));h.send_key_event(Some(&KeyEvent{type_:KeyEventType::KEYUP,..e}));}}else{test_key(&w,key,flags);}}},
        "native_navigate"=>{if let Some(u)=v["url"].as_str(){navigate(&self.state,u);}},
        "vault_expire"=>{if global_switch("velocity-ui-check")=="1"{vault::expire_for_check(&self.state);}},
        "vault_fields"=>{if global_switch("velocity-ui-check")=="1"{vault::fields_for_check(&self.state,v["username"].as_str().unwrap_or(""),v["password"].as_str().unwrap_or(""));}},
        "vault_import"=>{if global_switch("velocity-ui-check")=="1"{if let Some(p)=v["path"].as_str(){vault::import(&self.state,&PathBuf::from(p),v["passwords"].as_bool().unwrap_or(true));}}},
        "vault_select"=>{if global_switch("velocity-ui-check")=="1"{if let Some(i)=v["index"].as_u64(){vault::command(&self.state,6000+(i%6)as i32);}}},
        "native_action" if v["command"].as_i64() == Some(84) => {
            let enabled = diagnostics::enabled() && !self.state.borrow().private;
            let result = site_discard::execute(&self.state, &v, enabled);
            self.state.borrow_mut().site.discard_result = result;
        },
        "native_action"=>{if let Some(c)=v["command"].as_i64(){if (1..=82).contains(&c){action(&self.state,c as i32);}}},
        "new_tab"=>{if let Some(url)=v["url"].as_str().and_then(|u|safe_url(u,"")){new_tab(&self.state,SavedTab{ group_id:None, pinned:false,url,title:"Тестовая вкладка".into()},true);}},
        "select"=>{if let Some(index)=v["index"].as_u64(){let id=self.state.borrow().tabs.get(index as usize).map(|t|t.id);if let Some(id)=id{activate(&self.state,id);}}},
        "close_others"=>{let ids={let d=self.state.borrow();d.tabs.iter().filter(|t|t.id!=d.active).map(|t|t.id).collect::<Vec<_>>()};for id in ids{close_tab(&self.state,id);}},
        "close_tab"=>{let id=self.state.borrow().active;close_tab(&self.state,id);},
        "close"=>{let w=self.state.borrow().window.clone();if let Some(w)=w{w.close();}},_=>{}}self.state.borrow_mut().site.last_command=v["seq"].as_u64().unwrap_or(0);}}
    {let d=self.state.borrow();let prompts=d.site.prompts.iter().map(|p|{let p=p.borrow();serde_json::json!({"origin":p.origin,"description":p.description,"tab":p.tab})}).collect::<Vec<_>>();let native=d.window.as_ref().map(|w|{let c=w.client_area_bounds_in_screen();let z=w.size();let b=d.tabs.iter().find(|t|t.id==d.active).and_then(|t|t.view.as_ref()).map(|v|{let r=v.bounds();{let offset=d.content.as_ref().map(|p|p.bounds()).unwrap_or_default();let outer=d.workspace.as_ref().map(|p|p.bounds()).unwrap_or_default();vec![r.x+offset.x+outer.x,r.y+offset.y+outer.y,r.width,r.height]}});serde_json::json!({"fullscreen":w.is_fullscreen()!=0,"active":w.is_active()!=0,"drawn":d.content.as_ref().map(|p|p.is_drawn()!=0),"window_size":[z.width,z.height],"client":[c.width,c.height],"browser_bounds":b,"toolbar_visible":d.bars.get(1).map(|v|v.is_visible()!=0)})});let mut report=serde_json::json!({"vault":if global_switch("velocity-ui-check")=="1"{vault::diagnostic(&d)}else{serde_json::Value::Null},"private":d.private,"window_id":d.window_id,"context_cache_path":d.context.as_ref().map(|c|CefString::from(&c.cache_path()).to_string()),"privacy":{"rules":d.privacy.rules,"busy":d.privacy.busy,"status":d.privacy.status,"dialog":d.privacy.dialog.is_some()},"ui":if global_switch("velocity-ui-check")=="1"{ui_report(&d)}else{serde_json::Value::Null},"last_command":d.site.last_command,"last_accelerator":d.site.last_accelerator,"switch_epoch_ms":d.last_switch_epoch_ms,"resident_views":d.tabs.iter().filter(|t|t.view.is_some()).count(),"native":native,"tabs":snapshot(&d).tabs,"active":d.active,"prompts":prompts,"notices":d.site.notices,"closing":d.closing});
    if diagnostics::enabled() && !d.private {
        site_discard::publish(&mut report, d.site.discard_result.as_ref());
        let (sessions, pending) = media::sizes(&d.media);
        let mut counts = diagnostics::snapshot().into_iter().collect::<std::collections::BTreeMap<_,_>>();
        counts.extend(diagnostics::LIFECYCLE_KEYS.into_iter().zip(lifecycle_counts(&d)));
        counts.insert("governor_recent_tabs_len",d.governor.recent_tabs.active_count() as u64);
        counts.insert("media_sessions_count", sessions as u64);
        counts.insert("media_pending_count", pending as u64);
        report["diagnostics"] = serde_json::json!(counts);
        d.probe.publish(&mut report["diagnostics"],media_diagnostics::gpu(&d));
        zapret::publish(&mut report["diagnostics"], &d.appearance.zapret_strategy);
        proxy_ui::active().publish(&mut report["diagnostics"],&d.appearance.proxy);
        d.updates.publish(&mut report["diagnostics"], &d.appearance);
        diagnostics::isolation(&mut report["diagnostics"],isolation_ui::active(),d.appearance.disable_site_isolation,isolation_ui::confirmed());
        diagnostics::engine(&mut report["diagnostics"],d.profile_settings);
        report["diagnostics"]["search_engine_active"]=d.engine.clone().into();
        let theme=&d.appearance.theme;
        diagnostics::publish_theme(&mut report["diagnostics"],theme::NAMES[theme.index()],&theme.accent,theme.pixel());
        diagnostics::publish_groups(&mut report["diagnostics"], d.groups.groups.len(), d.groups.active.as_deref());
        report["diagnostics"]["battery_percent"] = serde_json::json!(diagnostics::battery_percent());
        report["discard_warnings"] = serde_json::json!(d.tabs.iter().filter_map(|t|{
            let warnings=scroll::discard_warnings_for(t);
            (!warnings.is_empty()).then(||(t.id,warnings.iter().map(|w|format!("{w:?}")).collect::<Vec<_>>()))
        }).collect::<Vec<_>>());
        let auto = d.auto_discard_report;
        report["auto_discard_report"] = serde_json::json!({
            "attempted": auto.attempted, "completed": auto.completed,
            "blocked": auto.blocked, "needs_confirm": auto.needs_confirm,
            "stale": auto.stale, "other_errors": auto.other_errors,
            "skipped_rate_limit": auto.skipped_rate_limit
        });
        report["governor_report"] = serde_json::json!({
            "pressure": format!("{:?}",d.resources.latest_pressure()),
            "partial": d.resources.latest().map(|sample|sample.partial),
            "total_private_bytes": d.resources.latest().map(|sample|sample.total_private_bytes),
            "renderer_count": d.resources.latest().map(|sample|sample.renderer_count),
            "timestamp_ms": d.resources.latest().map(|sample|sample.timestamp_ms),
            "actions": d.governor.actions_planned.iter().map(|a|format!("{a:?}")).collect::<Vec<_>>()
        });
    }
    let tmp=path.join("state.tmp");let _=fs::write(&tmp,serde_json::to_vec_pretty(&report).unwrap());let _=fs::rename(tmp,path.join("state.json"));}
    if self.tick < (if diagnostics::enabled(){7200}else{1200}){let mut task=SiteCheck::new(self.state.clone(),self.tick+1);post_delayed_task(ThreadId::UI,Some(&mut task),500);}else{let w=self.state.borrow().window.clone();if let Some(w)=w{w.close();}}
}}}

// Some CEF builds deliver the Views callback before the client's OnAfterCreated.
// Retain the real popup view and attach after the current CEF callback returns.
pub(super) fn queue_popup(s: &State, view: &BrowserView) -> i32 {
    let mut task = AttachPopup::new(s.clone(), view.clone(), 20);
    post_task(ThreadId::UI, Some(&mut task));
    1
}
wrap_task! {struct AttachPopup{state:State,view:BrowserView,remaining:u32}impl Task{fn execute(&self){if attach(&self.state,&self.view)!=0{return}if self.remaining>0{let mut next=AttachPopup::new(self.state.clone(),self.view.clone(),self.remaining-1);post_delayed_task(ThreadId::UI,Some(&mut next),10);}else if let Some(b)=self.view.browser(){if let Some(h)=b.host(){h.close_browser(1);}}}}}

fn ui_view(v:&View)->serde_json::Value {let z=v.bounds();let mut x=z.x;let mut y=z.y;let mut parent=v.parent_view();while let Some(p)=parent{let next=p.parent_view();if next.is_none(){break}let r=p.bounds();x+=r.x;y+=r.y;parent=next;}serde_json::json!({"id":v.id(),"rect":[x,y,z.width,z.height],"drawn":v.is_drawn()!=0,"focus":v.has_focus()!=0})}
fn ui_report(d:&Shell)->serde_json::Value {
    let active_settings=d.tabs.iter().any(|t|t.id==d.active&&t.data.url==design::SETTINGS_URL);
    let settings_buttons=d.settings_ui.nav.iter().chain(d.settings_ui.controls.iter()).map(|b|{let mut v=ui_view(&View::from(b));v["text"]=serde_json::json!(CefString::from(&b.text()).to_string());v}).collect::<Vec<_>>();
    let tabs=d.tabs.iter().map(|t|serde_json::json!({"id":t.id,"button":ui_view(&View::from(&t.button)),"close":ui_view(&View::from(&t.close)),"title":t.data.title})).collect::<Vec<_>>();
    serde_json::json!({"menu_open":d.menu_open.get(),"settings_open":active_settings,"settings_section":d.settings_ui.section,"settings_buttons":settings_buttons,"settings_panel":d.settings_ui.panel.as_ref().map(|p|ui_view(&View::from(p))),"tabs":tabs,"appearance":d.appearance,"engine":d.engine,"focused":d.window.as_ref().and_then(|w|w.focused_view()).map(|v|ui_view(&v)),"device_scale_factor":d.window.as_ref().and_then(|w|w.display()).map(|d|d.device_scale_factor()),"library":library::diagnostic(&d.library)})
}

pub(super) fn revoke(s:&State,o:&str){let prompts=s.borrow().site.prompts.iter().filter(|p|{let p=p.borrow();p.origin==o&&!matches!(p.reply,Some(Reply::Unload(_)))}).cloned().collect::<Vec<_>>();for p in prompts{decide(s,&p,false);}}

// Test-only adapter: target this broker's window, never inject global desktop input.
#[cfg(windows)]
fn test_key(window:&Window,key:i32,flags:u32){use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*,WindowsAndMessaging::*};unsafe{let root=window.window_handle().0 as *mut std::ffi::c_void;let target=root;let mut pid=0;GetWindowThreadProcessId(target,&mut pid);if target.is_null()||pid!=std::process::id(){return}let mut old=[0u8;256];if GetKeyboardState(old.as_mut_ptr())==0{return}struct Restore([u8;256]);impl Drop for Restore{fn drop(&mut self){unsafe{SetKeyboardState(self.0.as_ptr());}}}let _restore=Restore(old);let mut state=old;for(generic,left,bit)in[(VK_SHIFT,VK_LSHIFT,2),(VK_CONTROL,VK_LCONTROL,4),(VK_MENU,VK_LMENU,8)]{let value=if flags&bit!=0{0x80}else{0};state[generic as usize]=value;state[left as usize]=value;}SetKeyboardState(state.as_ptr());let scan=MapVirtualKeyW(key as u32,MAPVK_VK_TO_VSC);let param=(1u32|(scan<<16))as isize;SendMessageW(target,if flags&8!=0{WM_SYSKEYDOWN}else{WM_KEYDOWN},key as usize,param);if flags&(4|8)==0&&(48..=57).contains(&key){SendMessageW(target,WM_CHAR,key as usize,param);}SendMessageW(target,if flags&8!=0{WM_SYSKEYUP}else{WM_KEYUP},key as usize,param|((3u32<<30)as isize));}}
#[cfg(not(windows))]fn test_key(window:&Window,key:i32,flags:u32){window.send_key_press(key,flags);}
