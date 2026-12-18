use super::*;
use lite_home::proxy_config::ProxyConfig;
use std::sync::OnceLock;
static START: OnceLock<ProxyConfig> = OnceLock::new();
pub(crate) fn prepare(profile: &std::path::Path) {
    let _ = START.set(lite_home::read(profile).proxy);
}
pub(super) fn active() -> &'static ProxyConfig {
    START.get_or_init(ProxyConfig::default)
}
pub(crate) fn configure(cmd: &CommandLine) {
    for (name, value) in active().flags() {
        let key = CefString::from(name);
        if let Some(uri) = value {
            cmd.remove_switch(Some(&key));
            cmd.append_switch_with_value(Some(&key), Some(&CefString::from(uri.as_str())));
        } else if cmd.has_switch(Some(&key)) == 0 {
            cmd.append_switch(Some(&key));
        }
    }
}

#[derive(Default)]
struct Editor {
    lamp: Option<LabelButton>,
    generation: u64,
    enabled: bool,
    fields: Vec<Textfield>,
    status: Option<LabelButton>,
}
type Ui = Shared<RefCell<Editor>>;
fn toggle(on: bool) -> &'static str {
    if on {
        "☑  Использовать SOCKS5-прокси"
    } else {
        "☐  Использовать SOCKS5-прокси"
    }
}
fn apply(state: &State, ui: &Editor) -> &'static str {
    let field = |i: usize| CefString::from(&ui.fields[i].text()).to_string();
    let Some(proxy) = ProxyConfig::parse(ui.enabled, &field(0), &field(1)) else {
        return "Проверьте хост без схемы и порт от 1 до 65535";
    };
    let mut d = state.borrow_mut();
    if d.private {
        return "Изменения доступны в обычном окне";
    }
    let mut next = d.appearance.clone();
    next.proxy = proxy;
    if lite_home::save(&d.profile, &next).is_err() {
        return "Не удалось записать appearance.json";
    }
    let pending = active().pending(&next.proxy).is_some();
    d.appearance = next;
    if pending {
        "Сохранено. Перезапустите браузер."
    } else {
        "Сохранено. Перезапуск не требуется."
    }
}
// A successful greeting verifies only the configured SOCKS endpoint.
fn greet(stream: &mut (impl std::io::Read + std::io::Write)) -> std::io::Result<bool> {
    stream.write_all(&[5, 1, 0])?;
    let mut reply = [0; 2];
    stream.read_exact(&mut reply)?;
    Ok(reply == [5, 0])
}
fn probe(cfg: &ProxyConfig) -> bool {
    use std::net::{TcpStream,ToSocketAddrs};
    use std::time::Duration;
    let timeout=Duration::from_millis(1200);
    let Ok(addrs)=(cfg.host.as_str(),cfg.port).to_socket_addrs() else {return false};
    for addr in addrs.take(3) {
        if let Ok(mut socket)=TcpStream::connect_timeout(&addr,timeout) {
            if socket.set_read_timeout(Some(timeout)).is_ok() &&
                socket.set_write_timeout(Some(timeout)).is_ok() &&
                greet(&mut socket).unwrap_or(false) { return true; }
        }
    }
    false
}
fn lamp(b:&LabelButton,txt:&str,color:u32){
    label_text(b,txt);
    b.set_text_color(ButtonState::DISABLED,color);
}
wrap_task! {struct ProbeAgain{ui:Weak<RefCell<Editor>>,generation:u64,light:bool}
impl Task{fn execute(&self){
    let Some(ui)=self.ui.upgrade() else{return};
    let current={
        let u=ui.borrow();
        u.generation==self.generation && u.lamp.as_ref().is_some_and(|b|b.is_drawn()!=0)
    };
    if current{check(&ui,self.light)}
}}}
wrap_task! {struct ProbeTick{ui:Weak<RefCell<Editor>>,generation:u64,answer:std::sync::Arc<std::sync::atomic::AtomicU8>,start:Instant,light:bool}
impl Task{fn execute(&self){
    let Some(ui)=self.ui.upgrade() else{return};
    let u=ui.borrow();
    if u.generation!=self.generation{return}
    let Some(b)=&u.lamp else{return};
    let state=self.answer.load(std::sync::atomic::Ordering::Relaxed);
    if state==0 && self.start.elapsed().as_secs()<5 {
        let mut tick=ProbeTick::new(self.ui.clone(),self.generation,self.answer.clone(),self.start,self.light);
        post_delayed_task(ThreadId::UI,Some(&mut tick),120);
        return;
    }
    let mut again=ProbeAgain::new(self.ui.clone(),self.generation,self.light);
    post_delayed_task(ThreadId::UI,Some(&mut again),15000);
    if state==1{
        lamp(b,"●  SOCKS5 отвечает",if self.light{0xff136643}else{0xff61dfac});
    }else{
        lamp(b,"●  Нет ответа SOCKS5",if self.light{0xffa51a30}else{0xffff8890});
    }
}}}
type Reply = std::sync::Arc<std::sync::atomic::AtomicU8>;
thread_local! {
    static EDITOR: RefCell<Weak<RefCell<Editor>>> = RefCell::new(Weak::new());
    static LAST: RefCell<Option<(Instant, Reply)>> = const { RefCell::new(None) };
}
// Both consumers run on CEF's UI thread. Only the socket worker sees the atomic.
fn begin_probe()->Reply {
    let answer=std::sync::Arc::new(std::sync::atomic::AtomicU8::new(0));
    let worker=answer.clone();
    let _=std::thread::Builder::new().name("proxy-check".into()).spawn(move||{
        worker.store(if probe(active()){1}else{2},std::sync::atomic::Ordering::Relaxed);
    });
    LAST.with(|slot| *slot.borrow_mut() = Some((Instant::now(),answer.clone())));
    answer
}

pub(super) fn panel_result()->Option<bool>{
    if !active().enabled {return None}
    let last=LAST.with(|slot|slot.borrow().clone());
    if let Some((start,answer))=last {
        // The visible dialog already owns its refresh timer.
        let dialog=EDITOR.with(|slot|slot.borrow().upgrade()).is_some_and(|ui|
            ui.borrow().lamp.as_ref().is_some_and(|b|b.is_drawn()!=0));
        if start.elapsed().as_secs()<15 || dialog {
            return match answer.load(std::sync::atomic::Ordering::Relaxed) {
                1=>Some(true), 2=>Some(false), _ if start.elapsed().as_secs()>=5=>Some(false), _=>None,
            }
        }
    }
    begin_probe();
    None
}

fn check(ui:&Ui,light:bool){
    if !active().enabled{return}
    let mut u=ui.borrow_mut();
    u.generation+=1;
    if let Some(b)=&u.lamp{lamp(b,"●  Проверяем SOCKS5…",if light{0xff875600}else{0xffffcd73});}
    EDITOR.with(|slot|*slot.borrow_mut()=Shared::downgrade(ui));
    let answer=begin_probe();
    let mut tick=ProbeTick::new(Shared::downgrade(ui),u.generation,answer,Instant::now(),light);
    post_delayed_task(ThreadId::UI,Some(&mut tick),120);
}
wrap_button_delegate! {struct Choice{state:Weak<RefCell<Shell>>,ui:Weak<RefCell<Editor>>,i:usize}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:match self.i{5=>260,6=>160,1|2=>180,3=>80,_=>458},height:32}}}
impl ButtonDelegate{fn on_button_pressed(&self,b:Option<&mut Button>){
 let(Some(ui),Some(s),Some(b))=(self.ui.upgrade(),self.state.upgrade(),b)else{return};
 if self.i==6{check(&ui,s.borrow().appearance.theme.light());return}
 if self.i==2{if let Some(w)=b.window(){w.close();}return}
 let mut u=ui.borrow_mut();
 let msg=if self.i==0{
 u.enabled=!u.enabled;
 if let Some(label)=b.as_label_button(){label_text(&label,toggle(u.enabled));}
 "Нажмите «Применить», чтобы сохранить"
 }else{apply(&s,&u)};
 if let Some(status)=&u.status{label_text(status,msg);}
}}}
wrap_window_delegate! {struct ProxyDialog{state:State,ui:Ui}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:500,height:370}}}
impl PanelDelegate{}
impl WindowDelegate{
 fn parent_window(&self,_w:Option<&mut Window>,menu:Option<&mut i32>,activate:Option<&mut i32>)->Option<Window>{
 if let Some(v)=menu{*v=0}if let Some(v)=activate{*v=1}self.state.borrow().window.clone()
 }
 fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}
 fn can_close(&self,_w:Option<&mut Window>)->i32{1}
 fn can_resize(&self,_w:Option<&mut Window>)->i32{0}
 fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
 fn on_accelerator(&self,w:Option<&mut Window>,id:i32)->i32{if id==2{if let Some(w)=w{w.close();}return 1}0}
 fn on_window_created(&self,w:Option<&mut Window>){
 let Some(w)=w else{return};
 let p=self.state.borrow().appearance.clone();
 let private=self.state.borrow().private;
 let bg=design::colors(&p).0;
 design::window_icon(w);design::window_frame(w,&p);
 w.set_title(Some(&CefString::from("Обход ТСПУ · Настройки прокси")));
 w.set_background_color(bg);w.set_to_box_layout(Some(&box_settings(false)));
 let row=||{let bar=make_bar(44);bar.set_background_color(bg);w.add_child_view(Some(&mut View::from(&bar)));bar};
 let button=|bar:&Panel,i:usize,title:&str|{
 let mut handler=Choice::new(Shared::downgrade(&self.state),Shared::downgrade(&self.ui),i);
 let b=label_button_create(Some(&mut handler),Some(&CefString::from(title))).unwrap();
 design::button(&b,&p,i==1);
 b.set_enabled((i==2||(i==6&&active().enabled)||(!private&&i<2)).into());
 b.set_tooltip_text(Some(&CefString::from(title)));
 bar.add_child_view(Some(&mut View::from(&b)));b
 };
 let now=active().server().unwrap_or_else(||"отключён".into());
 button(&row(),4,&format!("Сейчас · {now}"));
 button(&row(),0,toggle(p.proxy.enabled));
 for (title,value)in [("Хост",p.proxy.host.clone()),("Порт",p.proxy.port.to_string())]{
 let bar=row();button(&bar,3,title);
 let f=textfield_create(None).unwrap();
 f.set_text(Some(&CefString::from(value.as_str())));
 f.set_accessible_name(Some(&CefString::from(title)));
 f.set_font_list(Some(&CefString::from(p.theme.font())));
 f.set_background_color(design::colors(&p).2);f.apply_text_color(design::colors(&p).1,None);
 f.set_enabled((!private).into());
 bar.add_child_view(Some(&mut View::from(&f)));
 bar.get_layout().unwrap().as_box_layout().unwrap().set_flex_for_view(Some(&mut View::from(&f)),1);
 self.ui.borrow_mut().fields.push(f);
 }
 button(&row(),4,"SOCKS5 без логина и пароля · хост без схемы");
 let msg=if private{"Откройте настройки в обычном окне"}else if active().pending(&p.proxy).is_some(){"Ожидается перезапуск"}else{"Сохранённые настройки уже применены"};
 self.ui.borrow_mut().status=Some(button(&row(),4,msg));
 let bar=row();button(&bar,1,"Применить");button(&bar,2,"Закрыть");
 let test=row();
 let lamp=button(&test,5,"○  Прокси выключен");
 lamp.set_tooltip_text(Some(&CefString::from("Проверка каждые 15 секунд при открытом окне. Ответ SOCKS5 не гарантирует доступ к сайтам.")));
 self.ui.borrow_mut().lamp=Some(lamp);
 button(&test,6,"Проверить снова");
 check(&self.ui,p.theme.light());
 w.set_accelerator(2,27,0,0,0,1);w.show();
 }
}}
pub(super) fn open(s: &State) {
    let ui = Shared::new(RefCell::new(Editor {
        enabled: s.borrow().appearance.proxy.enabled,
        ..Default::default()
    }));
    let mut d = ProxyDialog::new(s.clone(), ui);
    window_create_top_level(Some(&mut d));
}
