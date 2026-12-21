//! Native appearance preferences. No web-to-native control bridge.
use super::*;

use super::icon_state::{AppliedIcon, IconId as I, IconKey, Slot};
thread_local! { static ICONS:RefCell<std::collections::HashMap<IconKey,Image>>=RefCell::new(std::collections::HashMap::new()); }
fn icon_image(key:IconKey)->Option<Image>{
    ICONS.with(|cache|{
        if let Some(image)=cache.borrow().get(&key){return Some(image.clone())}
        let image=image_create()?;
        let assets=std::env::current_exe().ok()?.parent()?.join("assets/ui");
        for scale in [1,2]{
            let path=assets.join(format!("{}-{}-{scale}.png",key.icon.stem(),key.tone.stem()));
            let bytes=fs::read(path).ok()?;
            if image.add_png(scale as f32,Some(&bytes))==0{return None}
        }
        cache.borrow_mut().insert(key,image.clone());Some(image)
    })
}
fn icon(s:&Shell,slot:Slot,b:&LabelButton,name:I,selected:bool,text:bool){
    bind(&s.icon_cache,s.appearance.theme.light(),slot,b,name,selected,text);
}
pub(super) fn bind(cache:&icon_state::IconCache,light:bool,slot:Slot,b:&LabelButton,name:I,selected:bool,text:bool){
    let old=cache.get(slot);
    let desired=AppliedIcon::new(name,light,selected,b.is_enabled()==0,cache.theme_generation.get());
    // Only the two toolbar fallback labels can change independently of their icon.
    let dirty_text=!text && (old.is_none() || (matches!(slot,Slot::Toolbar(2|6))
        && CefString::from(&b.text()).as_slice().is_some_and(|t| !t.is_empty())));
    if dirty_text {
        diagnostics::hit::cef_set_text_count();
        b.set_text(Some(&CefString::from("")));
    }
    if old.is_some_and(|a| !a.needs_apply(desired)){return}
    let mut complete=true;
    for (state,key) in [(ButtonState::NORMAL,desired.normal),(ButtonState::HOVERED,desired.hovered),
                        (ButtonState::PRESSED,desired.pressed),(ButtonState::DISABLED,desired.disabled_image)]{
        if let Some(mut image)=icon_image(key){
            diagnostics::hit::cef_set_image_count();
            b.set_image(state,Some(&mut image));
        }else{complete=false;}
    }

    if complete {cache.commit(slot,desired);} else {cache.forget(slot);}
}
pub(super) fn control_icons(s:&Shell){
    for (i,b) in s.controls.iter().enumerate(){
        let (name,title)=match b.id(){1=>(I::Back,"Назад"),2=>(I::Forward,"Вперёд"),3=>if current_no_borrow(s).map(|b|b.is_loading()!=0).unwrap_or(false){(I::Close,"Остановить загрузку")}else{(I::Refresh,"Обновить")},4=>(I::Home,"Новая вкладка"),6=>(I::Plus,"Добавить вкладку"),11=>(I::Back,"Предыдущая вкладка"),10=>(I::Forward,"Следующая вкладка"),20=>(I::History,"История"),21=>(I::Bookmark,"Закладки"),22=>(I::Download,"Загрузки"),23=>(I::Star,"Добавить в закладки"),27=>(I::Settings,"Настройки · Ctrl+,"),37=>(I::Menu,"Меню браузера"),_=>continue};
        icon(s,Slot::Toolbar(i),b,name,b.id()==23&&library::bookmarked(s),false);
        b.set_tooltip_text(Some(&CefString::from(title)));
    }
    for tab in &s.tabs{icon(s,Slot::TabClose(tab.id),&tab.close,I::Close,false,false);let label=CefString::from(format!("Закрыть вкладку {}",tab.data.title).as_str());tab.close.set_accessible_name(Some(&label));tab.close.set_tooltip_text(Some(&label));}
}
// Documented DWM attributes: unsupported Windows versions keep the ordinary frame.
pub(super) fn window_frame(w:&Window,p:&Preferences){
    #[cfg(target_os="windows")]
    unsafe{
        #[link(name="dwmapi")]
        unsafe extern "system"{fn DwmSetWindowAttribute(hwnd:*mut std::ffi::c_void,attribute:u32,value:*const std::ffi::c_void,size:u32)->i32;}
        let hwnd=w.window_handle().0.cast();
        let color=|argb:u32|((argb&255)<<16)|(argb&0xff00)|((argb>>16)&255);
        for (attr,value) in [(20,(!p.theme.light())as u32),(33,if p.theme.radius()==0{1}else if p.theme.radius()<=4{3}else{2}),(34,color(p.theme.border(false))),(35,color(colors(p).0)),(36,color(colors(p).1))]{
            let _=DwmSetWindowAttribute(hwnd,attr,(&value as *const u32).cast(),4);
        }
    }
}
pub(super) use super::lite_home::{Preferences, read, home};

pub(super) fn toggle_lite(s: &State) {
    {
        let mut d = s.borrow_mut();
        if d.private { return; }
        let profile = d.profile.clone();
        if let Err(e) = lite_home::toggle(&profile, &mut d.appearance) {
            d.error = Some(format!("Не удалось сохранить оформление: {e}"));
            return;
        }
        // Keep mounted views and closed-tab records intact.
        d.home = home(&d.appearance, &d.engine);
        diagnostics::lite_home(d.appearance.lite_home);
        diagnostics::hit::lite_home_toggle_count();
    }
    invalidate(s, |u| u.theme = true);
}
pub(super) fn colors(p:&Preferences)->(u32,u32,u32,u32){p.theme.colors()}
pub(super) fn button(b:&LabelButton,p:&Preferences,active:bool){
 let t=&p.theme;
 let(bg,fg,surface,_)=t.colors();
 b.set_font_list(Some(&CefString::from(t.font())));
 b.set_background_color(if active{surface}else{bg});
 b.set_ink_drop_enabled((!t.pixel()).into());
 b.set_text_color(ButtonState::NORMAL,if active{t.ink()}else{fg});
 b.set_text_color(ButtonState::HOVERED,if active{fg}else{t.ink()});
 b.set_text_color(ButtonState::PRESSED,t.ink());
 b.set_text_color(ButtonState::DISABLED,t.muted());
}
pub(super) fn tab(b:&LabelButton,p:&Preferences,active:bool){
 button(b,p,active);
 let t=&p.theme;
 // Views has no clip path for LabelButton. Use the requested curvature for horizontal text clearance.
 let pad=i32::from(t.tab_radius(28))/2;
 b.set_insets(Some(&Insets{left:pad,right:pad,top:0,bottom:0}));
 if let Some(v)=b.parent_view(){
   let n=i32::from(t.tab_border_width);
   v.set_background_color(t.border(true));
   v.set_insets(Some(&Insets{left:n,right:n,top:n,bottom:n}));
 }
 if active{
 let (fill,text)=t.active();
 b.set_background_color(fill);
 for state in [ButtonState::NORMAL,ButtonState::HOVERED,ButtonState::PRESSED]{b.set_text_color(state,text);}
 }
}
// Keep the border separate from the layout margins and child spacing.
pub(super) fn inner(frame:&Panel)->Panel{
 let child=panel_create(None).unwrap();
 frame.set_to_fill_layout();
 frame.add_child_view(Some(&mut View::from(&child)));
 child
}
pub(super) fn panel(v:&View,p:&Preferences){
 let t=&p.theme;
 let n=i32::from(t.panel_border_width);
 v.set_background_color(if n>0{t.border(false)}else{t.colors().0});
 v.set_insets(Some(&Insets{left:n,right:n,top:n,bottom:n}));
}
pub(super) fn apply(s:&Shell){let(bg,fg,surface,accent)=colors(&s.appearance);if s.applied_theme.borrow().as_ref()!=Some(&s.appearance.theme){s.icon_cache.bump_theme();*s.applied_theme.borrow_mut()=Some(s.appearance.theme.clone());if let Some(w)=&s.window{for(id,color)in [(ColorId::COLOR_PRIMARY_BACKGROUND,bg),(ColorId::COLOR_WINDOW_BACKGROUND,bg),(ColorId::COLOR_DIALOG_BACKGROUND,bg),(ColorId::COLOR_PRIMARY_FOREGROUND,fg),(ColorId::COLOR_TEXTFIELD_BACKGROUND,surface),(ColorId::COLOR_TEXTFIELD_FOREGROUND,fg),(ColorId::COLOR_FOCUSABLE_BORDER_FOCUSED,accent)]{w.set_theme_color(id.get_raw(),color);}w.theme_changed();window_frame(w,&s.appearance);}}if let Some(w)=&s.window{w.set_background_color(bg);}for bar in &s.bars{
 spacing(bar,&s.appearance);
 bar.set_background_color(bg);
}if let Some(rail)=&s.rail{paint(&View::from(rail),&s.appearance);}for b in &s.controls{button(b,&s.appearance,false);}for t in &s.tabs{tab(&t.button,&s.appearance,t.id==s.active);button(&t.close,&s.appearance,t.id==s.active);t.button.set_tooltip_text(Some(&CefString::from(t.data.title.as_str())));}if let Some(a)=&s.address{a.set_font_list(Some(&CefString::from(s.appearance.theme.font())));a.set_background_color(surface);a.apply_text_color(fg,None);}if let Some(n)=&s.notice{button(n,&s.appearance,true);}apply_settings(s); }
pub(super) fn changed(s: &State) {
    let loads = {
        let mut d = s.borrow_mut();
        let old = d.home.clone();
        let new = if d.private { privacy::home() } else { home(&d.appearance, &d.engine) };
        let other_old = lite_home::variant(&old, !d.appearance.lite_home);
        let other_new = lite_home::variant(&new, !d.appearance.lite_home);
        d.home = new.clone();
        // Keep both kinds of already-open home tabs in their original mode.
        let update = |url: &mut String| {
            if *url == old { url.clone_from(&new); true }
            else if *url == other_old { url.clone_from(&other_new); true }
            else { false }
        };
        let mut loads = vec![];
        for t in &mut d.tabs {
            if update(&mut t.data.url) {
                if let Some(v) = t.view.clone() { loads.push((v, t.data.url.clone())); }
            }
        }
        for t in &mut d.closed { update(&mut t.url); }
        if !d.private {
            if let Err(e) = lite_home::save(&d.profile, &d.appearance) {
                d.error = Some(format!("Не удалось сохранить оформление: {e}"));
            }
        }
        loads
    };
    for (v,u) in loads {
        if let Some(f) = v.browser().and_then(|b| b.main_frame()) {
            f.load_url(Some(&CefString::from(u.as_str())));
        }
    }
    invalidate(s, |u| u.theme = true);
    library::update(s);
    dirty(s);
}
pub(super) fn confirm_history(s:&State){if let Some(w)=s.borrow().clear_window.clone(){w.activate();return}let mut d=ClearWindow::new(s.clone());window_create_top_level(Some(&mut d));}
pub(super) fn clear_answer(s:&State,yes:bool){if yes{let mut d=s.borrow_mut();let changed=!d.library.data.history.is_empty();d.library.data.history.clear();drop(d);if changed{mark(s, |f| f.history=true);}library::update(s);}let w=s.borrow().clear_window.clone();if let Some(w)=w{w.close();}}
wrap_window_delegate!{struct ClearWindow{state:State}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:480,height:210}}}impl PanelDelegate{}impl WindowDelegate{
fn parent_window(&self,_w:Option<&mut Window>,is_menu:Option<&mut i32>,can_activate:Option<&mut i32>)->Option<Window>{if let Some(v)=is_menu{*v=0}if let Some(v)=can_activate{*v=1}self.state.borrow().window.clone()}fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}
fn can_close(&self,_w:Option<&mut Window>)->i32{1}
fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
fn on_window_created(&self,window:Option<&mut Window>){let Some(w)=window else{return};window_icon(w);window_frame(w,&self.state.borrow().appearance);self.state.borrow_mut().clear_window=Some(w.clone());w.set_title(Some(&CefString::from("Очистить всю историю? — Mayersttly")));w.set_background_color(colors(&self.state.borrow().appearance).0);w.set_to_box_layout(Some(&box_settings(false)));for text in ["Удалённые посещения нельзя восстановить.","Пароли, закладки и файлы останутся."]{let mut d=Control::new(self.state.clone(),0);let b=label_button_create(Some(&mut d),Some(&CefString::from(text))).unwrap();button(&b,&self.state.borrow().appearance,false);b.set_enabled(0);w.add_child_view(Some(&mut View::from(&b)));}let row=make_bar(48);let mut cancel=None;for(c,t)in [(35,"Отмена"),(34,"Очистить всю историю")]{let mut d=Control::new(self.state.clone(),c);let b=label_button_create(Some(&mut d),Some(&CefString::from(t))).unwrap();button(&b,&self.state.borrow().appearance,c==34);row.add_child_view(Some(&mut View::from(&b)));if c==35{cancel=Some(b);}}w.add_child_view(Some(&mut View::from(&row)));w.set_accelerator(35,27,0,0,0,1);w.show();if let Some(b)=cancel{b.request_focus();}}
fn on_accelerator(&self,_w:Option<&mut Window>,id:i32)->i32{if id==35{clear_answer(&self.state,false);1}else{0}}
fn on_window_destroyed(&self,_w:Option<&mut Window>){self.state.borrow_mut().clear_window=None;}
}}
pub(super) const SETTINGS_URL: &str = "mayersttly://settings";
#[derive(Default,Clone)]
pub(super) struct SettingsUi {
    pub panel: Option<Panel>,
    pub body: Option<Panel>,
    pub section: usize,
    pub nav: Vec<LabelButton>,
    pub controls: Vec<LabelButton>,
    pub site_origin: String,
    pub labels: Vec<(LabelButton, bool)>,
}
pub(super) fn spacing(bar:&Panel,p:&Preferences){
 let d=p.theme.density;
 let (x,y)=(d.pad(8),d.pad(5));
 bar.set_insets(Some(&Insets{top:y,bottom:y,left:x,right:x}));
}
pub(super) fn paint(view: &View, prefs: &Preferences) {
    if view.as_browser_view().is_some() { return; }
    view.set_background_color(colors(prefs).0);
    if let Some(panel) = view.as_panel() {
        if panel.id()==7699{spacing(&panel,prefs);}
        if panel.id()==7698{let n=prefs.theme.density.pad(24);panel.set_insets(Some(&Insets{left:n,right:n,top:n,bottom:n}));}
        for i in 0..panel.child_view_count() {
            if let Some(child) = panel.child_view_at(i as i32) { paint(&child, prefs); }
        }
    } else if let Some(scroll) = view.as_scroll_view() {
        if let Some(child) = scroll.content_view() { paint(&child, prefs); }
    } else if let Some(button_) = view.as_button().and_then(|b| b.as_label_button()) {
        button(&button_, prefs, false);
    } else if let Some(field) = view.as_textfield() {
        field.set_font_list(Some(&CefString::from(prefs.theme.font())));field.apply_text_color(colors(prefs).1, None);
    }
}
pub(super) fn apply_settings(s: &Shell) {
    let ui=&s.settings_ui;
    if let Some(panel)=&ui.panel { paint(&View::from(panel), &s.appearance);self::panel(&View::from(panel),&s.appearance); }
    for (i,b) in ui.nav.iter().enumerate(){button(b,&s.appearance,i==ui.section);icon(s,Slot::Nav(i),b,[I::Palette,I::Tab,I::Search,I::Data,I::Download,I::Info,I::Shield,I::Key,I::Data,I::Settings][i],i==ui.section,true);let text=CefString::from(&b.text()).to_string();b.set_accessible_name(Some(&CefString::from(format!("{text}{}",if i==ui.section{" · выбрано"}else{""}).as_str())));}
    for (i,b) in ui.controls.iter().enumerate() {
        let selected=match b.id(){28=>s.appearance.theme.index()==0,29=>s.appearance.theme.index()==1,52=>s.appearance.mascots==0,46..=48=>s.appearance.mascots==(b.id()-45)as u8,49=>s.engine=="google",50=>s.engine=="yandex",7700=>s.engine=="duckduckgo",31=>s.appearance.decor,power_state::AUTO=>s.profile_settings.auto_eco_on_battery,lite_home::TOGGLE=>s.appearance.lite_home,_=>false};
        button(b,&s.appearance,selected);
        let glyph=match b.id(){28|29=>Some(I::Palette),41|4=>Some(I::Tab),49|50=>Some(I::Search),31=>Some(I::Data),_=>None};if let Some(name)=glyph{icon(s,Slot::Setting(i),b,name,selected,true);}
        if b.id()==7902 {
            label_text(b,if s.appearance.disable_site_isolation {"☑ Отключить site isolation"} else {"☐ Отключить site isolation"});
        }
        if b.id() == power_state::AUTO {
            label_text(b, if s.profile_settings.auto_eco_on_battery { "☑ Авто Eco на батарее" } else { "☐ Авто Eco на батарее" });
        }
        if b.id() == lite_home::TOGGLE {
            label_text(b, if s.appearance.lite_home { "Lite Home: включён" } else { "Lite Home: выключен" });
            b.set_tooltip_text(Some(&CefString::from("Применяется к новым вкладкам")));
        }
        if b.id()==31 {label_text(b,if s.appearance.decor{"Код и сетка: включены"}else{"Код и сетка: выключены"});}
        let text=CefString::from(&b.text()).to_string();
        b.set_accessible_name(Some(&CefString::from(format!("{text}{}",if selected{" · выбрано"}else{""}).as_str())));
    }
    for (b,heading) in &ui.labels {
        b.set_font_list(Some(&CefString::from(if s.appearance.theme.pixel(){"Consolas, 14px"}else if *heading{"Segoe UI, 26px"}else{s.appearance.theme.font()})));
        if b.id()==7903 {
            let saved=s.appearance.disable_site_isolation;
            let active=isolation_ui::active();
            let text=match (active,saved) {
                (true,true)=>"Site isolation отключён. Это снижает безопасность.",
                (false,true)=>"После перезапуска изоляция ослабнет. Это снижает безопасность.",
                (true,false)=>"Изоляция ослаблена до перезапуска. Перезапустите браузер.",
                _=>"Изоляция разделяет сайты. Нажмите для просмотра рисков.",
            };
            label_text(b,text);
            b.set_accessible_name(Some(&CefString::from(text)));
            b.set_text_color(ButtonState::DISABLED,if active||saved {if s.appearance.theme.light() {0xffae1828} else {0xffff6767}} else {s.appearance.theme.muted()});
            continue;
        }
        b.set_text_color(ButtonState::DISABLED,if *heading{colors(&s.appearance).1}else{s.appearance.theme.muted()});
    }
}
pub(super) fn settings_label(s:&State,body:&Panel,text:&str,heading:bool,labels:&mut Vec<(LabelButton,bool)>) {
    let row=make_bar(if heading{64}else{42});
    let mut delegate=Control::new(s.clone(),0);
    let b=label_button_create(Some(&mut delegate),Some(&CefString::from(text))).unwrap();
    b.set_enabled(0);b.set_focusable(0);b.set_accessible_name(Some(&CefString::from(text)));
    row.add_child_view(Some(&mut View::from(&b)));
    if let Some(l)=row.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&b)),1);}
    body.add_child_view(Some(&mut View::from(&row)));labels.push((b,heading));
}
pub(super) fn settings_actions(s:&State,body:&Panel,items:&[(i32,&str)],controls:&mut Vec<LabelButton>) {
    let row=make_bar(52);
    for (c,t) in items {let mut d=SettingsAction::new(s.clone(),*c);let b=label_button_create(Some(&mut d),Some(&CefString::from(*t))).unwrap();b.set_id(*c);b.set_accessible_name(Some(&CefString::from(*t)));row.add_child_view(Some(&mut View::from(&b)));controls.push(b);}
    body.add_child_view(Some(&mut View::from(&row)));
}
pub(super) fn settings_section(s:&State,section:usize) {
    let body={let d=s.borrow();d.settings_ui.body.clone()};let Some(body)=body else{return};
    body.remove_all_child_views();let mut controls=vec![];let mut labels=vec![];
    let titles=["Оформление","Новая вкладка","Поиск","Мои данные","Загрузки","О браузере","Данные сайтов","Пароли и импорт","Профиль","Расширения"];
    let section=section.min(9);
    settings_label(s,&body,titles[section],true,&mut labels);
    match section {
        0=>{
            if !s.borrow().private {
                settings_actions(s,&body,&[(power_state::AUTO,"Авто Eco на батарее")],&mut controls);
            }
            if !s.borrow().private {
                settings_label(s,&body,"Агрессивная экономия памяти",false,&mut labels);
                settings_actions(s,&body,&[(7902,"☐ Отключить site isolation")],&mut controls);
                settings_label(s,&body,"Изоляция сайтов",false,&mut labels);
                if let Some((b,_))=labels.last(){b.set_id(7903);}
            }
            settings_label(s,&body,"Цветовая тема браузера",false,&mut labels);
            settings_actions(s,&body,&[(28,"Тёмная тема"),(29,"Светлая тема"),(7606,"Тема…")],&mut controls);
            settings_label(s,&body,"Масштаб интерфейса — по настройкам Windows",false,&mut labels);
            settings_label(s,&body,"Масштаб страницы изменяется отдельно от интерфейса",false,&mut labels);
            settings_actions(s,&body,&[(79,"Сцены и виджеты…"),(7900,"Обход ТСПУ · SOCKS5")],&mut controls);
            if !s.borrow().private { settings_actions(s,&body,&[(7901,"Обход ТСПУ · zapret")],&mut controls); }
        },
        1=>{
            settings_label(s,&body,"Маскоты отображаются только на новой вкладке",false,&mut labels);
            settings_actions(s,&body,&[(52,"Оба маскота"),(46,"Девушка")],&mut controls);
            settings_actions(s,&body,&[(47,"Парень"),(48,"Скрыть маскотов")],&mut controls);
            if s.borrow().private {
                settings_actions(s,&body,&[(31,"Код и сетка")],&mut controls);
            } else {
                settings_actions(s,&body,&[(31,"Код и сетка"),(lite_home::TOGGLE,"Lite Home")],&mut controls);
            }
            settings_actions(s,&body,&[(79,"Сцены и виджеты…")],&mut controls);
        },
        2=>{
            settings_label(s,&body,"Поисковая система по умолчанию",false,&mut labels);
            settings_actions(s,&body,&[(49,"Google"),(50,"Яндекс"),(7700,"DuckDuckGo")],&mut controls);
            settings_label(s,&body,"g запрос — Google    /    y запрос — Яндекс    /    d запрос — DuckDuckGo",false,&mut labels);
            settings_label(s,&body,"Команды работают в адресной строке и новой вкладке",false,&mut labels);
        },
        3=>{
            settings_label(s,&body,if s.borrow().private{"Приватные данные остаются только в этом окне"}else{"Данные профиля сохраняются на этом устройстве"},false,&mut labels);
            settings_actions(s,&body,&[(20,"История"),(21,"Закладки")],&mut controls);
            settings_actions(s,&body,&[(51,"Очистить историю…"),(54,"Данные сайтов")],&mut controls);
            settings_label(s,&body,"Пароли, закладки и файлы при очистке не удаляются",false,&mut labels);
        },
        4=>{
            settings_label(s,&body,"Спрашивать место для каждого файла",false,&mut labels);
            settings_actions(s,&body,&[(22,"Открыть загрузки")],&mut controls);
            settings_label(s,&body,"Активные загрузки можно отменить в боковой панели",false,&mut labels);
        },
        9=>extensions::page(s,&body,&mut controls,&mut labels),
        8=>{
            if s.borrow().private{
                settings_label(s,&body,"Перенос доступен в обычном окне",false,&mut labels);
            }else{
                settings_label(s,&body,"Перенос профиля · ZIP",false,&mut labels);
                settings_label(s,&body,"Закладки, вкладки, темы, параметры сети и ресурсов",false,&mut labels);
                settings_label(s,&body,"Без истории, загрузок, паролей, cookies и данных сайтов",false,&mut labels);
                settings_label(s,&body,"Параметры URL и фрагменты удаляются. Архив не зашифрован.",false,&mut labels);
                settings_actions(s,&body,&[(7931,"Экспортировать профиль"),(7932,"Импортировать профиль")],&mut controls);
                settings_label(s,&body,"После подтверждения закройте все окна и откройте браузер заново.",false,&mut labels);
                settings_label(s,&body,"Местная история и загрузки сохранятся. Настройки Кодинга остаются на устройстве.",false,&mut labels);
            }
        },
        7=>{vault::settings(s,&body,&mut controls,&mut labels);},
        6=>{privacy::settings(s,&body,&mut controls,&mut labels);},
        _=>{
            settings_label(s,&body,concat!(">_ MayerSttly ",env!("CARGO_PKG_VERSION")),false,&mut labels);
            settings_label(s,&body,"Chromium 158 · CEF · Rust",false,&mut labels);
            settings_label(s,&body,"Ctrl+L — адрес · Ctrl+T — вкладка · Ctrl+W — закрыть",false,&mut labels);
            settings_label(s,&body,"Ctrl+, — настройки · Esc — закрыть панель",false,&mut labels);
            settings_label(s,&body,"F11 — полный экран · Esc — вернуться",false,&mut labels);
        },
    }
    {let mut d=s.borrow_mut();d.settings_ui.section=section;d.icon_cache.forget_group(|k|matches!(k,Slot::Setting(_)));d.settings_ui.controls=controls;d.settings_ui.labels=labels;}
    apply_settings(&s.borrow());body.invalidate_layout();layout(s);let restore={let d=s.borrow();d.tabs.iter().any(|t|t.id==d.active&&t.data.url==SETTINGS_URL)&&d.window.as_ref().and_then(|w|w.focused_view()).map(|v|v.is_drawn()==0).unwrap_or(true)};if restore{focus_current(s);}let selected={let d=s.borrow();d.settings_ui.nav.get(section).cloned()};if let Some(b)=selected{b.request_focus();}
}
wrap_panel_delegate!{struct SettingsRoot{}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:1000,height:600}}}impl PanelDelegate{}}
wrap_panel_delegate!{struct SettingsNav{}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:184,height:1}}fn minimum_size(&self,_v:Option<&mut View>)->Size{Size{width:184,height:1}}}impl PanelDelegate{}}
wrap_panel_delegate!{struct SettingsBody{}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:460,height:460}}}impl PanelDelegate{}}
pub(super) fn mount_settings(s:&State){
    if s.borrow().settings_ui.panel.is_some(){return}
    let Some(content)=s.borrow().content.clone()else{return};
    let mut delegate=SettingsRoot::new();let frame=panel_create(Some(&mut delegate)).unwrap();let root=inner(&frame);
    let mut config=box_settings(true);root.set_id(7698);config.between_child_spacing=24;
    let row=root.set_to_box_layout(Some(&config)).unwrap();
    let mut d=SettingsNav::new();let nav=panel_create(Some(&mut d)).unwrap();nav.set_to_box_layout(Some(&box_settings(false)));let mut buttons=vec![];
    for (i,t) in ["Оформление","Новая вкладка","Поиск","Мои данные","Загрузки","О браузере","Данные сайтов","Пароли и импорт","Профиль","Расширения"].iter().enumerate(){let mut d=Control::new(s.clone(),if i==9{7960}else if i==8{7930}else if i==7{66}else if i==6{54}else{40+i as i32});let b=label_button_create(Some(&mut d),Some(&CefString::from(*t))).unwrap();b.set_id(if i==9{7960}else if i==8{7930}else if i==7{66}else if i==6{54}else{40+i as i32});b.set_accessible_name(Some(&CefString::from(*t)));nav.add_child_view(Some(&mut View::from(&b)));buttons.push(b);}
    let mut d=SettingsBody::new();let body=panel_create(Some(&mut d)).unwrap();body.set_to_box_layout(Some(&box_settings(false)));
    root.add_child_view(Some(&mut View::from(&nav)));root.add_child_view(Some(&mut View::from(&body)));row.set_flex_for_view(Some(&mut View::from(&body)),1);
    content.add_child_view(Some(&mut View::from(&frame)));
    {let mut d=s.borrow_mut();d.settings_ui.panel=Some(frame);d.settings_ui.body=Some(body);d.icon_cache.forget_group(|k|matches!(k,Slot::Nav(_)));d.settings_ui.nav=buttons;}
    let section=s.borrow().settings_ui.section;settings_section(s,section);
}
pub(super) fn show(s:&State){
    privacy::capture_origin(s);
    let existing={let d=s.borrow();d.tabs.iter().find(|t|t.data.url==SETTINGS_URL).map(|t|t.id)};
    if existing.is_none()&&s.borrow().tabs.len()>=32{if let Some(w)=&s.borrow().window{w.set_title(Some(&CefString::from("Закройте одну вкладку, чтобы открыть настройки — Mayersttly")));}return}
    library::close(s);
    if let Some(id)=existing{activate(s,id)}else{new_tab(s,SavedTab{ group_id:None, pinned:false,url:SETTINGS_URL.into(),title:"Настройки".into()},true)}
}
pub(super) fn close(s:&State){let(content,panel)={let mut d=s.borrow_mut();let panel=d.settings_ui.panel.take();d.settings_ui=SettingsUi::default();(d.content.clone(),panel)};if let(Some(c),Some(p))=(content,panel){c.remove_child_view(Some(&mut View::from(&p)));}}
pub(super) fn command(s:&State,c:i32){match c{
    27=>show(s),28|29=>theme_ui::apply(s,theme::Theme::preset((c-28) as usize)),
    30=>{let n=s.borrow().appearance.mascots;s.borrow_mut().appearance.mascots=(n+1)%4;changed(s)},
    31=>{let v=s.borrow().appearance.decor;s.borrow_mut().appearance.decor=!v;changed(s)},32=>action(s,5),
    33=>{let id=s.borrow().tabs.iter().find(|t|t.data.url==SETTINGS_URL).map(|t|t.id);if let Some(id)=id{close_tab(s,id);}},
    79=>{if s.borrow().private{return}let url=format!("{}&personalize=1",lite_home::variant(&s.borrow().home,false));new_tab(s,SavedTab{ group_id:None, pinned:false,url,title:"Оформление главной".into()},true);},
    40..=45=>settings_section(s,(c-40)as usize),
    46..=48=>{s.borrow_mut().appearance.mascots=(c-45)as u8;changed(s)},
    49|50=>set_engine(s,if c==49{"google"}else{"yandex"}),
    51=>confirm_history(s),52=>{s.borrow_mut().appearance.mascots=0;changed(s)},_=>{}
}}

wrap_menu_model_delegate! {struct BrowserMenu{state:State}impl MenuModelDelegate{
fn menu_will_show(&self,_m:Option<&mut MenuModel>){self.state.borrow().menu_open.set(true);}
fn menu_closed(&self,_m:Option<&mut MenuModel>){self.state.borrow().menu_open.set(false);}
fn execute_command(&self,_model:Option<&mut MenuModel>,id:i32,_flags:EventFlags){action(&self.state,id);}
}}
pub(super) fn menu(s:&State){let(w,anchor,prefs)={let d=s.borrow();(d.window.clone(),d.controls.iter().find(|b|b.id()==37).cloned(),d.appearance.clone())};let(Some(w),Some(anchor))=(w,anchor)else{return};let mut delegate=BrowserMenu::new(s.clone());let Some(mut model)=menu_model_create(Some(&mut delegate))else{return};for(c,t)in [(80,"Закрепить / открепить вкладку	Ctrl+Shift+D"),(81,"Вкладку влево	Ctrl+Shift+←"),(82,"Вкладку вправо	Ctrl+Shift+→"),(group_data::OPEN,"Группы вкладок"),(7100,"Ресурсы"),(66,"Пароли и импорт"),(70,"Сохранить пароль из формы\tCtrl+Shift+S"),(71,"Заполнить пароль\tCtrl+Shift+F"),(53,"Приватное окно\tCtrl+Shift+N"),(54,"Данные этого сайта\tCtrl+Shift+I"),(6,"Новая вкладка\tCtrl+T"),(27,"Настройки\tCtrl+,"),(20,"История\tCtrl+H"),(21,"Закладки"),(22,"Загрузки\tCtrl+J"),(12,"Полный экран\tF11")]{model.add_item(c,Some(&CefString::from(t)));model.set_color(c,MenuColorType::TEXT,colors(&prefs).1);model.set_color(c,MenuColorType::BACKGROUND,colors(&prefs).0);model.set_color(c,MenuColorType::TEXT_HOVERED,colors(&prefs).3);model.set_color(c,MenuColorType::BACKGROUND_HOVERED,colors(&prefs).2);model.set_font_list(c,Some(&CefString::from("Segoe UI Variable, Segoe UI, 13px")));}for c in [70,71]{model.set_enabled(c,(!s.borrow().private).into());}model.set_enabled(6,(s.borrow().tabs.len()<32).into());model.set_enabled(27,(s.borrow().tabs.len()<32||s.borrow().tabs.iter().any(|t|t.data.url==SETTINGS_URL)).into());let rect=anchor.bounds();let mut x=rect.x;let mut y=rect.y;let mut parent=anchor.parent_view();while let Some(p)=parent{let next=p.parent_view();if next.is_none(){break}let r=p.bounds();x+=r.x;y+=r.y;parent=next;}let client=w.client_area_bounds_in_screen();let point=Point{x:client.x+x+rect.width,y:client.y+y+rect.height};w.show_menu(Some(&mut model),Some(&point),MenuAnchorPosition::TOPRIGHT);}
#[path = "app_icon.rs"]
mod app_icon;

fn load_app_icon(dip: u16) -> Option<Image> {
    let image = image_create()?;
    let mut loaded = false;
    for (scale, data) in app_icon::representations(dip) {
        loaded |= image.add_png(scale, Some(data)) != 0;
    }
    loaded.then_some(image)
}

pub(super) fn window_icon(w: &Window) {
    // CEF uses the small icon for the caption and ICON_BIG for the taskbar.
    if let Some(mut small) = load_app_icon(16) {
        w.set_window_icon(Some(&mut small));
    }
    if let Some(mut large) = load_app_icon(32) {
        w.set_window_app_icon(Some(&mut large));
    }
}

wrap_button_delegate!{struct SettingsAction{state:State,command:i32}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:210,height:34}}}impl ButtonDelegate{fn on_button_pressed(&self,_b:Option<&mut Button>){let mut task=DeferredControlTask::new(Shared::downgrade(&self.state),self.command);post_task(ThreadId::UI,Some(&mut task));}}}

pub(super) fn library_icon(s:&Shell,slot:Slot,b:&LabelButton,name:I,selected:bool){button(b,&s.appearance,selected);icon(s,slot,b,name,selected,true);}
