use cef::*;
wrap_app! {
    pub struct SimpleApp;
    impl App {
        fn render_process_handler(&self)->Option<RenderProcessHandler>{Some(super::credential_renderer::CredentialsRenderer::new())}
        fn on_before_command_line_processing(&self,_process_type:Option<&CefString>,command_line:Option<&mut CommandLine>){if let Some(cmd)=command_line{if _process_type.map(|t|t.to_string().is_empty()).unwrap_or(true){super::security::configure(cmd);configure_engine(cmd);super::shell::proxy_ui::configure(cmd);}else{super::security::child(cmd);}}}
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(ShellProcess::new())
        }
    }
}
wrap_browser_process_handler! {
    struct ShellProcess;
    impl BrowserProcessHandler {
        fn on_before_child_process_launch(&self,command_line:Option<&mut CommandLine>){if let Some(cmd)=command_line{super::security::child(cmd);}}
        fn on_context_initialized(&self) { super::startup::record("context_initialized");super::shell::launch(); }
    }
}

fn configure_engine(cmd:&CommandLine){
 use super::resource_profiles::engine_flags::{START,ACTIVE,Applied,switches};
 let Some(cfg)=START.get() else{return};
 let read=|name:&str|CefString::from(&cmd.switch_value(Some(&CefString::from(name)))).to_string();
 use super::resource_profiles::engine_flags as flags;
 let current=read("disable-features");
 let (limit,cache)=switches(*cfg,&current);
 let (opt_out,features)=flags::isolation_plan(flags::ISOLATION_REQUEST.get()==Some(&true),&current,cache);
 let key=CefString::from(flags::OPT_OUT);
 if opt_out && cmd.has_switch(Some(&key))==0 { cmd.append_switch(Some(&key)); }
 for (name,value) in [("renderer-process-limit",limit),("disable-features",features)]{
 if let Some(value)=value{
 let key=CefString::from(name);
 cmd.remove_switch(Some(&key));
 cmd.append_switch_with_value(Some(&key),Some(&CefString::from(value.as_str())));
 }
 }
 let _=flags::ISOLATION_ACTIVE.set(flags::applied_isolation(cmd.has_switch(Some(&key))!=0,&read("disable-features")));
 let _=ACTIVE.set(Applied::read(&read("renderer-process-limit"),&read("disable-features"),cfg.renderer_process_limit>0));
}
