use super::zapret as z;
use super::*;
type Ui = Shared<RefCell<Model>>;
#[derive(Default)]
struct Model {
    names: Vec<String>,
    index: usize,
    buttons: Vec<LabelButton>,
    manual: bool,
    waiting: bool,
    service:Option<std::sync::mpsc::Receiver<String>>,
    warning: String,
}
fn persist(s: &State, m: &mut Model, enabled: bool) {
    let mut d = s.borrow_mut();
    let mut next = d.appearance.clone();
    next.zapret_strategy = m.names.get(m.index).cloned().unwrap_or_default();
    next.zapret_enabled = enabled;
    if lite_home::save(&d.profile, &next).is_ok() {
        d.appearance = next;
        m.warning.clear()
    } else {
        m.warning = "Не удалось сохранить настройки".into()
    }
}
fn refresh(s: &State, ui: &Ui) {
    let status = z::current();
    let mut m = ui.borrow_mut();
    if let Some(rx)=&m.service && let Ok(result)=rx.try_recv(){m.warning=result;m.service=None;}
    if m.waiting && !status.busy {
        m.waiting = false;
        if status.error.is_empty() {
            persist(s, &mut m, status.pid.is_some())
        }
    }
    let name = m
        .names
        .get(m.index)
        .map(String::as_str)
        .unwrap_or("Стратегии не найдены");
    let live = status.pid.is_some();
    let light = s.borrow().appearance.theme.light();
    let (text, color) = if status.busy {
        (
            "●  Ожидание UAC и процесса…".into(),
            if light { 0xff725700 } else { 0xffffcd73 },
        )
    } else if !status.error.is_empty() {
        (
            format!("●  {}", status.error),
            if light { 0xffab183b } else { 0xffff8990 },
        )
    } else if live {
        (
            format!("●  Работает  ·  PID {}", status.pid.unwrap()),
            if light { 0xff136643 } else { 0xff61dfac },
        )
    } else {
        ("○  Остановлен".into(), s.borrow().appearance.theme.muted())
    };
    let b = &m.buttons;
    label_text(&b[1], &format!("{name}    ▾"));
    b[1].set_enabled((!live && !status.busy && !m.names.is_empty()).into());
    label_text(&b[2], &text);
    b[2].set_tooltip_text(Some(&CefString::from(text.as_str())));
    if m.manual {
        label_text(&b[6],"Ctrl + Shift + Esc → Подробности → winws.exe");
        label_text(&b[7],"Сверьте PID и «Открыть расположение файла».");
        label_text(&b[8],"При отказе откройте диспетчер от администратора.");
    } else {
        label_text(&b[6],"Запуск и остановка потребуют подтверждения UAC.");
        label_text(&b[7],"WinDivert перехватывает трафик всего компьютера.");
        label_text(&b[8],"Подтверждайте запуск только для доверенного архива.");
    }
    label_text(&b[9],if m.manual{"Вернуться"}else{"Проверить вручную"});
    b[2].set_text_color(ButtonState::DISABLED, color);
    label_text(
        &b[3],
        if live {
            "Остановить"
        } else {
            "Включить обход"
        },
    );
    b[3].set_enabled((!status.busy && (live || !m.names.is_empty())).into());
    b[4].set_enabled((!status.busy).into());
    label_text(
        &b[5],
        if !m.warning.is_empty() {
            &m.warning
        } else if m.names.is_empty() {
            "Внешний пакет не подключён · см. NOTICE-RU.txt"
        } else if live {
            "Для смены стратегии остановите WinWS"
        } else {
            "При закрытии браузера WinWS продолжит работу"
        },
    );
}
wrap_task! {struct Tick{state:Weak<RefCell<Shell>>,ui:Weak<RefCell<Model>>}impl Task{fn execute(&self){
 if let(Some(s),Some(ui))=(self.state.upgrade(),self.ui.upgrade()){
 refresh(&s,&ui);schedule(&s,&ui)
 }
}}}
fn schedule(s: &State, ui: &Ui) {
    let mut tick = Tick::new(Shared::downgrade(s), Shared::downgrade(ui));
    post_delayed_task(ThreadId::UI, Some(&mut tick), 500);
}
wrap_menu_model_delegate! {struct Choose{state:State,ui:Ui}impl MenuModelDelegate{
 fn execute_command(&self,_model:Option<&mut MenuModel>,id:i32,_flags:EventFlags){
 let status=z::current();if status.busy||status.pid.is_some(){return}
 let mut m=self.ui.borrow_mut();
 if id>0&&id as usize<=m.names.len(){m.index=id as usize-1;persist(&self.state,&mut m,false)}
 drop(m);refresh(&self.state,&self.ui)
 }
}}
wrap_button_delegate! {struct Tap{state:Weak<RefCell<Shell>>,ui:Weak<RefCell<Model>>,id:usize}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:if matches!(self.id,3|4|7..=10){232}else{476},height:34}}}
impl ButtonDelegate{fn on_button_pressed(&self,b:Option<&mut Button>){
 let(Some(s),Some(ui),Some(b))=(self.state.upgrade(),self.ui.upgrade(),b)else{return};
 let Some(w)=b.window()else{return};
 if self.id==6{let mut m=ui.borrow_mut();m.manual=!m.manual;drop(m);refresh(&s,&ui);return}
 let status=z::current();if status.busy{return}
 if (7..=10).contains(&self.id){
 let mut m=ui.borrow_mut();
 if m.service.is_some(){return}
 if status.pid.is_some(){m.warning="Сначала остановите ручной запуск".into();return}
 let name=m.names.get(m.index).cloned().unwrap_or_default();
 let action=self.id;
 let (tx,rx)=std::sync::mpsc::channel();m.service=Some(rx);m.warning="Ожидание диспетчера служб…".into();
 std::thread::spawn(move||{let _=tx.send(z::service(action,&name).unwrap_or_else(|e|e));});return
 }
 match self.id{
 1 if status.pid.is_none()=>{
 let mut del=Choose::new(s.clone(),ui.clone());
 if let Some(mut menu)=menu_model_create(Some(&mut del)){
 for(i,n)in ui.borrow().names.iter().enumerate(){menu.add_item(i as i32+1,Some(&CefString::from(n.as_str())));}
 let r=b.bounds_in_screen();w.show_menu(Some(&mut menu),Some(&Point{x:r.x,y:r.y+r.height}),MenuAnchorPosition::TOPLEFT);
 }},
 3=>{
 let name={let m=ui.borrow();m.names.get(m.index).cloned().unwrap_or_default()};
 ui.borrow_mut().waiting=true;z::request(name,status.pid);refresh(&s,&ui);
 },
 4=>w.close(),_=>{}
 }
}}}
wrap_window_delegate! {struct Dialog{state:State,ui:Ui}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:520,height:586}}}
impl PanelDelegate{}
impl WindowDelegate{
 fn parent_window(&self,_w:Option<&mut Window>,menu:Option<&mut i32>,activate:Option<&mut i32>)->Option<Window>{
 if let Some(v)=menu{*v=0}if let Some(v)=activate{*v=1}self.state.borrow().window.clone()
 }
 fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}
 fn can_close(&self,_w:Option<&mut Window>)->i32{(!z::current().busy).into()}
 fn can_resize(&self,_w:Option<&mut Window>)->i32{0}
 fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
 fn on_window_created(&self,w:Option<&mut Window>){
 let Some(w)=w else{return};let p=self.state.borrow().appearance.clone();
 let bg=design::colors(&p).0;design::window_icon(w);design::window_frame(w,&p);
 w.set_title(Some(&CefString::from("Обход ТСПУ · zapret (WinWS)")));
 w.set_background_color(bg);w.set_to_box_layout(Some(&box_settings(false)));
 let row=||{let bar=make_bar(44);bar.set_background_color(bg);w.add_child_view(Some(&mut View::from(&bar)));bar};
 let add=|bar:&Panel,id:usize,t:&str|{
 let mut handler=Tap::new(Shared::downgrade(&self.state),Shared::downgrade(&self.ui),id);
 let b=label_button_create(Some(&mut handler),Some(&CefString::from(t))).unwrap();
 design::button(&b,&p,id==3);b.set_enabled(matches!(id,1|3|4|6|7..=10).into());
 bar.add_child_view(Some(&mut View::from(&b)));self.ui.borrow_mut().buttons.push(b);
 };
 add(&row(),0,"zapret  /  Стратегия WinWS");
 add(&row(),1,"Выберите стратегию");add(&row(),2,"Проверка…");
 let controls=row();add(&controls,3,"Включить обход");add(&controls,4,"Закрыть");
 add(&row(),5,"");add(&row(),0,"Запуск и остановка потребуют подтверждения UAC.");
 add(&row(),0,"WinDivert перехватывает трафик всего компьютера.");
 add(&row(),0,"Подтверждайте запуск только для доверенного архива.");
 add(&row(),6,"Проверить вручную");
 add(&row(),0,"Служба Windows · автозапуск для всего ПК · UAC");
 let svc=row();add(&svc,7,"Установить как службу");add(&svc,10,"Удалить службу");
 let manage=row();add(&manage,8,"Запустить службу");add(&manage,9,"Остановить службу");
 refresh(&self.state,&self.ui);schedule(&self.state,&self.ui);w.show();
 }
}}
pub(super) fn open(s: &State) {
    if s.borrow().private {
        return;
    }
    let names = z::names(&z::root());
    let index = names
        .iter()
        .position(|v| *v == s.borrow().appearance.zapret_strategy)
        .unwrap_or(0);
    let ui = Shared::new(RefCell::new(Model {
        names,
        index,
        ..Default::default()
    }));
    let mut d = Dialog::new(s.clone(), ui);
    window_create_top_level(Some(&mut d));
}
