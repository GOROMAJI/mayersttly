use cef::*;
wrap_v8_handler! {struct ProtectionReport{}impl V8Handler{
fn execute(&self,_name:Option<&CefString>,_object:Option<&mut V8Value>,args:Option<&[Option<V8Value>]>,_retval:Option<&mut Option<V8Value>>,_exception:Option<&mut CefString>)->i32{
 let Some(values)=args else{return 1};
 if values.len()!=5 || !values.iter().all(|v|v.as_ref().is_some_and(|v|v.is_bool()!=0)){return 1}
 let Some(f)=v8_context_get_current_context().and_then(|c|c.frame()) else{return 1};
 if f.is_main()==0{return 1}
 if let Some(mut msg)=process_message_create(Some(&CefString::from("mayer.protection"))){
 if let Some(a)=msg.argument_list(){
 for (i,v) in values.iter().flatten().enumerate(){a.set_bool(i,v.bool_value());}
 f.send_process_message(ProcessId::BROWSER,Some(&mut msg));
 }}
 1
}}}
// Called with an entered context, before page load completes. The callback
// stays in the closure and exposes no browser control API to the page.
pub fn context(f: &Frame, ctx: &V8Context) {
    let url = CefString::from(&f.url()).to_string();
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return;
    }
    let mut fun = None;
    let mut error = None;
    if ctx.eval(
        Some(&CefString::from(include_str!("protection_probe.js"))),
        None,
        0,
        Some(&mut fun),
        Some(&mut error),
    ) != 0
    {
        if let Some(fun) = fun {
            let mut h = ProtectionReport::new();
            if let Some(callback) =
                v8_value_create_function(Some(&CefString::from("reportProtection")), Some(&mut h))
            {
                fun.execute_function(None, Some(&[Some(callback)]));
            }
        }
    }
}
