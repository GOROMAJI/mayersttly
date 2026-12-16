//! Isolated off-the-record windows and native cookie/cache controls.
use super::*;
use std::collections::BTreeMap;
thread_local! {static WINDOWS:RefCell<Vec<Weak<RefCell<Shell>>>>=const{RefCell::new(Vec::new())};static NEXT:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};}
pub(super) fn next_id() -> u64 {
    NEXT.with(|n| {
        let v = n.get() + 1;
        n.set(v);
        v
    })
}
pub(super) fn register(s: &State) {
    WINDOWS.with(|w| w.borrow_mut().push(Shared::downgrade(s)));
}
pub(super) fn destroyed(s: &State) {
    let id = s.borrow().window_id;
    let empty = WINDOWS.with(|w| {
        w.borrow_mut().retain(|v| {
            v.upgrade()
                .map(|s| s.borrow().window_id != id && s.borrow().window.is_some())
                .unwrap_or(false)
        });
        w.borrow().is_empty()
    });
    if empty {
        quit_message_loop();
    }
}
pub(super) fn home() -> String {
    url::Url::from_file_path(
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("assets/private.html"),
    )
    .unwrap()
    .to_string()
}
pub(super) fn open_private(s: &State) {
    let (profile, prefs, engine) = {
        let d = s.borrow();
        (d.profile.clone(), d.appearance.clone(), d.engine.clone())
    };
    let home = home();
    let initial = vec![SavedTab { group_id:None, pinned:false,
        url: home.clone(),
        title: "Приватная вкладка".into(),
    }];
    open_window(profile, prefs, engine, home, initial, 0, true, Default::default());
}
#[derive(Default)]
pub(super) struct Privacy {
    pub rules: BTreeMap<String, u32>,
    pub status: String,
    pub busy: bool,
    pub dialog: Option<Window>,
    operation: i32,
}
pub(super) fn read(profile: &std::path::Path, private: bool) -> Privacy {
    let mut p = Privacy::default();
    if !private {
        p.rules = fs::metadata(profile.join("site-rules.json"))
            .ok()
            .filter(|m| m.len() < 256 * 1024)
            .and_then(|_| fs::read(profile.join("site-rules.json")).ok())
            .and_then(|b| serde_json::from_slice::<BTreeMap<String, u32>>(&b).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|(o, m)| origin(o).as_ref() == Some(o) && *m & !SUPPORTED == 0)
            .take(1000)
            .collect();
    }
    p
}
const SUPPORTED: u32 = (1 << 2) | (1 << 8) | (1 << 12) | (1 << 15);
fn origin(u: &str) -> Option<String> {
    let u = url::Url::parse(u).ok()?;
    (matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
        .then(|| u.origin().ascii_serialization())
}
pub(super) fn denied(s: &State, url: &str, mask: u32) -> bool {
    origin(url)
        .and_then(|o| s.borrow().privacy.rules.get(&o).copied())
        .map(|m| m & mask != 0)
        .unwrap_or(false)
}
pub(super) fn capture_origin(s: &State) {
    let o = {
        let d = s.borrow();
        d.tabs
            .iter()
            .find(|t| t.id == d.active)
            .and_then(|t| origin(&t.data.url))
    };
    if let Some(o) = o {
        s.borrow_mut().settings_ui.site_origin = o;
    }
}
fn apply_rule(ctx: &RequestContext, o: &str, mask: u32) {
    let u = CefString::from(o);
    for (bit, t) in [
        (1 << 2, ContentSettingTypes::MEDIASTREAM_CAMERA),
        (1 << 12, ContentSettingTypes::MEDIASTREAM_MIC),
        (1 << 8, ContentSettingTypes::GEOLOCATION),
        (1 << 15, ContentSettingTypes::NOTIFICATIONS),
    ] {
        ctx.set_content_setting(
            Some(&u),
            None,
            t,
            if mask & bit != 0 {
                ContentSettingValues::BLOCK
            } else {
                ContentSettingValues::ASK
            },
        );
    }
}
pub(super) fn apply(s: &State) {
    let d = s.borrow();
    if let Some(ctx) = &d.context {
        for (o, m) in &d.privacy.rules {
            apply_rule(ctx, o, *m);
        }
    }
}
fn toggle(s: &State, c: i32) {
    let o = s.borrow().settings_ui.site_origin.clone();
    if origin(&o).is_none() {
        return;
    }
    let bit = match c {
        59 => 1 << 2,
        60 => 1 << 12,
        61 => 1 << 8,
        _ => 1 << 15,
    };
    let (mask, ctx) = {
        let mut d = s.borrow_mut();
        let old = d.privacy.rules.get(&o).copied().unwrap_or(0);
        let new = if c == 63 { 0 } else { old ^ bit };
        if new == 0 {
            d.privacy.rules.remove(&o);
        } else if d.privacy.rules.len() < 1000 || d.privacy.rules.contains_key(&o) {
            d.privacy.rules.insert(o.clone(), new);
        } else {
            d.privacy.status = "Достигнут лимит правил сайтов".into();
            return;
        }
        if !d.private {
            let result = serde_json::to_vec_pretty(&d.privacy.rules)
                .map_err(|e| e.to_string())
                .and_then(|b| {
                    fs::write(d.profile.join("site-rules.json.tmp"), b).map_err(|e| e.to_string())
                })
                .and_then(|_| {
                    fs::rename(
                        d.profile.join("site-rules.json.tmp"),
                        d.profile.join("site-rules.json"),
                    )
                    .map_err(|e| e.to_string())
                });
            if let Err(e) = result {
                d.privacy.status = format!("Правило не изменено: ошибка сохранения ({e})");
                if old == 0 {
                    d.privacy.rules.remove(&o);
                } else {
                    d.privacy.rules.insert(o.clone(), old);
                }
                drop(d);
                design::settings_section(s, 6);
                return;
            }
        }
        d.privacy.status = "Правило изменено. Перезагрузите страницу сайта.".into();
        (new, d.context.clone())
    };
    site::revoke(s, &o);
    if let Some(ctx) = ctx {
        apply_rule(&ctx, &o, mask);
    }
    design::settings_section(s, 6);
}
pub(super) fn settings(
    s: &State,
    body: &Panel,
    controls: &mut Vec<LabelButton>,
    labels: &mut Vec<(LabelButton, bool)>,
) {
    let (o, mask, status, private, busy) = {
        let d = s.borrow();
        let o = d.settings_ui.site_origin.clone();
        let mask = d.privacy.rules.get(&o).copied().unwrap_or(0);
        (o, mask, d.privacy.status.clone(), d.private, d.privacy.busy)
    };
    design::settings_label(
        s,
        body,
        if o.is_empty() {
            "Откройте сайт и выберите «Данные этого сайта» в меню"
        } else {
            &o
        },
        false,
        labels,
    );
    for row in [
        [(59, 1 << 2, "Камера"), (60, 1 << 12, "Микрофон")],
        [(61, 1 << 8, "Геолокация"), (62, 1 << 15, "Уведомления")],
    ] {
        let items = row.map(|(c, bit, name)| {
            (
                c,
                format!(
                    "{name}: {}",
                    if mask & bit != 0 {
                        "запрет"
                    } else {
                        "спрашивать"
                    }
                ),
            )
        });
        design::settings_actions(
            s,
            body,
            &[(items[0].0, &items[0].1), (items[1].0, &items[1].1)],
            controls,
        );
    }
    design::settings_actions(s, body, &[(63, "Сбросить правила сайта")], controls);
    design::settings_actions(
        s,
        body,
        &[(55, "Очистить все cookies…"), (56, "Очистить HTTP-кеш…")],
        controls,
    );
    design::settings_label(
        s,
        body,
        if status.is_empty() {
            if private {
                "Очистка действует только в этом приватном окне"
            } else {
                "Cookies и кеш всех сайтов. LocalStorage / IndexedDB сохраняются."
            }
        } else {
            &status
        },
        false,
        labels,
    );
    for b in controls.iter() {
        b.set_enabled((!busy && (!(59..=63).contains(&b.id()) || !o.is_empty())).into());
    }
}
pub(super) fn command(s: &State, c: i32) {
    match c {
        54 => {
            capture_origin(s);
            design::show(s);
            design::settings_section(s, 6)
        }
        55 | 56 => confirm(s, c),
        57 => answer(s, true),
        58 => answer(s, false),
        59..=63 => toggle(s, c),
        _ => {}
    }
}
fn confirm(s: &State, op: i32) {
    if s.borrow().privacy.busy {
        return;
    }
    if let Some(w) = s.borrow().privacy.dialog.clone() {
        w.activate();
        return;
    }
    s.borrow_mut().privacy.operation = op;
    let mut d = ClearData::new(s.clone());
    window_create_top_level(Some(&mut d));
}
pub(super) fn close_dialog(s: &State) {
    let w = s.borrow_mut().privacy.dialog.take();
    if let Some(w) = w {
        w.close();
    }
}
fn answer(s: &State, yes: bool) {
    if s.borrow().privacy.dialog.is_none() {
        return;
    }
    let op = s.borrow().privacy.operation;
    close_dialog(s);
    if !yes || s.borrow().privacy.busy {
        return;
    }
    let ctx = s.borrow().context.clone();
    let Some(ctx) = ctx else { return };
    {
        let mut d = s.borrow_mut();
        d.privacy.busy = true;
        d.privacy.status = "Очистка выполняется…".into();
    }
    design::settings_section(s, 6);
    let weak = Shared::downgrade(s);
    if op == 55 {
        if let Some(manager) = ctx.cookie_manager(None) {
            let mut cb = CookiesDone::new(weak.clone());
            if manager.delete_cookies(None, None, Some(&mut cb)) != 0 {
                return;
            }
        }
        complete(weak, "Не удалось начать очистку cookies".into());
    } else {
        let mut cb = CacheDone::new(weak);
        ctx.clear_http_cache(Some(&mut cb));
    }
}
fn complete(s: Weak<RefCell<Shell>>, text: String) {
    let mut t = ClearResult::new(s, text);
    post_task(ThreadId::UI, Some(&mut t));
}
wrap_task! {struct ClearResult{state:Weak<RefCell<Shell>>,text:String}impl Task{fn execute(&self){if let Some(s)=self.state.upgrade(){if s.borrow().window.is_none(){return}{let mut d=s.borrow_mut();d.privacy.busy=false;d.privacy.status=self.text.clone();}if s.borrow().settings_ui.section==6{design::settings_section(&s,6);}}}}}
wrap_delete_cookies_callback! {struct CookiesDone{state:Weak<RefCell<Shell>>}impl DeleteCookiesCallback{fn on_complete(&self,num_deleted:i32){complete(self.state.clone(),format!("Cookies удалены: {num_deleted}. Сайты могут выйти из аккаунтов."));}}}
wrap_completion_callback! {struct CacheDone{state:Weak<RefCell<Shell>>}impl CompletionCallback{fn on_complete(&self){complete(self.state.clone(),"HTTP-кеш очищен. Открытые страницы могут заполнить его снова.".into());}}}
wrap_window_delegate! {struct ClearData{state:State}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:560,height:230}}}impl PanelDelegate{}impl WindowDelegate{fn parent_window(&self,_w:Option<&mut Window>,is_menu:Option<&mut i32>,can_activate:Option<&mut i32>)->Option<Window>{if let Some(v)=is_menu{*v=0}if let Some(v)=can_activate{*v=1}self.state.borrow().window.clone()}fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}fn can_close(&self,_w:Option<&mut Window>)->i32{1}fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}fn on_window_created(&self,window:Option<&mut Window>){let Some(w)=window else{return};design::window_icon(w);design::window_frame(w,&self.state.borrow().appearance);self.state.borrow_mut().privacy.dialog=Some(w.clone());let cookies=self.state.borrow().privacy.operation==55;w.set_title(Some(&CefString::from(if cookies{"Удалить cookies всех сайтов?"}else{"Очистить HTTP-кеш всех сайтов?"})));w.set_to_box_layout(Some(&box_settings(false)));let mut controls=vec![];let mut labels=vec![];let panel=make_bar(0);panel.set_to_box_layout(Some(&box_settings(false)));w.add_child_view(Some(&mut View::from(&panel)));if let Some(l)=w.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&panel)),1);}design::settings_label(&self.state,&panel,if cookies{"Это приведёт к выходу из аккаунтов сайтов."}else{"Следующая загрузка страниц может занять больше времени."},false,&mut labels);design::settings_label(&self.state,&panel,"История, закладки, localStorage и файлы сохранятся.",false,&mut labels);design::settings_actions(&self.state,&panel,&[(58,"Отмена"),(57,"Очистить")],&mut controls);design::paint(&View::from(&panel),&self.state.borrow().appearance);w.set_background_color(design::colors(&self.state.borrow().appearance).0);w.set_accelerator(58,27,0,0,0,1);w.show();if let Some(b)=controls.first(){b.request_focus();}}fn on_accelerator(&self,_w:Option<&mut Window>,id:i32)->i32{if id==58{answer(&self.state,false);1}else{0}}fn on_window_destroyed(&self,w:Option<&mut Window>){let same=if let (Some(old),Some(w))=(self.state.borrow().privacy.dialog.clone(),w){old.is_same(Some(&mut View::from(&*w)))!=0}else{false};if same{self.state.borrow_mut().privacy.dialog=None;}}}}
