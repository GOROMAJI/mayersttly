use super::*;
use serde_json::{Value as Json, json};
use std::collections::HashMap;
type Link = Weak<RefCell<Shell>>;
type Done = Box<dyn FnOnce(&State, Json)>;
struct Pending {
    _reg: Registration,
    link: Link,
    done: Done,
}
thread_local! {static CALLS:RefCell<HashMap<(i32,i32),Pending>>=RefCell::new(HashMap::new());}
pub(super) fn notify(s: &State, msg: &str) {
    let (id, open) = {
        let d = s.borrow();
        (d.active, !d.closing)
    };
    if open {
        s.borrow_mut().site.notices.insert(id, msg.into());
        invalidate(s, |u| {
            u.layout = true;
            u.navigation = true;
        });
    }
}
wrap_dev_tools_message_observer! {struct Observer{}impl DevToolsMessageObserver{
 fn on_dev_tools_method_result(&self,b:Option<&mut Browser>,id:i32,ok:i32,result:Option<&[u8]>){
 let Some(b)=b else{return};
 let key=(b.identifier(),id);
 let pending=CALLS.with(|c|c.borrow_mut().remove(&key));
 if let Some(p)=pending{
 let value=if ok!=0{result.filter(|v|v.len()<=96*1024*1024).and_then(|v|serde_json::from_slice(v).ok()).unwrap_or_default()}else{Json::Null};
 let mut task=Deliver::new(Shared::new(RefCell::new(Some((p,value)))));
 post_task(ThreadId::UI,Some(&mut task));
 }
 }
}}
type Answer = Shared<RefCell<Option<(Pending, Json)>>>;
wrap_task! {struct Deliver{answer:Answer}impl Task{fn execute(&self){
 if let Some((p,value))=self.answer.borrow_mut().take()&&let Some(s)=p.link.upgrade()&&!s.borrow().closing{(p.done)(&s,value);}
}}}
wrap_task! {struct Timeout{key:(i32,i32)}impl Task{fn execute(&self){let pending=CALLS.with(|c|c.borrow_mut().remove(&self.key));if let Some(p)=pending&&let Some(s)=p.link.upgrade(){notify(&s,"Нет ответа от страницы");}}}}
pub(super) fn detach(id: i32) {
    CALLS.with(|c| c.borrow_mut().retain(|(bid, _), _| *bid != id));
}
pub(super) fn call(s: &State, method: &str, params: Json, done: impl FnOnce(&State, Json) + 'static) {
    let Some(b) = current(s) else {
        notify(s, "Откройте веб-страницу");
        return;
    };
    for_browser(s,b,method,params,done)
}
pub(super) fn for_browser(s:&State,b:Browser,method:&str,params:Json,done:impl FnOnce(&State,Json)+'static){
    let Some(h) = b.host() else { return };
    let mut observer = Observer::new();
    let Some(reg) = h.add_dev_tools_message_observer(Some(&mut observer)) else {
        notify(s, "Инструменты страницы недоступны");
        return;
    };
    let mut args = parse_json(
        Some(&CefString::from(params.to_string().as_str())),
        JsonParserOptions::RFC,
    )
    .and_then(|v| v.dictionary());
    let id = h.execute_dev_tools_method(0, Some(&CefString::from(method)), args.as_mut());
    if id <= 0 {
        notify(s, "Команда страницы отклонена");
        return;
    }
    let key = (b.identifier(), id);
    CALLS.with(|c| {
        c.borrow_mut().insert(
            key,
            Pending {
                _reg: reg,
                link: Shared::downgrade(s),
                done: Box::new(done),
            },
        )
    });
    let mut t = Timeout::new(key);
    post_delayed_task(ThreadId::UI, Some(&mut t), 95000);
}
fn png(s: &State, params: Json) {
    call(s, "Page.captureScreenshot", params, |s, v| {
        let Some(raw) = v["data"]
            .as_str()
            .and_then(|t| base64_decode(Some(&CefString::from(t))))
        else {
            notify(s, "Не удалось получить PNG");
            return;
        };
        let mut bytes = vec![0; raw.size()];
        let path = wave_data::destination(
            &s.borrow().profile,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
        );
        if raw.data(Some(&mut bytes), 0) == bytes.len()
            && wave_data::save_png(&path, &bytes).is_ok()
        {
            notify(s, &format!("Скриншот сохранён: {}", path.display()))
        } else {
            notify(s, "Не удалось сохранить снимок")
        }
    });
}
pub(super) fn capture(s: &State, area: bool) {
    if !area {
        png(s, json!({"format":"png","fromSurface":true}));
        return;
    }
    let Some(browser) = current(s) else {
        notify(s, "Откройте веб-страницу");
        return;
    };
    let id = browser.identifier();
    let js = r#"new Promise(resolve=>{
 const layer=document.createElement('div'),rect=document.createElement('div');
 layer.style.cssText='position:fixed;inset:0;cursor:crosshair;z-index:2147483647;touch-action:none;background:#10204025';
 rect.style.cssText='position:absolute;outline:2px solid #65defc;background:#65defc24;pointer-events:none';
 layer.append(rect);document.documentElement.append(layer);
 let x,y,box;
 function finish(value){clearTimeout(timer);removeEventListener('keydown',key,true);layer.remove();setTimeout(()=>resolve(value),180);requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(value)))}
 function key(e){if(e.key==='Escape')finish(null)}
 const timer=setTimeout(()=>finish(null),60000);addEventListener('keydown',key,true);
 layer.onpointerdown=e=>{e.preventDefault();x=e.clientX;y=e.clientY;if(layer.hasPointerCapture(e.pointerId)===false&&e.isTrusted)layer.setPointerCapture(e.pointerId)};
 layer.onpointermove=e=>{if(x==null)return;let a=Math.min(x,e.clientX),b=Math.min(y,e.clientY),w=Math.abs(e.clientX-x),h=Math.abs(e.clientY-y);box=[a+scrollX,b+scrollY,w,h];Object.assign(rect.style,{left:a+'px',top:b+'px',width:w+'px',height:h+'px'})};
 layer.onpointerup=()=>finish(box||null);layer.onpointercancel=()=>finish(null)
})"#;
    call(
        s,
        "Runtime.evaluate",
        json!({"expression":js,"awaitPromise":true,"returnByValue":true}),
        move |s, v| {
            if current(s).is_some_and(|b| b.identifier() == id)
                && let Some(clip) = wave_data::clip(&v["result"]["value"])
            {
                png(s, json!({"format":"png","clip":clip}))
            }
        },
    );
}

pub(super) fn reader(s: &State) {
    let (bg, fg, _, _) = s.borrow().appearance.theme.colors();
    let js = wave_data::reader_script(bg, fg);
    call(
        s,
        "Runtime.evaluate",
        json!({"expression":js,"returnByValue":true}),
        |s, v| match wave_data::reader_result(v["result"]["value"].as_str().unwrap_or("")) {
            Ok(true) => diagnostics::hit::reader_mode_count(),
            Ok(false) => (),
            Err(_) => notify(s, "Не удалось выделить текст статьи"),
        },
    )
}
