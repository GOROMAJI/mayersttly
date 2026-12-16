//! Narrow media-only IPC. The callable bridge exists only in our bundled home document.
use cef::*;
pub fn trusted(value:&str)->bool{
 let Some(path)=std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.join("assets/home.html")))else{return false};
 let Ok(expected)=url::Url::from_file_path(path)else{return false};let Ok(mut actual)=url::Url::parse(value)else{return false};actual.set_query(None);actual.set_fragment(None);actual==expected
}
fn eval(ctx:&V8Context,code:&str)->String{let mut result=None;let mut error=None;if ctx.eval(Some(&CefString::from(code)),None,0,Some(&mut result),Some(&mut error))!=0{if let Some(v)=result{if v.is_string()!=0{return CefString::from(&v.string_value()).to_string()}}}String::new()}
pub fn context(frame:Option<&mut Frame>,context:Option<&mut V8Context>){let(Some(f),Some(ctx))=(frame,context)else{return};if f.is_main()==0{return}let url=CefString::from(&f.url()).to_string();
 super::protection_renderer::context(f,ctx);
 if trusted(&url){if let Some(global)=ctx.global(){let mut handler=PlayerBridge::new();if let Some(mut function)=v8_value_create_function(Some(&CefString::from("mayerPlayer")),Some(&mut handler)){global.set_value_bykey(Some(&CefString::from("mayerPlayer")),Some(&mut function),V8Propertyattribute::from(cef::sys::cef_v8_propertyattribute_t::V8_PROPERTY_ATTRIBUTE_READONLY));}}}
 else if url::Url::parse(&url).map(|u|matches!(u.scheme(),"https"|"http")).unwrap_or(false){eval(ctx,include_str!("media_probe.js"));}
}
wrap_v8_handler!{struct PlayerBridge{}impl V8Handler{fn execute(&self,_name:Option<&CefString>,_object:Option<&mut V8Value>,arguments:Option<&[Option<V8Value>]>,_retval:Option<&mut Option<V8Value>>,_exception:Option<&mut CefString>)->i32{
 let Some(f)=v8_context_get_current_context().and_then(|c|c.frame())else{return 1};if !trusted(&CefString::from(&f.url()).to_string())||f.is_main()==0{return 1}let Some(a)=arguments else{return 1};let action=a.first().and_then(|v|v.as_ref()).map(|v|CefString::from(&v.string_value()).to_string()).unwrap_or_default();if !matches!(action.as_str(),"snapshot"|"toggle"|"previous"|"next"|"open"){return 1}let id=a.get(1).and_then(|v|v.as_ref()).map(|v|v.int_value()).unwrap_or(0);
 if let Some(mut message)=process_message_create(Some(&CefString::from("mayer.player.control"))){if let Some(args)=message.argument_list(){args.set_string(0,Some(&CefString::from(action.as_str())));args.set_int(1,id);f.send_process_message(ProcessId::BROWSER,Some(&mut message));}}1
}}}
pub fn message(frame:&Frame,source:ProcessId,message:&ProcessMessage)->bool{
 if super::scroll_renderer::message(frame,source,message){return true}
 if source!=ProcessId::BROWSER||frame.is_main()==0||CefString::from(&message.name()).to_string()!="mayer.player.probe"{return false}let Some(args)=message.argument_list()else{return true};let expected=CefString::from(&args.string(0)).to_string();let action=CefString::from(&args.string(1)).to_string();let token=args.int(2);let url=CefString::from(&frame.url()).to_string();let mut result=String::new();
 if expected==url && trusted(&url) && matches!(action.as_str(),"game-on"|"game-off"|"eco-on") {
    if let Some(ctx)=frame.v8_context() {
        if ctx.enter()!=0 {
            eval(&ctx, if action=="eco-on" {"window.mayerGameMode?.(false,true)"} else if action=="game-on" {"window.mayerGameMode?.(true)"} else {"window.mayerGameMode?.(false)"});
            ctx.exit();
        }
    }
    return true
 }
 if expected==url&&url::Url::parse(&url).map(|u|matches!(u.scheme(),"http"|"https")).unwrap_or(false)&&matches!(action.as_str(),"snapshot"|"toggle"|"previous"|"next"){if let Some(ctx)=frame.v8_context(){if ctx.enter()!=0{let code=format!("window.__mayerMediaProbe?.({})||''",serde_json::to_string(&action).unwrap());result=eval(&ctx,&code);ctx.exit();}}}
 if result.len()>8192{result.clear()}
 if action=="snapshot"{if let Some(mut reply)=process_message_create(Some(&CefString::from("mayer.player.reply"))){if let Some(a)=reply.argument_list(){a.set_int(0,token);a.set_string(1,Some(&CefString::from(result.as_str())));frame.send_process_message(ProcessId::BROWSER,Some(&mut reply));}}}true
}
