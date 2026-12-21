use super::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_ICONWARNING, MB_YESNO, MessageBoxW,
};
type Link = Weak<RefCell<Shell>>;
wrap_task! {struct Poll{link:Link,b:LabelButton,last:String}impl Task{fn execute(&self){
 let Some(s)=self.link.upgrade()else{return};if s.borrow().closing||self.b.window().is_none(){return}
 let z=zapret::current();
 let (color,tip)=extras::badge(z.phase(),&z.strategy,z.pid,&z.error);
 if self.last!=tip{
 self.b.set_tooltip_text(Some(&CefString::from(tip.as_str())));
 self.b.set_accessible_name(Some(&CefString::from(tip.as_str())));
 for k in [ButtonState::NORMAL,ButtonState::PRESSED,ButtonState::HOVERED]{self.b.set_text_color(k,color);}
 }
 let mut t=Poll::new(self.link.clone(),self.b.clone(),tip);post_delayed_task(ThreadId::UI,Some(&mut t),1000);
}}}
pub(super) fn install(s: &State, bar: &Panel) {
    if s.borrow().private {
        return;
    }
    let mut d = Control::new(s.clone(), extras::TOOL);
    let Some(b) = label_button_create(Some(&mut d), Some(&CefString::from("● Z"))) else {
        return;
    };
    b.set_id(extras::TOOL);
    bar.add_child_view(Some(&mut View::from(&b)));
    let mut t = Poll::new(Shared::downgrade(s), b, String::new());
    post_task(ThreadId::UI, Some(&mut t));
}
pub(super) fn message(s: &State, title: &str, text: &str, confirm: bool) -> bool {
    let Some(w) = s.borrow().window.clone() else {
        return false;
    };
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<_>>();
    unsafe {
        MessageBoxW(
            w.window_handle().0 as _,
            wide(text).as_ptr(),
            wide(title).as_ptr(),
            if confirm {
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING
            } else {
                MB_ICONINFORMATION
            },
        ) == IDYES
    }
}
type Reply = Shared<std::sync::mpsc::Receiver<String>>;
wrap_task! {struct Wait{link:Link,rx:Reply}impl Task{fn execute(&self){
 let Some(s)=self.link.upgrade()else{return};if s.borrow().closing{return}
 match self.rx.try_recv(){
 Ok(text)=>{message(&s,"Перевод · MyMemory",&text,false);}
 Err(std::sync::mpsc::TryRecvError::Empty)=>{let mut task=Wait::new(self.link.clone(),self.rx.clone());post_delayed_task(ThreadId::UI,Some(&mut task),150);}
 _=>wave::notify(&s,"Ошибка перевода")
 }
}}}
pub(super) fn translate(s: &State) {
    if s.borrow().private {
        wave::notify(s, "Сетевой перевод отключён в приватном окне");
        return;
    }
    wave::call(
        s,
        "Runtime.evaluate",
        serde_json::json!({"expression":"['http:','https:'].includes(location.protocol)?String(window.getSelection()).slice(0,501):''","returnByValue":true}),
        |s, v| {
            let text = v["result"]["value"].as_str().unwrap_or("").trim();
            let path = match extras::translate_path(text) {
                Ok(p) => p,
                Err(e) => return wave::notify(s, e),
            };
            let direction = if path.ends_with("ru%7Cen") {
                "RU → EN"
            } else {
                "EN → RU"
            };
            if !message(
                s,
                "Онлайн-перевод",
                &format!(
                    "{direction} · Отправить этот текст в MyMemory? Сервис может сохранять запросы. Не отправляйте личные данные.\n\n{text}"
                ),
                true,
            ) {
                return;
            }
            diagnostics::hit::translate_count();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let raw = web_get::request(&path, true);
                let _ =
                    tx.send(extras::translated(raw.as_deref().ok()).unwrap_or_else(String::from));
            });
            let mut task = Wait::new(Shared::downgrade(s), Shared::new(rx));
            post_task(ThreadId::UI, Some(&mut task));
        },
    );
}
