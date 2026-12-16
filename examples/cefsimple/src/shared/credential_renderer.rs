//! Browser-initiated renderer IPC only. No page API, credential literals or submission.
use cef::*;
use zeroize::Zeroizing;
const FORM: &str = r#"const visible=e=>e instanceof HTMLInputElement&&!e.disabled&&!e.readOnly&&e.getClientRects().length&&getComputedStyle(e).visibility!=='hidden';const ps=[...document.querySelectorAll('input[type=password]')].filter(e=>visible(e)&&!e.autocomplete.includes('new-password'));let active=document.activeElement;let choices=active&&active.form?ps.filter(p=>p.form===active.form):ps;let p=active&&choices.includes(active)?active:choices.length===1?choices[0]:null;if(!p)return '';let f=p.form;if(f&&(new URL(f.action,location.href).origin!==location.origin||f.method.toLowerCase()!=='post'))return '';let inputs=[...(f||document).querySelectorAll('input')].filter(e=>visible(e)&&['text','email','tel'].includes(e.type)&&Boolean(e.compareDocumentPosition(p)&Node.DOCUMENT_POSITION_FOLLOWING));let u=inputs.find(e=>e.autocomplete==='username')||inputs.at(-1);"#;
fn code(fill: bool) -> String {
    let body = if fill {
        r#"const set=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set;if(u)set.call(u,user);set.call(p,secret);for(const e of [u,p].filter(Boolean)){e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}));}return 'filled';"#
    } else {
        r#"if(!p.value||p.value.length>4096||(u&&u.value.length>1024))return '';return JSON.stringify({username:u?u.value:'',password:p.value});"#
    };
    format!(
        "(function(expected,user,secret){{if(location.href!==expected)return '';{FORM}{body}}})"
    )
}
wrap_render_process_handler! {pub struct CredentialsRenderer{}impl RenderProcessHandler{
fn on_context_created(&self,_browser:Option<&mut Browser>,frame:Option<&mut Frame>,context:Option<&mut V8Context>){super::media_renderer::context(frame,context);}

fn on_process_message_received(&self,_browser:Option<&mut Browser>,frame:Option<&mut Frame>,source:ProcessId,message:Option<&mut ProcessMessage>)->i32{let(Some(f),Some(m))=(frame,message)else{return 0};if super::media_renderer::message(f,source,m){return 1}if source!=ProcessId::BROWSER||f.is_main()==0||CefString::from(&m.name()).to_string()!="mayer.vault.request"{return 0}let Some(a)=m.argument_list()else{return 1};let token=CefString::from(&a.string(0)).to_string();let expected=CefString::from(&a.string(1)).to_string();let fill=a.bool(2)!=0;let mut result=Zeroizing::new(String::new());if token.len()<64&&expected.len()<8192&&CefString::from(&f.url()).to_string()==expected{if let Some(ctx)=f.v8_context(){if ctx.enter()!=0{let mut fun=None;let mut exception=None;if ctx.eval(Some(&CefString::from(code(fill).as_str())),None,0,Some(&mut fun),Some(&mut exception))!=0{if let Some(fun)=fun{let args=[v8_value_create_string(Some(&CefString::from(expected.as_str()))),v8_value_create_string(Some(&CefString::from(&a.string(3)))),v8_value_create_string(Some(&CefString::from(&a.string(4))))];if let Some(v)=fun.execute_function(None,Some(&args)){if v.is_string()!=0{*result=CefString::from(&v.string_value()).to_string();}}}}ctx.exit();}}}if result.len()>16384{result.clear();}if let Some(mut reply)=process_message_create(Some(&CefString::from("mayer.vault.reply"))){if let Some(args)=reply.argument_list(){args.set_string(0,Some(&CefString::from(token.as_str())));args.set_string(1,Some(&CefString::from(result.as_str())));f.send_process_message(ProcessId::BROWSER,Some(&mut reply));}}1}
}}
