//! Rust port of the [`cefsimple`](https://github.com/chromiumembedded/cef/tree/master/tests/cefsimple) example.

use cef::*;

pub mod resources;
pub mod simple_app;
pub mod simple_handler;
pub mod shell;
pub mod security;
pub mod startup;
mod diagnostics;
#[allow(dead_code)] // History API for the next monitoring consumer.
pub mod resource_monitor;
pub mod resource_governor;
mod resource_profiles;
mod memory_budget;
mod power_state;
mod tab_lifecycle;
mod manual_discard;
mod scroll_renderer;
mod protection_renderer;
mod resource_sampler;
pub mod credential_renderer;

#[cfg(target_os = "macos")]
pub type Library = library_loader::LibraryLoader;

#[cfg(not(target_os = "macos"))]
pub struct Library;

#[allow(dead_code)]
pub fn load_cef() -> Library {
    #[cfg(target_os = "macos")]
    let library = {
        let loader = library_loader::LibraryLoader::new(&std::env::current_exe().unwrap(), false);
        assert!(loader.load());
        loader
    };
    #[cfg(not(target_os = "macos"))]
    let library = Library;

    // Initialize the CEF API version.
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);

    #[cfg(target_os = "macos")]
    crate::mac::setup_simple_application();

    library
}

#[allow(dead_code)]
pub fn run_main(main_args: &MainArgs, cmd_line: &CommandLine, sandbox_info: *mut u8) {
    let switch = CefString::from("type");
    let is_browser_process = cmd_line.has_switch(Some(&switch)) != 1;
    if is_browser_process {startup::configure(cmd_line);}

    let mut app = simple_app::SimpleApp::new();
    let ret = execute_process(Some(main_args), Some(&mut app), sandbox_info);
    if is_browser_process {startup::record("execute_process_returned");}

    if is_browser_process {
        println!("launch browser process");
        assert_eq!(ret, -1, "cannot execute browser process");
    } else {
        let process_type = CefString::from(&cmd_line.switch_value(Some(&switch)));
        println!("launch process {process_type}");
        assert!(ret >= 0, "cannot execute non-browser process");
        // non-browser process does not initialize cef
        return;
    }

    let exe_dir = std::env::current_exe().unwrap().parent().unwrap().to_owned();
    let profile=security::profile_path(cmd_line);
    if let Err(e)=security::validate_profile(&profile,&exe_dir){security::fail(&e);}
    if let Err(e)=security::preflight(&exe_dir){security::fail(&e);}
    startup::record("preflight_complete");
    let _=resource_profiles::engine_flags::START.set(resource_profiles::ProfileSettings::load(&profile));
    let _=resource_profiles::engine_flags::ISOLATION_REQUEST.set(shell::isolation_requested(&profile));
    shell::proxy_ui::prepare(&profile);
    let settings = Settings {
        no_sandbox: 0,
        root_cache_path: CefString::from(profile.to_string_lossy().as_ref()),
        cache_path: CefString::from(profile.join("Default").to_string_lossy().as_ref()),
        log_file: CefString::from(profile.join("cef.log").to_string_lossy().as_ref()),
        ..Default::default()
    };
    startup::record("initialize_enter");
    assert_eq!(
        initialize(
            Some(main_args),
            Some(&settings),
            Some(&mut app),
            sandbox_info,
        ),
        1
    );
    startup::record("initialize_returned");

    #[cfg(target_os = "macos")]
    let _delegate = crate::mac::setup_simple_app_delegate();

    startup::record("message_loop_enter");
    run_message_loop();
    startup::record("message_loop_returned");
    shell::finish_import();

    shutdown();
    startup::record("shutdown_complete");
}

pub mod media_renderer;
