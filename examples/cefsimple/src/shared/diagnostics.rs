//! Opt-in browser-process metrics. No URLs, titles, keystrokes or profile data.
use std::{
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::Instant,
};

static ECO_WINDOWS: AtomicU64 = AtomicU64::new(0);
static AUTO_ECO: AtomicBool = AtomicBool::new(false);
static SUPPLY: AtomicU64 = AtomicU64::new(2);
static CHARGE: AtomicU64 = AtomicU64::new(255);
pub(crate) fn power(source:u64, percent:Option<u8>, auto:bool) {
    if !enabled() { return; }
    SUPPLY.store(source,Relaxed);
    CHARGE.store(percent.unwrap_or(255).into(),Relaxed);
    AUTO_ECO.store(auto,Relaxed);
}
pub(crate) fn battery_percent() -> Option<u64> {
    let n=CHARGE.load(Relaxed);
    (n<=100).then_some(n)
}
pub(crate) fn eco_closed() {
    let _=ECO_WINDOWS.try_update(Relaxed, Relaxed, |n| n.checked_sub(1));
}
pub(crate) fn eco_switch(on:bool, automatic:bool) {
    if !enabled() { return; }
    if on {
        ECO_WINDOWS.fetch_add(1,Relaxed);
        hit::eco_mode_enable_count();
        if automatic { hit::eco_mode_auto_enable_count(); }
        else { hit::eco_mode_manual_enable_count(); }
    } else {
        eco_closed();
        hit::eco_mode_disable_count();
    }
}
static GAME_WINDOWS: AtomicU64 = AtomicU64::new(0);
pub(crate) fn game_closed() {
    let _ = GAME_WINDOWS.try_update(Relaxed, Relaxed, |n| n.checked_sub(1));
}
pub(crate) fn game_switch(on: bool) {
    if !enabled() { return; }
    if on {
        GAME_WINDOWS.fetch_add(1, Relaxed);
        hit::game_mode_enable_count();
    } else {
        game_closed();
        hit::game_mode_disable_count();
    }
}
static BUDGET_MB: AtomicU64 = AtomicU64::new(0);
static BUDGET_ELEVATED: AtomicU64 = AtomicU64::new(0);
static BUDGET_HIGH: AtomicU64 = AtomicU64::new(0);
static BUDGET_CRITICAL: AtomicU64 = AtomicU64::new(0);
pub(crate) fn budget(mb: u32, p: super::resource_monitor::PressurePolicy) {
    if !enabled() { return; }
    BUDGET_MB.store(mb.into(), Relaxed);
    BUDGET_ELEVATED.store(p.elevated_private_bytes, Relaxed);
    BUDGET_HIGH.store(p.high_private_bytes, Relaxed);
    BUDGET_CRITICAL.store(p.critical_private_bytes, Relaxed);
}
static LITE_HOME: AtomicBool = AtomicBool::new(false);
pub(crate) fn lite_home(enabled_now: bool) {
    if enabled() { LITE_HOME.store(enabled_now, Relaxed); }
}
static ACTIVE_PROFILE: AtomicU64 = AtomicU64::new(0);
pub(crate) fn profile_active(code: u64) {
    if enabled() { ACTIVE_PROFILE.store(code, Relaxed); }
}
static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn enable() {
    ENABLED.store(true, Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Relaxed)
}

// Each call site gets a named increment function, without string lookup.
macro_rules! counters {
    ($($name:ident),+ $(,)?) => {
        mod values {
            use super::*;
            $(#[allow(non_upper_case_globals)]
              pub(super) static $name: AtomicU64 = AtomicU64::new(0);)+
        }
        pub mod hit {
            $(pub fn $name() {
                if super::enabled() {
                    super::values::$name.fetch_add(1, super::Relaxed);
                }
            })+
        }
        pub fn snapshot() -> Vec<(&'static str, u64)> {
            let mut data = vec![$((stringify!($name), values::$name.load(Relaxed))),+];
            data.push(("profile_export_size_bytes", PROFILE_SIZE.load(Relaxed)));
            data.push(("import_bookmarks_count", IMPORT_BOOKMARKS.load(Relaxed)));
            data.push(("import_passwords_count", IMPORT_PASSWORDS.load(Relaxed)));
            data.push(("import_errors_count", IMPORT_ERRORS.load(Relaxed)));
            data.push(("eco_mode_enabled", u64::from(ECO_WINDOWS.load(Relaxed)>0)));
            data.push(("auto_eco_setting", u64::from(AUTO_ECO.load(Relaxed))));
            data.push(("battery_state", if enabled() { SUPPLY.load(Relaxed) } else { 0 }));
            if let Some(n)=battery_percent() { data.push(("battery_percent",n)); }
            data.push(("game_mode_enabled", u64::from(GAME_WINDOWS.load(Relaxed) > 0)));
            data.push(("memory_budget_mb", BUDGET_MB.load(Relaxed)));
            data.push(("memory_budget_effective_threshold_elevated", BUDGET_ELEVATED.load(Relaxed)));
            data.push(("memory_budget_effective_threshold_high", BUDGET_HIGH.load(Relaxed)));
            data.push(("memory_budget_effective_threshold_critical", BUDGET_CRITICAL.load(Relaxed)));
            data.push(("lite_home_enabled", u64::from(LITE_HOME.load(Relaxed))));
            data.push(("resource_profile_active", ACTIVE_PROFILE.load(Relaxed)));
            data.extend(lifecycle_snapshot());
            data.extend(library_metrics());
            data.push(("governor_recent_tabs_len",RECENT.load(Relaxed)));
            data.push(("activation_last_us", LAST_US.load(Relaxed)));
            data.push(("activation_total_us", TOTAL_US.load(Relaxed)));
            data
        }
    };
}

// Gauge for the most recently touched window. SiteCheck uses the exact local value.
static RECENT: AtomicU64 = AtomicU64::new(0);
pub fn set_governor_recent_tabs_len(n:usize){
    if enabled(){RECENT.store(n as u64,Relaxed);}
}
pub const LIFECYCLE_KEYS:[&str;5]=[
    "tab_lifecycle_dormant_count","tab_lifecycle_active_count",
    "tab_lifecycle_background_count","tab_lifecycle_discarded_count",
    "tab_lifecycle_generation_sum",
];
// Replace the per-window values on each mutation, including removals.
// The UI's theme snapshot has no window ID and is never registered.
static LIFECYCLE:std::sync::Mutex<std::collections::BTreeMap<u64,[u64;5]>>=
    std::sync::Mutex::new(std::collections::BTreeMap::new());
pub fn set_lifecycle(window:u64,values:Option<[u64;5]>){
    if !enabled() || window==0{return}
    let mut windows=LIFECYCLE.lock().unwrap_or_else(|e|e.into_inner());
    if let Some(v)=values{windows.insert(window,v);}else{windows.remove(&window);}
}
fn lifecycle_snapshot()->impl Iterator<Item=(&'static str,u64)>{
    let mut sums=[0u64;5];
    for values in LIFECYCLE.lock().unwrap_or_else(|e|e.into_inner()).values(){
        for (sum,n) in sums.iter_mut().zip(values){*sum=sum.wrapping_add(*n);}
    }
    LIFECYCLE_KEYS.into_iter().zip(sums)
}
static LAST_US: AtomicU64 = AtomicU64::new(0);
static TOTAL_US: AtomicU64 = AtomicU64::new(0);

counters!(
    scroll_captured_count,
    scroll_restored_count,
    scroll_restore_skipped_count,
    post_navigation_detected_count,
    bf_history_detected_count,
    spa_state_detected_count,
    discard_blocked_webrtc_audio_count,
    discard_blocked_webrtc_video_count,
    discard_blocked_screen_share_count,
    discard_blocked_download_count,
    discard_needs_confirm_post_count,
    discard_needs_confirm_forms_count,
    discard_needs_confirm_deep_scroll_count,
    discard_confirmed_manual_count,
    discard_info_count,
    discard_blocked_strong_count,
    discard_needs_confirm_media_count,
    discard_requested_count,
    discard_completed_count,
    discard_failed_count,
    tab_group_switch_count,
    tab_group_discarded_on_switch_count,
    tab_group_create_count,
    tab_group_delete_count,
    eco_mode_enable_count,
    eco_mode_disable_count,
    eco_mode_auto_enable_count,
    eco_mode_manual_enable_count,
    game_mode_enable_count,
    game_mode_disable_count,
    game_mode_initial_discards,
    game_mode_blocked_count,
    resource_profile_change_count,
    resource_profile_saved_count,
    resource_profile_load_failed_count,
    memory_budget_exceeded_count,
    lite_home_newtab_count,
    lite_home_toggle_count,
    media_diagnostics_opened_count,
    eme_errors_count,
    theme_change_count,
    search_engine_change_count,
    resource_panel_drag_start_count,
    resource_panel_drag_complete_count,
    resource_panel_drag_cancel_count,
    screenshot_count,
    reader_mode_count,
    password_generated_count, hibp_check_count,
    note_created_count, note_deleted_count,
    service_installed_count,
    vertical_tabs_count,
    split_view_count,
    profile_export_count, profile_import_count, profile_import_errors_count,
    loading_state_change_count, loading_started_count, loading_completed_count, loading_cancelled_count,
    coding_run_count,
    coding_run_errors_count,
    toolbar_zapret_click_count,
    translate_count,
    extension_loaded_count,
    extension_enabled_count,
    extension_error_count,
    coding_tab_opened_count, terminal_command_count, terminal_error_count,
    editor_file_opened_count, background_changed_count, palette_changed_count,
    command_palette_opened_count,
    command_palette_command_executed_count,
    command_palette_filter_count,
    sleeping_tabs_indicator_refresh_count,
    indicator_shown_count,
    indicator_click_count,
    resource_panel_opened_count,
    resource_panel_refresh_count,
    resource_panel_manual_release_count,
    resource_panel_manual_release_success,
    auto_discard_attempted_count,
    auto_discard_completed_count,
    auto_discard_blocked_count,
    auto_discard_skipped_rate_limit_count,
    auto_discard_ticks_at_elevated_count,
    auto_discard_ticks_at_high_count,
    auto_discard_ticks_at_critical_count,
    auto_discard_needs_confirm_count,
    auto_discard_stale_count,
    auto_discard_other_errors_count,
    governor_tick_count,
    governor_pressure_transition_count,
    governor_action_stop_preload_count,
    governor_action_free_caches_count,
    governor_action_discard_candidates_count,
    resource_monitor_sample_count,
    resource_monitor_pressure_changes,
    refresh_full_count,
    refresh_tab_count,
    refresh_active_count,
    refresh_navigation_count,
    refresh_address_count,
    cef_set_text_count,
    cef_set_image_count,
    layout_count,
    reorder_child_view_count,
    media_request_sent,
    media_response_received,
    shell_created_count,
    shell_drop_count,
    session_write_count,
    library_write_count,
    title_event_count,
    activation_count,
);

pub struct ActivationTimer(Option<Instant>);
impl ActivationTimer {
    pub fn start() -> Self {
        Self(enabled().then(Instant::now))
    }
}
impl Drop for ActivationTimer {
    fn drop(&mut self) {
        if let Some(start) = self.0 {
            let us = start.elapsed().as_micros() as u64;
            LAST_US.store(us, Relaxed);
            TOTAL_US.fetch_add(us, Relaxed);
            hit::activation_count();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counters_are_opt_in_and_cumulative() {
        hit::refresh_full_count();
        drop(ActivationTimer::start());
        assert!(snapshot().iter().all(|(_, n)| *n == 0));
        enable();
        hit::refresh_full_count();
        hit::refresh_full_count();
        drop(ActivationTimer::start());
        assert!(snapshot().contains(&("activation_count", 1)));
        assert!(snapshot().contains(&("refresh_full_count", 2)));
        super::import_counters();
    }
}

// Last normal-window load, not cumulative. Microseconds retain sub-ms detail.
static LIBRARY_US: AtomicU64 = AtomicU64::new(0);
static HISTORY_ROWS: AtomicU64 = AtomicU64::new(0);
static BOOKMARK_ROWS: AtomicU64 = AtomicU64::new(0);
static DOWNLOAD_ROWS: AtomicU64 = AtomicU64::new(0);

pub fn library_loaded(elapsed: std::time::Duration, history: usize, bookmarks: usize, downloads: usize) {
    if !enabled() { return; }
    LIBRARY_US.store(elapsed.as_micros() as u64, Relaxed);
    HISTORY_ROWS.store(history as u64, Relaxed);
    BOOKMARK_ROWS.store(bookmarks as u64, Relaxed);
    DOWNLOAD_ROWS.store(downloads as u64, Relaxed);
}
fn library_metrics() -> [(&'static str, u64); 5] {
    let us = LIBRARY_US.load(Relaxed);
    [
        ("library_load_ms", us / 1000),
        ("library_load_us", us),
        ("library_history_entries_count", HISTORY_ROWS.load(Relaxed)),
        ("library_bookmarks_count", BOOKMARK_ROWS.load(Relaxed)),
        ("library_downloads_count", DOWNLOAD_ROWS.load(Relaxed)),
    ]
}

// These gauges belong to this window, including its implicit Default group.
pub fn publish_groups(out: &mut serde_json::Value, custom: usize, active: Option<&str>) {
    out["tab_groups_count"] = serde_json::json!(custom + 1);
    out["tab_group_active"] = serde_json::json!(active.unwrap_or("default"));
}

pub fn publish_theme(out:&mut serde_json::Value,name:&str,accent:&str,pixel:bool){
 out["theme_active"]=name.into();
 out["theme_custom_accent"]=accent.into();
 out["render_style_active"]=if pixel{"PixelArt"}else{"Smooth"}.into();
}

pub(crate) fn isolation(out: &mut serde_json::Value, active: bool, saved: bool, confirmed: bool) {
    out["site_isolation_disabled"] = active.into();
    out["site_isolation_pending"] = (saved != active).into();
    out["site_isolation_confirmed"] = confirmed.into();
}

pub(crate) fn engine(out:&mut serde_json::Value,pending:super::resource_profiles::ProfileSettings){
    super::resource_profiles::engine_flags::active().publish(out,pending);
}

#[path="media_probe.rs"] pub(crate) mod media_probe;

#[cfg(test)]
mod isolation_tests {
    #[test]
    fn pending_in_both_directions() {
        for active in [true,false] {
            for saved in [true,false] {
                let mut out=serde_json::json!({});
                super::isolation(&mut out,active,saved,false);
                assert_eq!(out["site_isolation_pending"],active!=saved);
                assert_eq!(out["site_isolation_disabled"],active);
                assert_eq!(out["site_isolation_confirmed"],false);
            }
        }
    }
    #[test]
    fn confirmation_before_restart() {
        let mut out=serde_json::json!({});
        super::isolation(&mut out,false,true,true);
        assert_eq!(out["site_isolation_confirmed"],true);
        assert_eq!(out["site_isolation_pending"],true);
        assert_eq!(out["site_isolation_disabled"],false);
    }
}

pub(crate) fn update_status(out:&mut serde_json::Value,count:u64,version:Option<&str>,downloaded:bool,installed:bool,last:u64,skip:&str){
    out["update_check_count"]=count.into();
    out["update_available"]=version.is_some().into();
    out["update_available_version"]=version.unwrap_or_default().into();
    out["update_downloaded"]=downloaded.into();
    out["update_installed"]=installed.into();
    out["update_last_check"]=last.into();
    out["update_skipped_version"]=skip.into();
}

#[cfg(test)]
#[test]
fn update_gauges() {
    let mut out=serde_json::json!({});
    update_status(&mut out,1,Some("0.23.0"),true,false,100,"0.22.0");
    assert_eq!(out,serde_json::json!({"update_check_count":1,"update_available":true,"update_available_version":"0.23.0","update_downloaded":true,"update_installed":false,"update_last_check":100,"update_skipped_version":"0.22.0"}));
    update_status(&mut out,0,None,false,true,100,"");
    assert_eq!(out["update_available"],false);
    assert_eq!(out["update_installed"],true);
}

static PROFILE_SIZE:AtomicU64=AtomicU64::new(0);
pub(crate) fn profile_export(n:usize){
    if enabled(){PROFILE_SIZE.store(n as u64,Relaxed);hit::profile_export_count();}
}
static IMPORT_BOOKMARKS: AtomicU64 = AtomicU64::new(0);
static IMPORT_PASSWORDS: AtomicU64 = AtomicU64::new(0);
static IMPORT_ERRORS: AtomicU64 = AtomicU64::new(0);

pub(crate) fn import_result(bookmarks: usize, passwords: usize, errors: usize) {
    if enabled() {
        IMPORT_BOOKMARKS.fetch_add(bookmarks as u64, Relaxed);
        IMPORT_PASSWORDS.fetch_add(passwords as u64, Relaxed);
        IMPORT_ERRORS.fetch_add(errors as u64, Relaxed);
    }
}
#[cfg(test)]
fn import_counters() {
    let counts = || snapshot().into_iter()
        .filter(|(k,_)| k.starts_with("import_")).collect::<std::collections::HashMap<_,_>>();
    let before = counts();
    import_result(2, 3, 1);
    let after = counts();
    for (name, n) in [("import_bookmarks_count",2),("import_passwords_count",3),("import_errors_count",1)] {
        assert_eq!(after[name] - before[name], n);
    }
}
