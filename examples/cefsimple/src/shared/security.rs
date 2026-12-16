//! Windows runtime preflight. Package access is read/execute; user data stays outside.
use super::*;
use std::path::{Path,PathBuf};
const REQUIRED:&[&str]=&["NetworkServiceSandbox","RendererAppContainer"];
pub fn fail(message:&str)->! {
    eprintln!("Velocity security preflight: {message}");
    #[cfg(windows)]
    if !std::env::args().any(|a|a.starts_with("--type=") || (a.starts_with("--velocity-")&&a.contains("check"))){
        use std::os::windows::ffi::OsStrExt;
        let text=std::ffi::OsStr::new(&format!("Браузер не запущен: {message}\nПовторите подготовку runtime через packaging/Prepare-Runtime.ps1.")).encode_wide().chain(Some(0)).collect::<Vec<_>>();
        let title="Velocity — проверка безопасности\0".encode_utf16().collect::<Vec<_>>();
        unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(),text.as_ptr(),title.as_ptr(),0x10);}
    }
    std::process::exit(78)
}
pub fn profile_path(cmd:&CommandLine)->PathBuf{
    let value=CefString::from(&cmd.switch_value(Some(&CefString::from("velocity-profile")))).to_string();
    if value.is_empty(){std::env::current_exe().unwrap().parent().unwrap().parent().unwrap().join("user-data")}else{PathBuf::from(value)}
}
pub fn validate_profile(profile:&Path,runtime:&Path)->Result<(),String>{
    if !profile.is_absolute(){return Err("Profile path must be absolute".into())}
    std::fs::create_dir_all(profile).map_err(|e|e.to_string())?;
    let p=profile.canonicalize().map_err(|e|e.to_string())?.to_string_lossy().to_lowercase();
    let r=runtime.canonicalize().map_err(|e|e.to_string())?.to_string_lossy().to_lowercase();
    if p==r || p.starts_with(&(r+"\\")){return Err("Profile must be outside the public runtime directory".into())}Ok(())
}
pub fn configure(cmd:&CommandLine){
    for name in ["no-sandbox","single-process","disable-web-security","ignore-certificate-errors","enable-media-stream","use-fake-ui-for-media-stream"]{
        if cmd.has_switch(Some(&CefString::from(name)))!=0{fail(&format!("Unsafe command-line switch: --{name}"));}
    }
    let disabled=CefString::from(&cmd.switch_value(Some(&CefString::from("disable-features")))).to_string();
    if disabled.split(',').any(|v|REQUIRED.iter().any(|r|v.split([':', '<']).next()==Some(*r))){fail("Required sandbox feature is disabled");}
    let value=CefString::from(&cmd.switch_value(Some(&CefString::from("enable-features")))).to_string();
    let mut features=value.split(',').filter(|v|!v.is_empty()).map(str::to_string).collect::<Vec<_>>();
    if features.iter().any(|v|v.split([':', '<']).next()==Some("NetworkServiceInProcess")){fail("Network service must be out of process");}
    for required in REQUIRED{if !features.iter().any(|v|v.split([':', '<']).next()==Some(*required)){features.push((*required).into());}}
    cmd.remove_switch(Some(&CefString::from("enable-features")));
    cmd.append_switch_with_value(Some(&CefString::from("enable-features")),Some(&CefString::from(features.join(",").as_str())));
}
pub fn child(cmd:&CommandLine){
    let kind=CefString::from(&cmd.switch_value(Some(&CefString::from("utility-sub-type")))).to_string();
    if kind=="network.mojom.NetworkService"{
        let sandbox=CefString::from(&cmd.switch_value(Some(&CefString::from("service-sandbox-type")))).to_string();
        if sandbox!="network" || cmd.has_switch(Some(&CefString::from("no-sandbox")))!=0{fail("CEF attempted to launch Network Service without its sandbox");}
    }
}
#[cfg(windows)]
pub fn preflight(runtime:&Path)->Result<(),String>{
    use std::{ffi::c_void,os::windows::ffi::OsStrExt,ptr};
    use windows_sys::Win32::{Foundation::LocalFree,Security::{Authorization::{GetNamedSecurityInfoW,ConvertStringSidToSidW,SE_FILE_OBJECT},GetAce,EqualSid,ACCESS_ALLOWED_ACE,ACCESS_DENIED_ACE,ACL}};
    unsafe fn readable(path:&Path)->Result<(),String>{unsafe{
        let wide=path.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();let mut acl:*mut ACL=ptr::null_mut();let mut descriptor:*mut c_void=ptr::null_mut();
        if GetNamedSecurityInfoW(wide.as_ptr(),SE_FILE_OBJECT,4,ptr::null_mut(),ptr::null_mut(),&mut acl,ptr::null_mut(),&mut descriptor)!=0 || acl.is_null(){return Err(format!("Cannot read ACL: {}",path.display()));}
        let result=(||{for sid_text in ["S-1-15-2-1\0","S-1-15-2-2\0"]{
            let wide=sid_text.encode_utf16().collect::<Vec<_>>();let mut sid:*mut c_void=ptr::null_mut();if ConvertStringSidToSidW(wide.as_ptr(),&mut sid)==0{return Err("Cannot construct package SID".into());}
            let mut allow=false;let mut deny=false;
            for i in 0..(*acl).AceCount as u32{let mut ace:*mut c_void=ptr::null_mut();if GetAce(acl,i,&mut ace)==0{continue}let entry=&*(ace as *const ACCESS_ALLOWED_ACE);if entry.Header.AceFlags&8!=0{continue}
                if matches!(entry.Header.AceType,0|1) && EqualSid(sid,(&entry.SidStart as *const u32).cast_mut().cast())!=0{
                    if entry.Header.AceType==0{allow|=entry.Mask&0x1200a9==0x1200a9;deny|=entry.Mask&0xd0116!=0;}else{let entry=&*(ace as *const ACCESS_DENIED_ACE);deny|=entry.Mask&0x1200a9!=0;}
                }
            }
            LocalFree(sid);if !allow||deny{return Err(format!("Read/execute-only package ACL missing or unsafe: {}",path.display()));}
        }Ok(())})();LocalFree(descriptor);result
    }}
    fn walk(path:&Path)->Result<(),String>{if path.symlink_metadata().map_err(|e|e.to_string())?.file_type().is_symlink(){return Err("Runtime must not contain links".into())}unsafe{readable(path)?;}if path.is_dir(){for entry in std::fs::read_dir(path).map_err(|e|e.to_string())?{walk(&entry.map_err(|e|e.to_string())?.path())?;}}Ok(())}
    walk(runtime)
}
#[cfg(not(windows))]pub fn preflight(_runtime:&Path)->Result<(),String>{Ok(())}
