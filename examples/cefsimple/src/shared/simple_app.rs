use cef::*;
wrap_app! {
    pub struct SimpleApp;
    impl App {
        fn render_process_handler(&self)->Option<RenderProcessHandler>{Some(super::credential_renderer::CredentialsRenderer::new())}
        fn on_before_command_line_processing(&self,_process_type:Option<&CefString>,command_line:Option<&mut CommandLine>){if let Some(cmd)=command_line{if _process_type.map(|t|t.to_string().is_empty()).unwrap_or(true){super::security::configure(cmd);}else{super::security::child(cmd);}}}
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
