//! Opt-in local startup diagnostics. Never records URLs, page text or profile data.
use std::{io::Write, path::PathBuf, sync::OnceLock, time::{Instant, SystemTime, UNIX_EPOCH}};
static TRACE: OnceLock<Option<(PathBuf, Instant)>> = OnceLock::new();

pub fn configure(cmd: &cef::CommandLine) {
    use cef::{CefString, ImplCommandLine};
    let path=CefString::from(&cmd.switch_value(Some(&CefString::from("velocity-startup-check")))).to_string();
    let _=TRACE.set(if path.is_empty(){None}else{Some((PathBuf::from(path),Instant::now()))});
    if CefString::from(&cmd.switch_value(Some(&CefString::from("velocity-diagnostics")))).to_string()=="1" && matches!(TRACE.get(), Some(Some(_))) {
        super::diagnostics::enable();
    }
    record("entry");
}
pub fn record(stage: &str) {
    let Some(Some((path,start)))=TRACE.get() else{return};
    let mut value=serde_json::json!({"pid":std::process::id(),"stage":stage,"elapsed_ms":start.elapsed().as_secs_f64()*1000.0,"epoch_ms":SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()});
    if super::diagnostics::enabled() && matches!(stage, "window_ready" | "shutdown_complete") {
        value["counters"] = serde_json::json!(super::diagnostics::snapshot().into_iter().collect::<std::collections::BTreeMap<_,_>>());
        value["counters"]["battery_percent"] = serde_json::json!(super::diagnostics::battery_percent());
    }
    if let Ok(mut file)=std::fs::OpenOptions::new().create(true).append(true).open(path){let _=writeln!(file,"{value}");}
}
