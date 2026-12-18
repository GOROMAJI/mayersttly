//! Modal CEF Views prompt. Consent belongs only to this dialog and document.
use super::*;
use ProtectionReason::*;
type Ticket = Shared<RefCell<Option<Consent>>>;
fn description(reason: ProtectionReason, y: i32) -> String {
    match reason {
        DeepScroll => return format!("Глубокая прокрутка ({y} пикс.). Позиция может измениться."),
        PostNavigation => "Страница открыта через POST. Результат отправки можно потерять.",
        UnsavedForms => "Заполненные поля формы могут быть потеряны.",
        MediaSession => "Воспроизведение медиа прервётся.",
        WebRtcAudio => "Используется микрофон или идёт звонок.",
        WebRtcVideo => "Используется камера или идёт видеозвонок.",
        ScreenShare => "Идёт демонстрация экрана.",
        ActiveDownload => "Идёт загрузка файла.",
        _ => "Состояние страницы изменилось.",
    }
    .into()
}
pub(super) fn request(s: &State, id: u64) {
    let result = request_discard(s, id, true);
    show(s, id, result);
}
fn show(s: &State, id: u64, result: Result<(), DiscardError>) {
    let (title, lines, consent) = match result {
        Err(DiscardError::Blocked(r)) => {
            ("Нельзя выгрузить вкладку", vec![description(r, 0)], None)
        }
        Err(DiscardError::NeedsConfirmation(reasons)) => {
            let d = s.borrow();
            let Some(t) = d.tabs.iter().find(|t| t.id == id) else {
                return;
            };
            let lines = reasons
                .iter()
                .map(|r| description(*r, t.scroll.y.unwrap_or_default()))
                .collect();
            (
                "На вкладке может быть несохранённое состояние",
                lines,
                Some(Consent {
                    id,
                    generation: t.generation,
                    token: t.scroll.token,
                    reasons,
                }),
            )
        }
        _ => return,
    };
    let mut dlg = Prompt::new(
        s.clone(),
        title.to_owned(),
        lines,
        Shared::new(RefCell::new(consent)),
    );
    window_create_top_level(Some(&mut dlg));
}
wrap_task! {struct ConfirmTask{state:Weak<RefCell<Shell>>,ticket:Ticket}impl Task{
 fn execute(&self){
 let Some(s)=self.state.upgrade() else{return};
 let Some(c)=self.ticket.borrow_mut().take() else{return};
 let id=c.id;
 let result=request_discard_confirmed(&s,c);
 show(&s,id,result);
 }
}}
wrap_button_delegate! {struct Choice{state:Weak<RefCell<Shell>>,ticket:Ticket,yes:bool}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:220,height:36}}}
impl ButtonDelegate{
 fn on_button_pressed(&self,b:Option<&mut Button>){
 let Some(w)=b.and_then(|b|b.window()) else{return};
 let choice=self.ticket.borrow_mut().take();
 w.close();
 if self.yes && let Some(c)=choice{
 let mut task=ConfirmTask::new(self.state.clone(),Shared::new(RefCell::new(Some(c))));
 post_task(ThreadId::UI,Some(&mut task));
 }
 }
}}
wrap_window_delegate! {struct Prompt{state:State,title:String,lines:Vec<String>,ticket:Ticket}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:660,height:180+48*self.lines.len() as i32}}}
impl PanelDelegate{}
impl WindowDelegate{
 fn parent_window(&self,_w:Option<&mut Window>,is_menu:Option<&mut i32>,can_activate:Option<&mut i32>)->Option<Window>{
 if let Some(v)=is_menu{*v=0}if let Some(v)=can_activate{*v=1}self.state.borrow().window.clone()
 }
 fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}
 fn can_close(&self,_w:Option<&mut Window>)->i32{1}
 fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
 fn on_window_created(&self,window:Option<&mut Window>){
 let Some(w)=window else{return};
 design::window_icon(w);
 let prefs=self.state.borrow().appearance.clone();
 let bg=design::colors(&prefs).0;
 design::window_frame(w,&prefs);
 w.set_background_color(bg);
 w.set_title(Some(&CefString::from(self.title.as_str())));
 w.set_to_box_layout(Some(&box_settings(false)));
 let panel=make_bar(0);
 panel.set_background_color(bg);
 panel.set_to_box_layout(Some(&box_settings(false)));
 w.add_child_view(Some(&mut View::from(&panel)));
 if let Some(l)=w.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&panel)),1);}
 let mut labels=vec![];
 for line in &self.lines{design::settings_label(&self.state,&panel,line,false,&mut labels);}
 let ask=self.ticket.borrow().is_some();
 if ask{design::settings_label(&self.state,&panel,"Всё равно выгрузить вкладку?",false,&mut labels);}
 let row=make_bar(52);
 row.set_background_color(bg);
 let mut buttons=vec![];
 for (yes,text) in [(false,if ask{"Отмена"}else{"Закрыть"}),(true,"Всё равно выгрузить")]{
 if yes && !ask{continue}
 let mut d=Choice::new(Shared::downgrade(&self.state),self.ticket.clone(),yes);
 if let Some(b)=label_button_create(Some(&mut d),Some(&CefString::from(text))){
 design::button(&b,&prefs,!yes);
 row.add_child_view(Some(&mut View::from(&b)));buttons.push(b);
 }
 }
 panel.add_child_view(Some(&mut View::from(&row)));
 w.set_accelerator(1,27,0,0,0,1);
 w.show();
 if let Some(b)=buttons.first(){b.request_focus();}
 }
 fn on_accelerator(&self,w:Option<&mut Window>,id:i32)->i32{if id==1{if let Some(w)=w{w.close();}1}else{0}}
 fn on_window_destroyed(&self,_w:Option<&mut Window>){self.ticket.borrow_mut().take();}
}}
