//! One consent ticket per modal. Never retain a CEF view in its delegate.
use super::*;
use super::super::resource_profiles::engine_flags::{Consent, ISOLATION_ACTIVE};
use std::sync::atomic::{AtomicBool, Ordering};
static CONFIRMED: AtomicBool = AtomicBool::new(false);
type Ticket = Shared<RefCell<Consent>>;
const CHECK: i32 = 7910;
const ACCEPT: i32 = 7911;

pub(super) fn active() -> bool { ISOLATION_ACTIVE.get().copied().unwrap_or(false) }
pub(super) fn confirmed() -> bool { CONFIRMED.load(Ordering::Relaxed) }

fn save(s: &State, disabled: bool) -> bool {
    let mut d = s.borrow_mut();
    if d.private { return false; }
    let mut next = d.appearance.clone();
    next.disable_site_isolation = disabled;
    if lite_home::save(&d.profile, &next).is_err() {
        if let Some((b,_)) = d.settings_ui.labels.iter().find(|(b,_)| b.id()==7903) {
            label_text(b, "Не удалось записать appearance.json. Настройка не изменена.");
        }
        return false;
    }
    d.appearance = next;
    CONFIRMED.store(disabled, Ordering::Relaxed);
    design::apply_settings(&d);
    true
}

pub(super) fn open(s: &State) {
    if s.borrow().private { return; }
    if s.borrow().appearance.disable_site_isolation {
        save(s, false);
        return;
    }
    let mut dialog = RiskDialog::new(s.clone(),Shared::new(RefCell::new(Consent::default())));
    window_create_top_level(Some(&mut dialog));
}

fn check_label(on: bool) -> &'static str {
    if on { "☑ Я понимаю риски и хочу продолжить" }
    else { "☐ Я понимаю риски и хочу продолжить" }
}

wrap_button_delegate! {struct RiskButton{state:Weak<RefCell<Shell>>, ticket:Ticket, id:i32}
impl ViewDelegate{
 fn preferred_size(&self,_v:Option<&mut View>)->Size{
    Size{width:if self.id==CHECK {530} else {200},height:40}
 }
}
impl ButtonDelegate{
 fn on_button_pressed(&self,b:Option<&mut Button>){
    let Some(w)=b.and_then(|b|b.window()) else{return};
    match self.id {
        CHECK=>{
            let on=self.ticket.borrow_mut().toggle();
            if let Some(v)=w.view_for_id(ACCEPT){v.set_enabled(on.into());}
            if let Some(v)=w.view_for_id(CHECK).and_then(|v|v.as_button()).and_then(|v|v.as_label_button()){
                label_text(&v,check_label(on));
                v.set_accessible_name(Some(&CefString::from(check_label(on))));
            }
        }
        ACCEPT=>{
            if !self.ticket.borrow_mut().consume(){return}
            if let Some(s)=self.state.upgrade(){save(&s,true);}
            w.close();
        }
        _=>{self.ticket.borrow_mut().cancel();w.close();}
    }
 }
}}
wrap_window_delegate! {struct RiskDialog{state:State,ticket:Ticket}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:760,height:480}}}
impl PanelDelegate{}
impl WindowDelegate{
 fn parent_window(&self,_w:Option<&mut Window>,menu:Option<&mut i32>,activate:Option<&mut i32>)->Option<Window>{
    if let Some(v)=menu{*v=0} if let Some(v)=activate{*v=1}
    self.state.borrow().window.clone()
 }
 fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}
 fn can_close(&self,_w:Option<&mut Window>)->i32{1}
 fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
 fn on_window_created(&self,window:Option<&mut Window>){
    let Some(w)=window else{return};
    let prefs=self.state.borrow().appearance.clone();
    let bg=design::colors(&prefs).0;
    design::window_icon(w);
    design::window_frame(w,&prefs);
    w.set_background_color(bg);
    w.set_title(Some(&CefString::from("Отключение site isolation")));
    w.set_to_box_layout(Some(&box_settings(false)));
    let panel=make_bar(0);
    panel.set_background_color(bg);
    panel.set_to_box_layout(Some(&box_settings(false)));
    w.add_child_view(Some(&mut View::from(&panel)));
    if let Some(l)=w.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&panel)),1);}
    let mut labels=vec![];
    for text in [
        "Изоляция разделяет сайты по процессам. Отключение снижает защиту.",
        "При взломе процесса сайта могут раскрыться данные других сайтов.",
        "Ослабляется защита от атак класса Spectre.",
        "Даже доверенные страницы могут загружать чужой код.",
        "Экономия памяти зависит от страниц и не гарантирована.",
        "Изменение затронет весь браузер после полного перезапуска.",
    ]{design::settings_label(&self.state,&panel,text,false,&mut labels);}
    let mut cancel=None;
    for ids in [vec![(CHECK,check_label(false))],vec![(0,"Отмена"),(ACCEPT,"Включить")]]{
        let row=make_bar(54);
        row.set_background_color(bg);
        for (id,text) in ids{
            let mut d=RiskButton::new(Shared::downgrade(&self.state),self.ticket.clone(),id);
            if let Some(b)=label_button_create(Some(&mut d),Some(&CefString::from(text))){
                b.set_id(id);
                design::button(&b,&prefs,false);
                b.set_accessible_name(Some(&CefString::from(text)));
                if id==ACCEPT{b.set_enabled(self.ticket.borrow().allowed().into());}
                row.add_child_view(Some(&mut View::from(&b)));
                if id==0{cancel=Some(b);}
            }
        }
        panel.add_child_view(Some(&mut View::from(&row)));
    }
    w.set_accelerator(1,27,0,0,0,1);
    w.show();
    if let Some(b)=cancel{b.request_focus();}
 }
 fn on_accelerator(&self,w:Option<&mut Window>,id:i32)->i32{
    if id!=1{return 0}
    self.ticket.borrow_mut().cancel();
    if let Some(w)=w{w.close();}
    1
 }
 fn on_window_destroyed(&self,_w:Option<&mut Window>){self.ticket.borrow_mut().cancel();}
}}
