//! Browser-initiated main-frame observation via the existing ProcessMessage path.
use cef::*;
use std::cell::Cell;
use std::time::Instant;

wrap_v8_handler! {struct ScrollReport{token:i32,last:Cell<Option<Instant>>}impl V8Handler{
fn execute(&self,_name:Option<&CefString>,_object:Option<&mut V8Value>,args:Option<&[Option<V8Value>]>,_retval:Option<&mut Option<V8Value>>,_exception:Option<&mut CefString>)->i32{
    let Some([Some(y),Some(spa)])=args else{return 1};
    if y.is_int()==0 || spa.is_bool()==0 || y.int_value()<0{return 1}
    if self.last.get().is_some_and(|t|t.elapsed().as_millis()<450){return 1}
    let Some(f)=v8_context_get_current_context().and_then(|c|c.frame()) else{return 1};
    if f.is_main()==0{return 1}
    self.last.set(Some(Instant::now()));
    if let Some(mut msg)=process_message_create(Some(&CefString::from("mayer.scroll.report"))){
        if let Some(a)=msg.argument_list(){
            a.set_int(0,self.token);
            a.set_int(1,y.int_value());
            a.set_bool(2,spa.bool_value());
            f.send_process_message(ProcessId::BROWSER,Some(&mut msg));
        }
    }
    1
}}}
pub fn message(frame: &Frame, source: ProcessId, message: &ProcessMessage) -> bool {
    if source != ProcessId::BROWSER
        || frame.is_main() == 0
        || CefString::from(&message.name()).to_string() != "mayer.scroll.install"
    {
        return false;
    }
    let Some(a) = message.argument_list() else {
        return true;
    };
    let url = CefString::from(&frame.url()).to_string();
    if !(url.starts_with("https://") || url.starts_with("http://"))
        || CefString::from(&a.string(2)).to_string() != url
    {
        return true;
    }
    let Some(ctx) = frame.v8_context() else {
        return true;
    };
    if ctx.enter() == 0 {
        return true;
    }
    let mut fun = None;
    let mut error = None;
    if ctx.eval(
        Some(&CefString::from(include_str!("scroll_tracker.js"))),
        None,
        0,
        Some(&mut fun),
        Some(&mut error),
    ) != 0
    {
        if let Some(fun) = fun {
            let mut handler = ScrollReport::new(a.int(0), Cell::new(None));
            let args = [
                v8_value_create_function(
                    Some(&CefString::from("scrollReport")),
                    Some(&mut handler),
                ),
                v8_value_create_int(a.int(1)),
            ];
            fun.execute_function(None, Some(&args));
        }
    }
    ctx.exit();
    true
}
