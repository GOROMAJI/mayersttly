//! Native CEF Views shell. No page receives a privileged browser-control bridge.
use cef::*;
use super::diagnostics;
#[path="scroll_state.rs"]
mod scroll_state;
#[path="scroll.rs"]
mod scroll;
use scroll_state::ScrollState;
use super::tab_lifecycle::{self,TabLifecycle,CloseReason};
use super::resource_governor::RecentTabs;
use std::time::Instant;

impl Drop for Shell {
    fn drop(&mut self) {
        if self.window_id!=0 {diagnostics::hit::shell_drop_count();}
    }
}
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    fs,
    path::PathBuf,
    rc::{Rc as Shared, Weak},
};

#[path = "persistence.rs"]
mod persistence;
#[path = "library.rs"]
mod library;
#[path="library_actions.rs"]
mod library_actions;
#[path="resource_panel_data.rs"]
mod resource_panel_data;
#[path="resource_panel.rs"]
mod resource_panel;
#[path="sleeping_tabs.rs"]
mod sleeping_tabs;
#[path="palette_model.rs"]
mod palette_model;
#[path="lite_home.rs"]
mod lite_home;
#[path="updates.rs"] mod updates;
#[path="update_ui.rs"] mod update_ui;
pub(super) fn isolation_requested(profile:&std::path::Path)->bool {
    lite_home::read(profile).disable_site_isolation
}
#[path="isolation_ui.rs"] mod isolation_ui;
#[path="zapret.rs"] mod zapret;
#[path="zapret_ui.rs"] mod zapret_ui;
#[path="proxy_ui.rs"] pub(super) mod proxy_ui;
use lite_home::theme;
#[path="theme_ui.rs"] mod theme_ui;
#[path="command_palette.rs"]
mod command_palette;
#[path="profile_transfer.rs"] mod profile_transfer;
#[path="profile_ui.rs"] mod profile_ui;
pub(super) fn finish_import(){profile_ui::finish();}
#[path="loading_model.rs"] mod loading_model;
#[path="loading_ui.rs"] mod loading_ui;
#[path="split.rs"] mod split;
#[path="vertical.rs"] mod vertical;
#[path="notes.rs"] mod notes;

#[path="wave_data.rs"] mod wave_data;
#[path="extras.rs"] mod extras;
#[path="quick_tools.rs"] mod quick_tools;
#[path="extensions.rs"] mod extensions;
#[path="extension_model.rs"] mod extension_model;
#[path="hibp_net.rs"] mod web_get;
#[path="wave.rs"] mod wave;
#[path="coding.rs"] mod coding;
#[path="game_control.rs"]
mod game_control;
#[path="game_mode.rs"]
mod game_mode;
#[path = "site.rs"]
mod site;
#[path = "design.rs"]
mod design;
#[path = "icon_state.rs"]
mod icon_state;
#[path = "privacy.rs"]
mod privacy;
#[path = "vault.rs"]
mod vault;

#[path = "media.rs"]
mod media;
#[path = "tab_order.rs"]
mod tab_order;
#[path = "str_utils.rs"]
mod str_utils;
#[path = "tabs.rs"]
mod tabs;

type State = Shared<RefCell<Shell>>;
#[path="group_data.rs"] mod group_data;
#[path="groups.rs"] mod groups;
#[path="groups_ui.rs"] mod groups_ui;
use group_data::{SavedTab, Session};
#[derive(Clone)]
struct Tab {
    id: u64,
    data: SavedTab,
    view: Option<BrowserView>,
    lifecycle: TabLifecycle,
    last_active: Instant,
    discarded_at: Option<Instant>,
    indicator: Option<sleeping_tabs::Indicator>,
    last_navigation: Option<Instant>,
    generation: u64,
    close_reason: Option<CloseReason>,
    discard_generation: Option<u64>,
    scroll: ScrollState,
    last_nav_post: bool,
    pending_post: bool,
    has_bf_history: bool,
    has_spa_state: bool,
    webrtc_audio: bool,
    webrtc_video: bool,
    screen_share: bool,
    unsaved_forms: bool,
    focus_in_editable: bool,
    button: LabelButton,
    close: LabelButton,
}
fn lifecycle_eligible(tab:&Tab,active_id:u64,recent:&RecentTabs)->bool{
    tab.lifecycle.discardable(tab.view.is_some(),tab.id,active_id,tab.data.pinned,recent)
}
fn lifecycle_counts(d:&Shell)->[u64;5]{
    tab_lifecycle::counts(d.tabs.iter().map(|t|(t.lifecycle,t.generation)))
}
fn sync_lifecycle(d:&Shell){
    if diagnostics::enabled(){diagnostics::set_lifecycle(d.window_id,Some(lifecycle_counts(d)));}
}
#[path="ui_dirty.rs"]
mod ui_dirty;
use diagnostics::media_probe;
#[path="media_diagnostics.rs"] mod media_diagnostics;
use ui_dirty::UiDirty;
use icon_state::{Slot,IconId};
#[derive(Default)]
pub(super) struct Shell {
    resources: super::resource_monitor::ResourceMonitor,
    energy: power_state::Energy,
    game_mode: game_mode::GameMode,
    profile_settings: ProfileSettings,
    budget_exceeded: bool,
    resource_profile: Profile,
    governor: ResourceGovernor,
    last_auto_discard_at: Option<Instant>,
    auto_discard_report: auto_discard::AutoDiscardReport,
    vault: vault::Vault,
    probe:media_probe::Probe,
    media: media::Media,
    private: bool,
    context: Option<RequestContext>,
    window_id: u64,
    privacy: privacy::Privacy,
    window: Option<Window>,
    appearance: design::Preferences,
    ui: ui_dirty::Queue,
    icon_cache: Shared<icon_state::IconCache>,
    applied_theme:Shared<RefCell<Option<theme::Theme>>>,
    menu_open:std::cell::Cell<bool>,
    settings_ui: design::SettingsUi,
    clear_window: Option<Window>,

    address: Option<Textfield>,
    extensions:Vec<extension_model::Extension>,
    updates: update_ui::Updater,
    controls: Vec<LabelButton>,
    tabs: Vec<Tab>,
    active: u64,
    next_id: u64,
    engine: String,
    profile: PathBuf,
    home: String,
    palette: Option<Window>,
    vertical:Option<vertical::Dock>,
    split:Option<[u64;2]>, last_tab:Option<u64>,
    notes:Option<notes::Dock>,
    coding: Option<Window>,
    progress: loading_ui::Progress,
    resource_panel: Option<resource_panel::Dock>,
    resource_events: [Option<resource_panel::Event>;3],
    library: library::Library,
    site: site::Sites,
    notice: Option<LabelButton>,
    bars: Vec<Panel>,
    content: Option<Panel>,
    workspace: Option<Panel>,
    rail:Option<Panel>,
    manual_fullscreen: bool,
    page_fullscreen: Option<u64>,
    last_switch_epoch_ms:f64,
    closing: bool,
    save_pending: bool,
    checking_save: bool,
    writer: std::cell::OnceCell<persistence::Worker>,
    changes: std::cell::Cell<persistence::DirtyFlags>,
    groups: group_data::Book,
    closed: Vec<SavedTab>,
    error: Option<String>,
}
fn global_switch(name: &str) -> String {
    command_line_get_global()
        .map(|c| CefString::from(&c.switch_value(Some(&CefString::from(name)))).to_string())
        .unwrap_or_default()
}
fn profile()->PathBuf{super::security::profile_path(&command_line_get_global().unwrap())}
fn safe_url(value: &str, home: &str) -> Option<String> {
    if value==design::SETTINGS_URL{return Some(value.into());}
    if value == "velocity:newtab" && !home.is_empty(){return Some(home.into());}
    if lite_home::matches(value, home) || value == format!("{}&personalize=1", lite_home::variant(home,false)) {
        return Some(value.into());
    }
    let u = url::Url::parse(value).ok()?;
    (matches!(u.scheme(), "http" | "https")
        && u.host_str().is_some()
        && u.username().is_empty()
        && u.password().is_none())
    .then(|| u.into())
}
#[path="search_engine.rs"] mod search_engine;
use search_engine::resolve;
fn set_engine(s:&State,engine:&str){
 if s.borrow().engine==engine{return}
 s.borrow_mut().engine=engine.into();
 diagnostics::hit::search_engine_change_count();
 design::changed(s);
}
fn snapshot(s: &Shell) -> Session {
    Session {
        version: 1,
        groups: s.groups.groups.clone(),
        active_group: s.groups.active.clone(),
        engine: s.engine.clone(),
        active: s.tabs.iter().position(|t| t.id == s.active).unwrap_or(0),
        tabs: s.tabs.iter().map(|t| {let mut data=t.data.clone();if lite_home::matches(&data.url, &s.home){data.url="velocity:newtab".into();}data}).collect(),
    }
}
fn writer(s: &Shell) -> Result<&persistence::Worker, String> {
    if s.private { return Err("Приватное окно".into()); }
    if s.writer.get().is_none() {
        let worker = persistence::Worker::start(s.profile.clone())?;
        let _ = s.writer.set(worker);
    }
    s.writer.get().ok_or_else(|| "Нет потока сохранения".into())
}

// Compatibility with vault::commit (HTML bookmarks only). The caller rolls
// back on failure, so this one action must receive the library result.
fn save(s: &Shell) -> Result<(), String> {
    if s.private { return Ok(()); }
    let result = writer(s)?.import(s.library.data.snapshot());
    let mut flags = s.changes.get();
    // A failed import may have superseded a pending library job. The next
    // snapshot must come from the restored in-memory list.
    flags.bookmarks = result.is_err();
    if result.is_ok() {
        flags.history = false;
        flags.downloads = false;
    }
    s.changes.set(flags);
    result
}

fn schedule_save(s: &mut Shell) -> Result<(), String> {
    let changes = s.changes.get();
    if s.private || (!changes.session && !changes.library()) { return Ok(()); }
    // If submission failed before tab teardown, never replace the previous
    // session with a snapshot of an already emptied window.
    if changes.session && s.closing && s.tabs.is_empty() {
        return Err("Не удалось передать снимок сессии до закрытия окна".into());
    }
    let job = changes.snapshots(|| snapshot(s), || s.library.data.snapshot());
    writer(s)?.submit(job)?;
    s.changes.set(Default::default());
    Ok(())
}

// Only the UI task holds Weak<Shell>. The worker publishes errors as strings
// and never calls into CEF, even if shutdown times out.
wrap_task! {
    struct SaveResult { state: Weak<RefCell<Shell>> }
    impl Task {
        fn execute(&self) {
            let Some(state) = self.state.upgrade() else { return };
            let busy = {
                let mut s = state.borrow_mut();
                let Some(worker) = s.writer.get() else { return };
                let (busy, error) = worker.poll();
                if let Some(e) = error { s.error = Some(e); }
                s.checking_save = busy;
                busy
            };
            if busy {
                let mut task = SaveResult::new(Shared::downgrade(&state));
                if post_delayed_task(ThreadId::UI, Some(&mut task), 100) == 0 {
                    state.borrow_mut().checking_save = false;
                }
            }
        }
    }
}

fn submit_changes(state: &State) {
    {
        let mut s = state.borrow_mut();
        if let Err(e) = schedule_save(&mut s) {
            s.error = Some(e);
            return;
        }
        if s.writer.get().is_none() || s.checking_save { return; }
        s.checking_save = true;
    }
    let mut task = SaveResult::new(Shared::downgrade(state));
    if post_task(ThreadId::UI, Some(&mut task)) == 0 {
        state.borrow_mut().checking_save = false;
    }
}

wrap_task! {
    struct SaveTask { state: Weak<RefCell<Shell>> }
    impl Task {
        fn execute(&self) {
            if let Some(state) = self.state.upgrade() {
                state.borrow_mut().save_pending = false;
                if !state.borrow().closing { submit_changes(&state); }
            }
        }
    }
}

fn mark(s: &State, set: impl FnOnce(&mut persistence::DirtyFlags)) {
    {
        let mut data = s.borrow_mut();
        if data.private { return; }
        let mut changes = data.changes.get();
        set(&mut changes);
        data.changes.set(changes);
        if data.closing || data.save_pending { return; }
        data.save_pending = true;
    }
    let mut task = SaveTask::new(Shared::downgrade(s));
    if post_delayed_task(ThreadId::UI, Some(&mut task), 1000) == 0 {
        s.borrow_mut().save_pending = false;
        submit_changes(s);
    }
}

fn dirty(s: &State) {
    if !s.borrow().closing { mark(s, |flags| flags.session = true); }
}

fn finish_saves(state: &State) {
    let worker = {
        let mut s = state.borrow_mut();
        if s.private { return; }
        if let Err(e) = schedule_save(&mut s) {
            eprintln!("{e}");
            s.error = Some(e);
        }
        s.writer.take()
    };
    if let Some(worker) = worker {
        if let Err(e) = worker.shutdown() {
            eprintln!("{e}");
            state.borrow_mut().error = Some(e);
        }
    }
}
fn focus_current(s:&State){let(view,nav)={let d=s.borrow();let tab=d.tabs.iter().find(|t|t.id==d.active);(tab.and_then(|t|t.view.clone()),if tab.map(|t|t.data.url==design::SETTINGS_URL).unwrap_or(false){d.settings_ui.nav.get(d.settings_ui.section).cloned()}else{None})};if let Some(view)=view{view.request_focus();}else if let Some(nav)=nav{nav.request_focus();}}
fn current(s: &State) -> Option<Browser> {
    let view = {
        let d = s.borrow();
        d.tabs.iter().find(|t| t.id == d.active)?.view.clone()
    };
    view?.browser()
}

wrap_task! {struct FlushUi{state:Weak<RefCell<Shell>>}impl Task{fn execute(&self){
    if let Some(s)=self.state.upgrade(){
        s.borrow_mut().ui.posted=false;
        flush_ui(&s);
    }
}}}
// Bounds callbacks may arrive during older library/settings code holding Shell.
wrap_task! {struct RetryBounds{state:Weak<RefCell<Shell>>}impl Task{fn execute(&self){
    if let Some(s)=self.state.upgrade(){
        invalidate(&s,|u|u.layout=true);
    }
}}}
fn schedule_ui(s: &State) {
    let post = {
        let mut d = s.borrow_mut();
        !d.closing && d.window.is_some() && d.ui.schedule()
    };
    if post {
        let mut task = FlushUi::new(Shared::downgrade(s));
        if post_task(ThreadId::UI, Some(&mut task)) == 0 {
            s.borrow_mut().ui.posted = false;
            flush_ui(s);
        }
    }
}
fn invalidate(s: &State, change: impl FnOnce(&mut UiDirty)) {
    change(&mut s.borrow_mut().ui.dirty);
    schedule_ui(s);
}
fn flush_ui(s: &State) {
    let mut batch = {
        let mut d = s.borrow_mut();
        if !d.ui.can_flush(d.closing,d.window.is_some()) {
            return;
        }
        d.ui.running = true;
        d.ui.take()
    };
    if batch.theme {
        refresh_theme(s);
        for t in &s.borrow().tabs {
            if t.lifecycle == TabLifecycle::Discarded { batch.mark_tab_changed(t.id); }
        }
    }
    let update_rail=batch.active_tab||!batch.changed_tabs.is_empty()||batch.theme;
    if batch.active_tab {
        refresh_active(s, &batch.changed_tabs);
    }
    for id in batch.changed_tabs {
        refresh_tab(s, id, batch.active_tab);
    }
    if update_rail&&!batch.layout{vertical::update(s);}
    if batch.address {
        refresh_address(s);
    }
    if batch.navigation {
        refresh_navigation(s);
    }
    if batch.layout {
        refresh_layout(s);
        if !batch.navigation {loading_ui::sync(s);}
    }
    if s.borrow().resource_panel.is_some(){resource_panel::refresh(s);}
    split::validate(s);
    s.borrow_mut().ui.running = false;
    schedule_ui(s);
}
pub(super) fn refresh_full(s: &State) {
    diagnostics::hit::refresh_full_count();
    {
        let mut d = s.borrow_mut();
        d.ui.dirty = UiDirty {
            theme: true,
            layout: true,
            address: true,
            navigation: true,
            active_tab: true,
            changed_tabs: d.tabs.iter().map(|t| t.id).collect(),
        };
    }
    flush_ui(s);
}

// The unchanged design API takes &Shell. Only snapshot what its two passes read.
// No live window identity, worker, profile data or history is copied.
fn refresh_theme(s: &State) {
    let mut snapshot = Shell::default();
    {
        let d = s.borrow();
        snapshot.window = d.window.clone();
        snapshot.bars = d.bars.clone();
        snapshot.rail = d.rail.clone();
        snapshot.address = d.address.clone();
        snapshot.controls = d.controls.clone();
        snapshot.notice = d.notice.clone();
        snapshot.tabs = d.tabs.clone();
        snapshot.active = d.active;
        snapshot.settings_ui = d.settings_ui.clone();
        snapshot.engine = d.engine.clone();
        snapshot.appearance = d.appearance.clone();
        snapshot.profile_settings = d.profile_settings;
        snapshot.applied_theme = d.applied_theme.clone();
        snapshot.icon_cache = d.icon_cache.clone();
        if let Some(t) = d.tabs.iter().find(|t| t.id == d.active) {
            if let Some(entry) = d
                .library
                .data
                .bookmarks
                .lookup(&t.data.url)
            {
                snapshot.library.data.bookmarks.push(entry.clone());
            }
        }
    }
    design::apply(&snapshot);
    design::control_icons(&snapshot);
    engine_label(&snapshot.controls, &snapshot.engine);
}

fn refresh_layout(s: &State) {
    let (window, private, items, selected, pins, settings, controls, cache, light) = {
        let d = s.borrow();
        (
            d.window.clone(),
            d.private,
            d.tabs
                .iter()
                .map(|t| (t.button.clone(), t.close.clone(), t.data.group_id == d.groups.active))
                .collect::<Vec<_>>(),
            d.tabs.iter().filter(|t|t.data.group_id==d.groups.active).position(|t| t.id == d.active).unwrap_or(0),
            d.tabs.iter().filter(|t|t.data.group_id==d.groups.active).take_while(|t| t.data.pinned).count(),
            d.tabs.iter().any(|t| t.data.url == design::SETTINGS_URL),
            d.controls.clone(),
            d.icon_cache.clone(),
            d.appearance.theme.light(),
        )
    };
    let width = window
        .as_ref()
        .map(|w| w.client_area_bounds_in_screen().width)
        .unwrap_or(1280);
    let capacity = ((width - if private { 264 } else { 176 }) / (166+2*s.borrow().appearance.theme.density.delta())).clamp(1, 8) as usize;
    let pin_slots = pins.min(if pins < items.iter().filter(|t| t.2).count() {
        capacity.saturating_sub(1)
    } else {
        capacity
    });
    let pin_start = if selected < pins && pin_slots > 0 {
        selected / pin_slots * pin_slots
    } else {
        0
    };
    let regular_slots = capacity.saturating_sub(pin_slots).max(1);
    let regular_start = selected.saturating_sub(pins) / regular_slots * regular_slots;
    let mut rank = 0;
    for (button, close, member) in &items {
        if !member {
            visible(&View::from(button), false);if let Some(v)=button.parent_view(){visible(&v,false);}
            visible(&View::from(close), false);
            continue;
        }
        let i = rank;
        rank += 1;
        let show = if i < pins {
            i >= pin_start && i < pin_start + pin_slots
        } else {
            i - pins >= regular_start && i - pins < regular_start + regular_slots
        };
        visible(&View::from(button), show);if let Some(v)=button.parent_view(){visible(&v,show);}
        visible(&View::from(close), show);
    }
    for (i, b) in controls.iter().enumerate() {
        let name = match b.id() {
            27 => {
                let enabled = items.len() < 32 || settings;
                b.set_enabled(enabled.into());
                b.set_tooltip_text(Some(&CefString::from(if enabled {
                    "Настройки · Ctrl+,"
                } else {
                    "Достигнут лимит 32 вкладок"
                })));
                IconId::Settings
            }
            6 => {
                b.set_enabled((items.len() < 32).into());
                IconId::Plus
            }
            _ => continue,
        };
        design::bind(&cache, light, Slot::Toolbar(i), b, name, false, false);
    }
    refresh_notice(s);
    layout(s);
}
fn refresh_notice(s: &State) {
    let (notice, text, full) = {
        let d = s.borrow();
        (
            d.notice.clone(),
            d.site.notices.get(&d.active).cloned(),
            d.manual_fullscreen || d.page_fullscreen.is_some(),
        )
    };
    if let Some(n) = notice {
        visible(&View::from(&n), text.is_some() && !full);
        if let Some(t) = text {
            label_text(&n, &t);
        }
    }
}
fn refresh_active(s: &State, ids: &[u64]) {
    diagnostics::hit::refresh_active_count();
    let (views, panel, settings) = {
        let d = s.borrow();
        (
            ids.iter()
                .filter_map(|id| {
                    let t = d.tabs.iter().find(|t| t.id == *id)?;
                    Some((t.view.clone()?, *id == d.active || d.split.is_some_and(|p|p.contains(id))))
                })
                .collect::<Vec<_>>(),
            d.settings_ui.panel.clone(),
            d.tabs
                .iter()
                .any(|t| t.id == d.active && t.data.url == design::SETTINGS_URL),
        )
    };
    for (v, on) in views {
        visible(&View::from(&v), on);
    }
    if let Some(p) = panel {
        visible(&View::from(&p), settings);
    }
    refresh_notice(s);
}
fn refresh_tab(s: &State, id: u64, restyle:bool) {
    let (button, close, title, pinned, indicator, active, window, private, p, cache) = {
        let mut d = s.borrow_mut();
        let Some(index) = d.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let indicator = tabs::indicator(&d, &d.tabs[index]);
        if d.tabs[index].indicator.as_ref() != Some(&indicator) {
            diagnostics::hit::sleeping_tabs_indicator_refresh_count();
            d.tabs[index].indicator = Some(indicator.clone());
        }
        let t = &d.tabs[index];
        (
            t.button.clone(),
            t.close.clone(),
            t.data.title.clone(),
            t.data.pinned,
            indicator,
            id == d.active,
            d.window.clone(),
            d.private,
            d.appearance.clone(),
            d.icon_cache.clone(),
        )
    };
    diagnostics::hit::refresh_tab_count();
    if restyle {
        design::tab(&button, &p, active);
        design::button(&close, &p, active);
    }
    design::bind(
        &cache,
        p.theme.light(),
        Slot::TabClose(id),
        &close,
        IconId::Close,
        false,
        false,
    );
    let loading_icon = s.borrow().progress.loads.icon(id);
    let name = title
        .chars()
        .take(if pinned { 12 } else { 24 })
        .collect::<String>();
    button.set_accessible_name(Some(&CefString::from(
        format!(
            "{}{}",
            if active {
                "Активная вкладка: "
            } else {
                ""
            },
            title
        )
        .as_str(),
    )));
    let tip = CefString::from(indicator.tip(&title).as_str());
    button.set_tooltip_text(Some(&tip));
    if indicator.state == TabLifecycle::Discarded {
        let muted = p.theme.muted();
        button.set_text_color(ButtonState::NORMAL, muted);
    }
    let label = CefString::from(format!("Закрыть вкладку {}", title).as_str());
    close.set_accessible_name(Some(&label));
    close.set_tooltip_text(Some(&label));
    label_text(
        &button,
        &format!(
            "{}{}",
            format_args!("{}{}",loading_icon,indicator.prefix(active)),
            name
        ),
    );
    if active && let Some(w) = window {
        w.set_title(Some(&CefString::from(
            format!(
                "{} — Mayersttly{}",
                title,
                if private {
                    " · Приватное окно"
                } else {
                    ""
                }
            )
            .as_str(),
        )));
    }
}
fn engine_label(controls: &[LabelButton], engine: &str) {
    if let Some(b) = controls.get(4) {
        label_text(
            b,
            if engine=="duckduckgo"{"DuckDuckGo"}else if engine == "yandex" {
                "Яндекс"
            } else {
                "Google"
            },
        );
    }
}
fn refresh_address(s: &State) {
    diagnostics::hit::refresh_address_count();
    let (address, value, star, marked, cache, light) = {
        let d = s.borrow();
        let Some(tab) = d.tabs.iter().find(|t| t.id == d.active) else {
            return;
        };
        let value = if lite_home::matches(&tab.data.url, &d.home) {
            String::new()
        } else if tab.data.url.strip_suffix("&personalize=1") == Some(lite_home::variant(&d.home,false).as_str()) {
            "mayersttly://appearance".into()
        } else {
            tab.data.url.clone()
        };
        (
            d.address.clone(),
            value,
            d.controls.get(6).cloned(),
            library::bookmarked(&d),
            d.icon_cache.clone(),
            d.appearance.theme.light(),
        )
    };
    if let Some(a) = address
        && a.has_focus() == 0
        && CefString::from(&a.text()).to_string() != value
    {
        diagnostics::hit::cef_set_text_count();
        a.set_text(Some(&CefString::from(value.as_str())));
    }
    if let Some(b) = star {
        design::bind(
            &cache,
            light,
            Slot::Toolbar(6),
            &b,
            IconId::Star,
            marked,
            false,
        );
        if cache.get(Slot::Toolbar(6)).is_none() {
            label_text(&b, if marked { "★" } else { "☆" });
        }
    }
}
fn refresh_navigation(s: &State) {
    loading_ui::sync(s);
    diagnostics::hit::refresh_navigation_count();
    let (buttons, cache, light) = {
        let d = s.borrow();
        (
            d.controls.iter().take(3).cloned().collect::<Vec<_>>(),
            d.icon_cache.clone(),
            d.appearance.theme.light(),
        )
    };
    let browser = current(s);
    let loading = browser.as_ref().is_some_and(|b| b.is_loading() != 0);
    let enabled = browser
        .as_ref()
        .map(|b| [b.can_go_back(), b.can_go_forward(), 1])
        .unwrap_or([0; 3]);
    for (i, b) in buttons.iter().enumerate() {
        b.set_enabled(enabled[i]);
        let name = [
            IconId::Back,
            IconId::Forward,
            if loading {
                IconId::Close
            } else {
                IconId::Refresh
            },
        ][i];
        design::bind(&cache, light, Slot::Toolbar(i), b, name, false, false);
        if i == 2 {
            b.set_tooltip_text(Some(&CefString::from(if loading {
                "Остановить загрузку"
            } else {
                "Обновить"
            })));
            if cache.get(Slot::Toolbar(i)).is_none() {
                label_text(b, if loading { "×" } else { "↻" });
            }
        }
    }
}
fn current_no_borrow(s: &Shell) -> Option<Browser> {
    s.tabs
        .iter()
        .find(|t| t.id == s.active)?
        .view
        .as_ref()?
        .browser()
}
fn visible(view: &View, show: bool) {
    if (view.is_visible() != 0) != show {
        view.set_visible(show.into());
    }
}
fn label_text(button: &LabelButton, value: &str) {
    if CefString::from(&button.text()).to_string() != value {
        diagnostics::hit::cef_set_text_count();button.set_text(Some(&CefString::from(value)));
    }
}
fn layout(s: &State) {
    diagnostics::hit::layout_count();
    let (window, fullscreen, bars, notice, show_notice) = {
        let d = s.borrow();
        (
            d.window.clone(),
            d.manual_fullscreen || d.page_fullscreen.is_some(),
            d.bars.clone(),
            d.notice.clone(),
            d.site.notices.contains_key(&d.active),
        )
    };
    let (panel,rail)={let d=s.borrow();(d.library.panel.clone(),d.rail.clone())};
    if let Some(panel)=panel{visible(&View::from(&panel),!fullscreen);}
    let resources=s.borrow().resource_panel.as_ref().map(|p|p.panel.clone());
    if let Some(panel)=resources{visible(&View::from(&panel),!fullscreen);}
    if let Some(rail)=rail{visible(&View::from(&rail),!fullscreen);}
    let side=vertical::sync(s,fullscreen);
    for (i,bar) in bars.into_iter().enumerate() {
        visible(&View::from(&bar), !fullscreen && (i!=0 || !side));
    }
    if let Some(n) = notice {
        visible(&View::from(&n), show_notice && !fullscreen);
    }
    if let Some(w) = window {
        w.layout();
    }
}
fn sync_fullscreen(s: &State) {
    let (window, full) = {
        let d = s.borrow();
        (
            d.window.clone(),
            d.manual_fullscreen || d.page_fullscreen.is_some(),
        )
    };
    if let Some(w) = window {
        if (w.is_fullscreen() != 0) != full {
            w.set_fullscreen(full.into());
        }
    }
    invalidate(s,|u|u.layout=true);
    let window=s.borrow().window.clone();let active=window.as_ref().map(|w|w.is_active()!=0).unwrap_or(false);if active{focus_current(s);}
}
fn leave_fullscreen(s: &State) {
    let b = {
        let mut d = s.borrow_mut();
        d.manual_fullscreen = false;
        let id = d.page_fullscreen.take();
        id.and_then(|id| d.tabs.iter().find(|t| t.id == id))
            .and_then(|t| t.view.as_ref())
            .and_then(|v| v.browser())
    };
    if let Some(b) = b {
        if let Some(h) = b.host() {
            h.exit_fullscreen(1);
        }
    }
    sync_fullscreen(s);
}
fn page_fullscreen(s: &State, id: u64, enter: bool) {
    let mut d = s.borrow_mut();
    if enter && d.active == id {
        d.page_fullscreen = Some(id);
    } else if d.page_fullscreen == Some(id) {
        d.page_fullscreen = None;
    }
    drop(d);
    sync_fullscreen(s);
}
fn box_settings(horizontal: bool) -> BoxLayoutSettings {
    BoxLayoutSettings {
        horizontal: horizontal.into(),
        main_axis_alignment: AxisAlignment::START,
        cross_axis_alignment: AxisAlignment::STRETCH,
        ..Default::default()
    }
}
wrap_panel_delegate! {struct Rail{}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:48,height:1}}fn minimum_size(&self,_v:Option<&mut View>)->Size{Size{width:48,height:1}}}impl PanelDelegate{}}
wrap_panel_delegate! {struct Bar{height:i32}impl ViewDelegate{fn preferred_size(&self,_view:Option<&mut View>)->Size{Size{width:1,height:self.height}}fn minimum_size(&self,_view:Option<&mut View>)->Size{Size{width:1,height:self.height}}}impl PanelDelegate{}}
fn make_bar(height: i32) -> Panel {
    let mut delegate = Bar::new(height);
    let panel = panel_create(Some(&mut delegate)).unwrap();
    let mut settings = box_settings(true);
    panel.set_id(7699);
    panel.set_insets(Some(&Insets{left:8,right:8,top:5,bottom:5}));
    settings.between_child_spacing = 4;
    panel.set_to_box_layout(Some(&settings));
    panel
}
fn activate(s: &State, id: u64) {
    // Refuse an in-flight close before touching fullscreen, timers or focus.
    if !s.borrow().tabs.iter().any(|t|t.id==id && manual_discard::selectable(t.lifecycle)){return}
    let _timer = diagnostics::ActivationTimer::start();
    let switch_epoch=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64()*1000.0;
    s.borrow_mut().last_switch_epoch_ms=switch_epoch;
    let exit = {
        let d = s.borrow();
        d.active != id && d.page_fullscreen.is_some()
    };
    if exit {
        leave_fullscreen(s);
    }
    let (needs,url,window,old,button,restoring)={
        let d=s.borrow();
        if d.closing{return}
        let Some(t)=d.tabs.iter().find(|t|t.id==id && manual_discard::selectable(t.lifecycle)) else{return};
        (t.view.is_none(),t.data.url.clone(),d.content.clone(),d.active,t.button.clone(),t.lifecycle==TabLifecycle::Discarded)
    };
    let native=url==design::SETTINGS_URL;
    let departure;
    let created=if native{
        design::mount_settings(s);
        if s.borrow().settings_ui.panel.is_none(){return}
        None
    }else if needs{
        let mut client=ShellClient::new(s.clone(),id);
        let mut delegate=TabDelegate::new(s.clone());
        let mut context=s.borrow().context.clone();
        let Some(view)=browser_view_create(
            Some(&mut client),Some(&CefString::from(url.as_str())),
            Some(&BrowserSettings::default()),None,context.as_mut(),Some(&mut delegate),
        ) else{
            if restoring {diagnostics::hit::discard_failed_count();}
            // No activation was committed: keep the previous selection and allow retry.
            flush_ui(s);
            return
        };
        Some(view)
    }else{None};
    {
        let mut d=s.borrow_mut();
        if d.closing || d.active!=old{return}
        let Some(t)=d.tabs.iter_mut().find(|t|t.id==id && manual_discard::selectable(t.lifecycle)) else{return};
        if let Some(v)=&created{
            if t.view.is_some(){return}
            t.view=Some(v.clone());
        }
        if !manual_discard::activate(&mut t.lifecycle,t.view.is_some(),native,&mut t.generation,&mut t.last_active,Instant::now()){return}
        let key = t.data.group_id.clone();
        if old!=id && let Some(previous)=d.tabs.iter_mut().find(|t|t.id==old){
            previous.lifecycle.deactivate();
            debug_assert!(previous.lifecycle.valid(previous.view.is_some(),false));
        }
        let previous = d.groups.active.clone();
        departure = d.groups.remember(key,id).then_some(previous);
        d.ui.dirty.layout |= departure.is_some();
        if old!=id{d.last_tab=Some(old);}
        d.active=id;
        d.governor.touch(id);
        diagnostics::set_governor_recent_tabs_len(d.governor.recent_tabs.active_count());
        sync_lifecycle(&d);
    }
    if let (Some(view),Some(w))=(created,window){
        w.add_child_view(Some(&mut View::from(&view)));
    }
    if native && s.borrow().settings_ui.section==7{design::settings_section(s,7);}
    // FillLayout must size the newly visible BrowserView, not the old tab.
    let visible=button.is_visible()!=0;
    let size_content;
    {
        let mut d=s.borrow_mut();
        if d.active!=id || d.closing{return}
        d.ui.dirty.activate(old,id,visible);
        // Notices change the height available to the page.
        d.ui.dirty.layout |= d.site.notices.contains_key(&old)!=d.site.notices.contains_key(&id);
        size_content=needs && !d.ui.dirty.layout && url!=design::SETTINGS_URL;
    }
    flush_ui(s);
    if s.borrow().active!=id{return}
    // Size just the FillLayout for a newly attached page on the current strip.
    if size_content {
        let content=s.borrow().content.clone();
        if let Some(panel)=content {diagnostics::hit::layout_count();panel.layout();}
    }
    focus_current(s);
    if url==design::SETTINGS_URL{let b={let d=s.borrow();d.settings_ui.nav.get(d.settings_ui.section).cloned()};if let Some(b)=b{b.request_focus();}}
    dirty(s);
    if let Some(key) = departure { groups::sleep(s,key); }
}
fn create_tab_controls(s: &State, data: SavedTab) -> Option<u64> {
    let (id, window) = {
        let mut d = s.borrow_mut();
        if d.tabs.len() >= 32 || d.closing {
            return None;
        }
        let id = d.next_id;
        d.next_id += 1;
        (id, d.bars.first().cloned())
    };
    let mut select = Control::new(s.clone(), -(id as i32 * 2));
    let mut close = Control::new(s.clone(), -(id as i32 * 2 + 1));
    let button = label_button_create(
        Some(&mut select),
        Some(&CefString::from(data.title.as_str())),
    )
    .unwrap();
    let close = label_button_create(Some(&mut close), Some(&CefString::from("×"))).unwrap();
    button.set_accessible_name(Some(&CefString::from(data.title.as_str())));close.set_accessible_name(Some(&CefString::from(format!("Закрыть вкладку {}",data.title).as_str())));
    if let Some(w) = window {
        let frame=panel_create(None).unwrap();
        frame.set_to_fill_layout();
        frame.add_child_view(Some(&mut View::from(&button)));
        w.add_child_view(Some(&mut View::from(&frame)));
        w.add_child_view(Some(&mut View::from(&close)));
    }
    {
        let mut d=s.borrow_mut();
        d.tabs.push(Tab {
            id,
            data,
            view: None,
            lifecycle: TabLifecycle::Dormant,
            last_active: Instant::now(),
            discarded_at: None,
            indicator: None,
            last_navigation: None,
            generation: 1,
            close_reason: None,
            discard_generation: None,
            scroll: ScrollState::default(),
            last_nav_post: false,
            pending_post: false,
            has_bf_history: false,
            has_spa_state: false,
            webrtc_audio: false,
            webrtc_video: false,
            screen_share: false,
            unsaved_forms: false,
            focus_in_editable: false,
            button,
            close,
        });
        sync_lifecycle(&d);
    }
    Some(id)
}

fn restore_tabs(s: &State, initial: &[SavedTab], selected: usize) {
    for data in initial {
        if create_tab_controls(s, data.clone()).is_none() {
            break;
        }
    }
    // Session indices refer to the original order, before pin normalization.
    let active = tab_order::selected_id(s.borrow().tabs.iter().map(|t| t.id), selected);
    tabs::normalize(s);
    // Startup initializes every restored control, including hidden tab labels.
    refresh_full(s);
    dirty(s);
    if let Some(id) = active {
        activate(s, id);
    }
}

fn new_tab(s: &State, mut data: SavedTab, activate_now: bool) {
    data.group_id = s.borrow().groups.active.clone();
    new_tab_in(s, data, activate_now);
}
fn new_tab_in(s: &State, data: SavedTab, activate_now: bool) {
    let lite = {
        let d = s.borrow();
        !d.private && d.appearance.lite_home && data.url == d.home
    };
    let Some(id) = create_tab_controls(s, data) else { return };
    if lite { diagnostics::hit::lite_home_newtab_count(); }
    tabs::normalize(s);
    {let mut d=s.borrow_mut();d.ui.dirty.layout=true;d.ui.dirty.active_tab=true;d.ui.dirty.mark_tab_changed(id);}
    if activate_now {
        activate(s, id)
    } else {
        flush_ui(s);

        dirty(s);
    }
}
fn cancel_user_close(s:&State,id:u64){
    let mut d=s.borrow_mut();
    d.closing=false;
    let selected=d.active==id;
    if let Some(t)=d.tabs.iter_mut().find(|t|t.id==id){
        t.lifecycle.cancel_close(&mut t.close_reason,selected);
        debug_assert!(t.lifecycle.valid(t.view.is_some(),selected));
    }
    sync_lifecycle(&d);
}
fn close_tab(s: &State, id: u64) {
    let view={
        let d=s.borrow();
        let Some(t)=d.tabs.iter().find(|t|t.id==id && manual_discard::selectable(t.lifecycle)) else{return};
        t.view.clone()
    };
    let browser=view.as_ref().and_then(|v|v.browser());
    if let Some(b)=browser{
        if let Some(h)=b.host(){
            {
                let mut d=s.borrow_mut();
                let Some(t)=d.tabs.iter_mut().find(|t|t.id==id) else{return};
                if !t.lifecycle.request_close(&mut t.close_reason){return}
                debug_assert!(t.view.is_some());
                sync_lifecycle(&d);
            }
            h.close_browser(0);
        }
    }else{
        remove_tab(s,id);
    }
}
use super::manual_discard::{self, DiscardError as LifecycleError};
#[path="discard_guard.rs"] mod discard_guard;
#[path="protection.rs"] mod protection;
#[path="discard_dialog.rs"] mod discard_dialog;
use discard_guard::{DiscardError,ProtectionReason};
struct Consent {id:u64,generation:u64,token:i32,reasons:Vec<ProtectionReason>}

fn can_discard<'a>(d: &'a Shell, id: u64, force: bool, consent: Option<&Consent>) -> Result<(&'a Tab,discard_guard::Protections), DiscardError> {
    if d.closing || d.window.is_none() {
        return Err(LifecycleError::Closing.into());
    }
    let tab = d
        .tabs
        .iter()
        .find(|t| t.id == id)
        .ok_or(LifecycleError::Missing)?;
    // Manual mode bypasses recency. Strong warnings require separate consent.
    let unprotected = RecentTabs::new(0);
    let recent = if force {
        &unprotected
    } else {
        &d.governor.recent_tabs
    };
    manual_discard::check(
        tab.lifecycle,
        lifecycle_eligible(tab, d.active, recent),
        tab.data.url.is_empty()
            || tab.close_reason.is_some(),
    )?;
    let list=protection::protections_for(d,tab);
    let confirmed=match consent {
        None=>&[][..],
        Some(c) if (c.id,c.generation,c.token)==(id,tab.generation,tab.scroll.token)=>c.reasons.as_slice(),
        _=>return Err(LifecycleError::Stale.into()),
    };
    discard_guard::authorize(&list,force,confirmed)?;
    Ok((tab,list))
}

pub(super) fn request_discard(s: &State, id: u64, force: bool) -> Result<(), DiscardError> {
    discard_checked(s,id,force,None)
}
fn request_discard_confirmed(s:&State,c:Consent)->Result<(),DiscardError>{
    let result=discard_checked(s,c.id,true,Some(&c));
    if result.is_ok(){diagnostics::hit::discard_confirmed_manual_count();}
    result
}
fn discard_checked(s:&State,id:u64,force:bool,consent:Option<&Consent>)->Result<(),DiscardError>{
    let result = try_discard(s, id, force,consent);
    protection::record(&result);
    if result.is_err() && !matches!(result,Err(DiscardError::NeedsConfirmation(_))) {
        diagnostics::hit::discard_failed_count();
    }
    result
}
fn try_discard(s: &State, id: u64, force: bool,consent:Option<&Consent>) -> Result<(), DiscardError> {
    let (view, generation) = {
        let d = s.borrow();
        let (tab,_) = can_discard(&d, id, force,consent)?;
        (
            tab.view.clone().ok_or(LifecycleError::Unavailable)?,
            tab.generation,
        )
    };
    let browser = view.browser().ok_or(LifecycleError::Unavailable)?;
    let host = browser.host().ok_or(LifecycleError::Unavailable)?;
    let browser_id = browser.identifier();
    {
        let mut d = s.borrow_mut();
        // Recheck after CEF getters, including the identity of this browser instance.
        let (_,list)=can_discard(&d, id, force,consent)?;
        if d.site.browsers.get(&browser_id) != Some(&id) {
            return Err(LifecycleError::Stale.into());
        }
        let tab = d
            .tabs
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or(LifecycleError::Missing)?;
        manual_discard::begin(
            &mut tab.lifecycle,
            &mut tab.close_reason,
            &mut tab.discard_generation,
            tab.generation,
            generation,
        )?;
        // Freeze the last renderer report before CEF starts closing. No JS round trip.
        tab.scroll.arm();
        protection::info(&list);
        sync_lifecycle(&d);
    }
    diagnostics::hit::discard_requested_count();
    // Explicit menu command only. Skip beforeunload; ordinary close still uses 0.
    host.close_browser(1);
    Ok(())
}
fn finish_discard(s: &State, id: u64) {
    let (remaining, content, closing, selected) = {
        let mut d = s.borrow_mut();
        let Some(tab) = d.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        let Ok(remaining) = manual_discard::finish(
            &mut tab.lifecycle,
            tab.generation,
            &mut tab.discard_generation,
            &mut tab.view,
        ) else {
            return;
        };
        debug_assert!(tab.view.is_none());
        tab.discarded_at = Some(Instant::now());
        if d.probe.panel==Some(id){media_diagnostics::stop(&d);d.probe=Default::default();}
        d.probe.watched.retain(|v|*v!=id);
        d.media.clear_media_for_tab(id);
        d.site.browsers.retain(|_, v| *v != id);
        d.site.notices.remove(&id);
        sync_lifecycle(&d);
        (remaining, d.content.clone(), d.closing, d.active == id)
    };
    diagnostics::hit::discard_completed_count();
    s.borrow_mut().game_mode.finished(id);
    resource_panel::finished(s,id);
    // DoClose can be skipped during host teardown.
    if let (Some(v), Some(w)) = (remaining, content) {
        w.remove_child_view(Some(&mut View::from(&v)));
    }
    site::cancel(s, id);
    if closing && selected {
        // The sequential window-close loop may have reached this tab in flight.
        close_tab(s, id);
    } else if !closing {
        invalidate(s, |u| u.mark_tab_changed(id));
    }
}
fn remove_tab(s: &State, id: u64) {
    loading_ui::cancel(s,id);
    let exit = s.borrow().page_fullscreen == Some(id);
    if exit {
        leave_fullscreen(s);
    }
    site::cancel(s, id);
    {
        let mut d = s.borrow_mut();
        d.groups.last.retain(|_,v| *v != id);
        d.groups.pending.remove(&id);
        d.site.notices.remove(&id);
        if d.probe.panel==Some(id){media_diagnostics::stop(&d);d.probe=Default::default();}
        d.probe.watched.retain(|v|*v!=id);
        d.media.clear_media_for_tab(id);
        d.site.browsers.retain(|_, v| *v != id);
        d.site.pending.retain(|_, v| *v != id);
    }
    let (tab, window, next, closing) = {
        let mut d = s.borrow_mut();
        let Some(index) = d.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let t = d.tabs.remove(index);
        sync_lifecycle(&d);
        d.governor.forget(id);
        diagnostics::set_governor_recent_tabs_len(d.governor.recent_tabs.active_count());
        d.ui.dirty.layout=true;
        d.icon_cache.forget(icon_state::Slot::TabClose(id));
        if !d.closing {
            d.closed.push(t.data.clone());
            if d.closed.len() > 10 {
                d.closed.remove(0);
            }
        }
        let next = if d.active == id {
            d.tabs[index..].iter().chain(d.tabs[..index].iter().rev()).filter(|t|manual_discard::selectable(t.lifecycle)).min_by_key(|t|t.data.group_id!=d.groups.active).or_else(||d.tabs.first()).map(|t|t.id)
        } else {
            Some(d.active)
        };
        (t, d.window.clone(), next, d.closing)
    };
    if window.is_some() {
        // Removing a View can synchronously re-enter layout and focus handlers.
        // Do not keep a RefCell guard across CEF calls.
        let bar = s.borrow().bars.first().cloned();
        if let Some(bar) = bar {
            if let Some(mut frame)=tab.button.parent_view(){bar.remove_child_view(Some(&mut frame));}
            bar.remove_child_view(Some(&mut View::from(&tab.close)));
        }
        if let Some(v) = &tab.view {
            let content=s.borrow().content.clone();
            if let Some(content) = content {
                content.remove_child_view(Some(&mut View::from(v)));
            }
        }
    }
    if closing {
        let next = s.borrow().tabs.first().map(|t| t.id);
        if let Some(id) = next {
            s.borrow_mut().active = id;
            close_tab(s, id);
        } else {
            if let Some(w) = window {
                w.close();
            }
        }
    } else if let Some(id) = next {
        activate(s, id)
    } else {
        let home = s.borrow().home.clone();
        new_tab(
            s,
            SavedTab { group_id:None, pinned:false,
                url: home,
                title: "Новая вкладка".into(),
            },
            true,
        )
    }
}
fn navigate(s: &State, input: &str) {
    if input.trim()=="velocity:media-diagnostics"{media_diagnostics::open(s);return}
    if input.trim()=="mayersttly://appearance"{design::command(s,79);return}
    if input.trim()==design::SETTINGS_URL{design::command(s,27);return}
    let engine = s.borrow().engine.clone();
    match resolve(input, &engine) {
        Ok(url) => {
            if current(s).is_none(){let id=s.borrow().active;{let mut d=s.borrow_mut();if let Some(t)=d.tabs.iter_mut().find(|t|t.id==id){t.data.url=url;t.data.title="Загрузка…".into();}}activate(s,id);return;}
            if let Some(b) = current(s) {
                if let Some(f) = b.main_frame() {
                    f.load_url(Some(&CefString::from(url.as_str())));
                }
            }
        }
        Err(e) => {
            s.borrow_mut().error = Some(e.clone());
            if let Some(w) = &s.borrow().window {
                w.set_title(Some(&CefString::from(format!("{e} — Mayersttly").as_str())));
            }
        }
    }
}
fn action(s: &State, command: i32) {
    match command {
        12 => {
            let full = {
                let d = s.borrow();
                d.manual_fullscreen || d.page_fullscreen.is_some()
            };
            if full {
                leave_fullscreen(s)
            } else {
                s.borrow_mut().manual_fullscreen = true;
                sync_fullscreen(s);
            }
        }
        13 => {if s.borrow().menu_open.get(){let w=s.borrow().window.clone();if let Some(w)=w{w.cancel_menu();}}else if s.borrow().resource_panel.is_some() && !s.borrow().manual_fullscreen && s.borrow().page_fullscreen.is_none(){resource_panel::close(s)}else if s.borrow().library.panel.is_some() && !s.borrow().manual_fullscreen && s.borrow().page_fullscreen.is_none(){library::close(s)}else{leave_fullscreen(s)}},
        80..=82 => tabs::command(s,command),
        66..=78 | 6000..=6005=>vault::command(s,command),
        53=>privacy::open_private(s),
        54..=64=>privacy::command(s,command),
        lite_home::TOGGLE=>design::toggle_lite(s),
        memory_budget::FOCUS => resource_panel::focus_budget(s),
        memory_budget::APPLY => resource_panel::apply_budget(s),
        7110 => game_control::update(s, power_state::Event::ToggleGame),
        power_state::TOGGLE => game_control::update(s, power_state::Event::ToggleEco),
        power_state::AUTO => game_control::setting(s),
        9548|9648=>wave::capture(s,command==9648),
        9547=>wave::reader(s),
        9553=>notes::toggle(s),
        9550=>vertical::toggle(s),
        9549=>split::toggle(s),
        9545=>coding::open(s),
        group_data::OPEN=>groups_ui::open(s,None),
        7100=>resource_panel::show(s),
        7101=>resource_panel::close(s),
        7103..=7107=>resource_panel::choose(s,command),
        7102=>resource_panel::release(s),
        37=>design::menu(s),
        36=>library::close(s),
        34=>design::clear_answer(s,true),
        35=>design::clear_answer(s,false),
        7600..=7605 => theme_ui::apply(s,theme::Theme::preset((command-7600) as usize)),
        7606 => theme_ui::open(s),
        27..=33 | 40..=52 | 79 => design::command(s, command),
        20..=26 | 3000..=3019 | 4000..=4019 => library::command(s, command),
        1 => {
            if let Some(b) = current(s) {
                b.go_back();
            }
        }
        2 => {
            if let Some(b) = current(s) {
                b.go_forward();
            }
        }
        3 => {
            let retry = {
                let d = s.borrow();
                if d.site.notices.contains_key(&d.active) {
                    d.tabs
                        .iter()
                        .find(|t| t.id == d.active)
                        .map(|t| t.data.url.clone())
                } else {
                    None
                }
            };
            if let Some(url) = retry {
                if let Some(b) = current(s) {
                    if let Some(f) = b.main_frame() {
                        f.load_url(Some(&CefString::from(url.as_str())));
                    }
                }
                return;
            }
            if let Some(b) = current(s) {
                if b.is_loading() != 0 {
                    let id=s.borrow().active;
                    loading_ui::cancel(s,id);
                    b.stop_load()
                } else {
                    b.reload()
                }
            }
        }
        4 => {
            if current(s).is_none(){let home=s.borrow().home.clone();let id=s.borrow().active;{let mut d=s.borrow_mut();if let Some(t)=d.tabs.iter_mut().find(|t|t.id==id){t.data.url=home;t.data.title="Новая вкладка".into();}}activate(s,id);return;}
            let home = s.borrow().home.clone();
            if let Some(b) = current(s) {
                if let Some(f) = b.main_frame() {
                    f.load_url(Some(&CefString::from(home.as_str())));
                }
            }
        }
        5 => {
            let next=search_engine::next(&s.borrow().engine);
            set_engine(s,next);
        }
        7960|7961|7970..=7981=>extensions::action(s,command),
        7930=>design::settings_section(s,8),
        7931|7932=>profile_ui::action(s,command==7931),
        7920=>update_ui::open(s),
        7902=>isolation_ui::open(s),
        7900=>proxy_ui::open(s),
        extras::TOOL=>{diagnostics::hit::toolbar_zapret_click_count();zapret_ui::open(s)},
        9551=>quick_tools::translate(s),
        7901=>zapret_ui::open(s),
        7800=>media_diagnostics::open(s),
        7700=>set_engine(s,"duckduckgo"),
        6 => {
            let home = s.borrow().home.clone();
            new_tab(
                s,
                SavedTab { group_id:None, pinned:false,
                    url: home,
                    title: "Новая вкладка".into(),
                },
                true,
            );
        }
        7 => {
            let address = s.borrow().address.clone();
            if let Some(a) = address {
                a.request_focus();
                a.select_all(0);
            }
        }
        8 => {
            let id = s.borrow().active;
            close_tab(s, id);
        }
        9 => {
            let tab = s.borrow_mut().closed.pop();
            if let Some(t) = tab {
                new_tab_in(s, t, true);
            }
        }
        10 | 11 => {
            let d = s.borrow();
            let ids = d.tabs.iter().filter(|t|t.data.group_id==d.groups.active && manual_discard::selectable(t.lifecycle)).map(|t|t.id).collect::<Vec<_>>();
            let i = ids.iter().position(|id| *id == d.active).unwrap_or(0);
            let n = ids.len();
            if n > 0 {
                let next = ids[(i + if command == 10 { 1 } else { n - 1 }) % n];
                drop(d);
                activate(s, next);
            }
        }
        n if n < 0 => {
            let key = -(n as i64);
            if key % 2 == 1 {
                close_tab(s, ((key - 1) / 2) as u64)
            } else {
                activate(s, (key / 2) as u64)
            }
        }
        _ => {}
    }
}
// Let the native button callback unwind before its tab/button can be destroyed.
wrap_task! {struct DeferredControlTask{state:Weak<RefCell<Shell>>,command:i32}impl Task{fn execute(&self){if let Some(state)=self.state.upgrade(){action(&state,self.command);}}}}
wrap_button_delegate! {struct Control{state:State,command:i32} impl ViewDelegate{fn preferred_size(&self,_view:Option<&mut View>)->Size{Size{width:if self.command==extras::TOOL{44}else if self.command==65{88}else if self.command==0{1}else if self.command==5{104}else if self.command==36{24}else if (20..=22).contains(&self.command){104}else if self.command<0&&(-self.command)%2==0{130+2*self.state.try_borrow().map(|d|d.appearance.theme.density.delta()).unwrap_or(0)}else if self.command<0{24}else if self.command==24{150}else if self.command==27{84}else if (28..=35).contains(&self.command){210}else if (20..=26).contains(&self.command){64}else if self.command>=4000{90}else{48},height:if self.command==0{38}else{30}}}fn maximum_size(&self,_v:Option<&mut View>)->Size{if self.command<0&&(-self.command)%2==0{Size{width:220,height:34}}else{Size::default()}}} impl ButtonDelegate{fn on_button_pressed(&self,_button:Option<&mut Button>){if matches!(self.command,21|22) && _button.is_some_and(|b|b.id()==self.command)
    && library::toggle_close(&self.state,self.command) { return; }
if self.command==36||self.command>=4000||(self.command<0&&(-self.command)%2==1){let mut task=DeferredControlTask::new(Shared::downgrade(&self.state),self.command);post_task(ThreadId::UI,Some(&mut task));}else{action(&self.state,self.command);}}}}
wrap_textfield_delegate! {struct Address{state:State} impl ViewDelegate{} impl TextfieldDelegate{fn on_key_event(&self,textfield:Option<&mut Textfield>,event:Option<&KeyEvent>)->i32{if let(Some(a),Some(e))=(textfield,event){if e.type_==KeyEventType::RAWKEYDOWN && e.windows_key_code==13{navigate(&self.state,&CefString::from(&a.text()).to_string());return 1}}0}}}
wrap_browser_view_delegate! {struct TabDelegate{state:State}impl ViewDelegate{fn on_focus(&self,v:Option<&mut View>){split::focus(&self.state,v);}} impl BrowserViewDelegate{
fn on_browser_created(&self,view:Option<&mut BrowserView>,_browser:Option<&mut Browser>){if let Some(view)=view{view.set_prefer_accelerators(1);}}
fn browser_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
fn delegate_for_popup_browser_view(&self,_browser_view:Option<&mut BrowserView>,_settings:Option<&BrowserSettings>,_client:Option<&mut Client>,_is_devtools:i32)->Option<BrowserViewDelegate>{Some(TabDelegate::new(self.state.clone()))}
fn on_popup_browser_view_created(&self,_browser_view:Option<&mut BrowserView>,popup:Option<&mut BrowserView>,is_devtools:i32)->i32{if is_devtools!=0{return 0}popup.map(|v|site::queue_popup(&self.state,v)).unwrap_or(0)}
}}
wrap_client! {struct ShellClient{state:State,id:u64} impl Client{
    fn keyboard_handler(&self)->Option<KeyboardHandler>{Some(ShellKeys::new(self.state.clone(),self.id))}
    fn on_process_message_received(&self,browser:Option<&mut Browser>,frame:Option<&mut Frame>,source:ProcessId,message:Option<&mut ProcessMessage>)->i32{let mut browser=browser;let mut frame=frame;let mut message=message;if protection::report(&self.state,self.id,browser.as_deref(),frame.as_deref(),source,message.as_deref()){return 1}
        if scroll::report(&self.state,self.id,browser.as_deref(),frame.as_deref(),source,message.as_deref()){return 1}
        if media::reply(&self.state,self.id,browser.as_deref_mut(),frame.as_deref_mut(),source,message.as_deref_mut())!=0{return 1}vault::reply(&self.state,self.id,browser,frame,source,message)}
    fn permission_handler(&self)->Option<PermissionHandler>{Some(site::Permissions::new(self.state.clone(),self.id))}
    fn request_handler(&self)->Option<RequestHandler>{Some(site::Requests::new(self.state.clone(),self.id))}
    fn jsdialog_handler(&self)->Option<JsdialogHandler>{Some(site::Dialogs::new(self.state.clone(),self.id))}
    fn download_handler(&self)->Option<DownloadHandler>{Some(library::Downloads::new(self.state.clone(),self.id))}
    fn display_handler(&self)->Option<DisplayHandler>{Some(Display::new(self.state.clone(),self.id))}
    fn life_span_handler(&self)->Option<LifeSpanHandler>{Some(Life::new(self.state.clone(),self.id))}
    fn load_handler(&self)->Option<LoadHandler>{Some(Load::new(self.state.clone(),self.id))}
}}
wrap_display_handler! {struct Display{state:State,id:u64} impl DisplayHandler{
fn on_console_message(&self,b:Option<&mut Browser>,_level:LogSeverity,msg:Option<&CefString>,_source:Option<&CefString>,_line:i32)->i32{media_diagnostics::console(&self.state,self.id,b,msg)}

    fn on_fullscreen_mode_change(&self,_browser:Option<&mut Browser>,fullscreen:i32){page_fullscreen(&self.state,self.id,fullscreen!=0);}
    fn on_address_change(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>) {
        if !frame.is_some_and(|f| f.is_main() != 0) { return; }
        let Some(url) = url else { return };
        let url = url.to_string();
        if str_utils::has_scheme(&url, "mayersttly:") { return; }
        if let Some(b)=_browser{scroll::history(&self.state,self.id,b);}
        {
            let mut state = self.state.borrow_mut();
            let Shell { tabs, home, .. } = &mut *state;
            let Some(tab) = tabs.iter_mut().find(|t| t.id == self.id) else { return };
            // Compare before URL parsing canonicalizes the scheme.
            if !str_utils::address_changed(&tab.data.url, &url) { return; }
            let Some(validated) = safe_url(&url, home) else { return };
            tab.data.url = validated;
            tab.last_navigation=Some(Instant::now());
        }
        if self.state.borrow().active==self.id { invalidate(&self.state,UiDirty::url); }
        dirty(&self.state);
    }
    fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
        let Some(title) = title else { return };
        diagnostics::hit::title_event_count();
        let title = title.to_string();
        let (changed, history_changed) = {
            let mut state = self.state.borrow_mut();
            let Shell { tabs, library, .. } = &mut *state;
            let Some(tab) = tabs.iter_mut().find(|t| t.id == self.id) else { return };
            let changed = str_utils::update_title(&mut tab.data.title, &title);
            // Another tab can have visited the same URL with a different title.
            let history_changed = library.data.update_title(&tab.data.url, &title);
            (changed, history_changed)
        };
        if history_changed { mark(&self.state, |f| f.history = true); }
        if !changed { return; }
        invalidate(&self.state,|u|u.mark_tab_changed(self.id));
        dirty(&self.state);
    }
}}
wrap_load_handler! {struct Load{state:State,id:u64}impl LoadHandler{
fn on_load_start(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _transition: TransitionType) {
    let (Some(browser), Some(frame)) = (browser, frame) else { return };
    if frame.is_main() == 0 { return; }
    let browser_id = browser.identifier();
    let Some(id) = self.state.borrow().site.browsers.get(&browser_id).copied() else { return };
    // CEF 158 calls this before OnAddressChange and skips same-document
    // navigations. Read the committed URL only for tracked tabs.
    let committed = CefString::from(&frame.url()).to_string();
    if let Some(t)=self.state.borrow_mut().tabs.iter_mut().find(|t|t.id==id){protection::set(t,[false;5]);}
    media_diagnostics::start(&self.state,id,frame,&committed);
    scroll::start(&self.state,id,browser_id,&committed);
    if self.state.borrow().media.tracks(id) {
        let mut state = self.state.borrow_mut();
        let Shell { tabs, media, .. } = &mut *state;
        if let Some(tab) = tabs.iter().find(|t| t.id == id) {
            media.document_changed(id, &tab.data.url, &committed);
        }
    }
    site::started(&self.state, id);
}
fn on_load_error(&self,browser:Option<&mut Browser>,frame:Option<&mut Frame>,code:Errorcode,_text:Option<&CefString>,failed:Option<&CefString>){if frame.map(|f|f.is_main()!=0).unwrap_or(false){if let Some(b)=browser{let bid=b.identifier();if code.get_raw()==-3{self.state.borrow_mut().progress.loads.abort(self.id);}scroll::failed(&self.state,self.id,bid);let id=self.state.borrow().site.browsers.get(&bid).copied();if let Some(id)=id{site::error(&self.state,id,&failed.map(|u|u.to_string()).unwrap_or_default(),code,(-299..=-200).contains(&code.get_raw()));}}}}
fn on_load_end(&self,browser:Option<&mut Browser>,frame:Option<&mut Frame>,status:i32){
    let (Some(b),Some(f))=(browser,frame) else{return};
    if f.is_main()==0{return}
    if self.state.borrow().probe.watched.contains(&self.id){media_diagnostics::status(&self.state,self.id,&CefString::from(&f.url()).to_string(),status);}
    if (200..400).contains(&status){extensions::inject(&self.state,b,f);}
    scroll::end(&self.state,self.id,b,f,status);
    let mode = self.state.borrow().energy.mode;
    game_control::send(f,mode);
    if (200..400).contains(&status){
        let url=CefString::from(&f.url()).to_string();
        let bid=b.identifier();
        let title={
            let d=self.state.borrow();
            if d.site.browsers.get(&bid)!=Some(&self.id){return}
            d.tabs.iter().find(|t|t.id==self.id).map(|t|t.data.title.clone()).unwrap_or_default()
        };
        library::visit(&self.state,url,title);
    }
}
fn on_loading_state_change(&self,browser:Option<&mut Browser>,loading:i32,_can_go_back:i32,_can_go_forward:i32){
    if let Some(b)=browser{
        loading_ui::change(&self.state,self.id,loading!=0);
        scroll::history(&self.state,self.id,b);
        if loading==0 && let Some(f)=b.main_frame(){scroll::install(&self.state,self.id,b,&f);}
    }
    if self.state.borrow().active==self.id {invalidate(&self.state,|u|u.navigation=true);}
}}}
wrap_life_span_handler! {struct Life{state:State,id:u64}impl LifeSpanHandler{
fn on_after_created(&self,browser:Option<&mut Browser>){if let Some(b)=browser{let id=b.identifier();self.state.borrow_mut().site.browsers.insert(id,self.id);}}
fn on_before_popup(&self,_browser:Option<&mut Browser>,_frame:Option<&mut Frame>,popup_id:i32,target_url:Option<&CefString>,_target_frame_name:Option<&CefString>,_target_disposition:WindowOpenDisposition,user_gesture:i32,_features:Option<&PopupFeatures>,_info:Option<&mut WindowInfo>,client:Option<&mut Option<Client>>,_settings:Option<&mut BrowserSettings>,_extra:Option<&mut Option<DictionaryValue>>,_no_access:Option<&mut i32>)->i32{site::popup(&self.state,self.id,popup_id,&target_url.map(|u|u.to_string()).unwrap_or_default(),user_gesture,client)}
fn on_before_popup_aborted(&self,_browser:Option<&mut Browser>,popup_id:i32){let id=self.state.borrow_mut().site.pending.remove(&(self.id,popup_id));if let Some(id)=id{remove_tab(&self.state,id);}}
fn do_close(&self,_browser:Option<&mut Browser>)->i32{
    let browser_id=_browser.map(|b|b.identifier());
    let (view,window)={
        let mut d=self.state.borrow_mut();
        if browser_id.is_some_and(|b|d.site.browsers.get(&b)!=Some(&self.id)){return 1}
        let w=d.content.clone();
        let v=d.tabs.iter_mut().find(|t|t.id==self.id).and_then(|t|{
            if t.close_reason==Some(CloseReason::Discard){
                if !manual_discard::current(t.lifecycle,t.generation,t.discard_generation){return None}
                return t.view.take()
            }
            t.close_reason=Some(CloseReason::User);
            t.lifecycle=TabLifecycle::Detached;
            t.view.take()
        });
        sync_lifecycle(&d);
        (v,w)
    };
    if let (Some(v),Some(w))=(view,window){w.remove_child_view(Some(&mut View::from(&v)));}
    1
}
fn on_before_close(&self,_browser:Option<&mut Browser>){
    if let Some(b)=_browser.as_deref(){wave::detach(b.identifier());}
    loading_ui::cancel(&self.state,self.id);
    let browser_id=_browser.map(|b|b.identifier());
    let reason={
        let mut d=self.state.borrow_mut();
        if browser_id.is_some_and(|b|d.site.browsers.get(&b)!=Some(&self.id)){return}
        let Some(t)=d.tabs.iter_mut().find(|t|t.id==self.id) else{return};
        if t.lifecycle==TabLifecycle::Discarded{return}
        if t.close_reason==Some(CloseReason::Discard) &&
            !manual_discard::current(t.lifecycle,t.generation,t.discard_generation){return}
        // Discarded tabs retain no document flags, including before reactivation.
        protection::set(t,[false;5]);
        tab_lifecycle::take_reason(&mut t.close_reason)
    };
    match reason{
        CloseReason::User=>remove_tab(&self.state,self.id),
        CloseReason::Discard=>{finish_discard(&self.state,self.id);groups::completed(&self.state,self.id);},
    }
}}}
#[path="auto_discard.rs"]
mod auto_discard;
use super::resource_profiles::{Profile, ProfileSettings};
use super::memory_budget;
use super::power_state;
fn report_budget(d: &Shell) {
    if !d.private {
        diagnostics::budget(d.profile_settings.memory_budget_mb.mb(), d.resources.effective_policy());
    }
}
use super::resource_governor::{GovernorAction, ResourceGovernor};
#[cfg(windows)]
fn start_resources(s: &State) {
    let interval = s.borrow().governor.policy.sampling_interval_ms;
    let Ok(worker) =
        super::resource_sampler::Worker::start(super::resource_monitor::WindowsSampler, interval)
    else {
        return;
    };
    s.borrow_mut().governor.worker = Some(worker);
    schedule_sample(s, 100);
}
fn stop_resources(s: &State) {
    let worker = s.borrow_mut().governor.worker.take();
    if let Some(worker) = worker {
        worker.shutdown(std::time::Duration::from_secs(2));
    }
}

// CEF UI owns the relay and weak reference. No Send workaround for Rc.
// A missing result retries after 100ms, not a blocking receive.
fn schedule_sample(s: &State, delay: u64) {
    let mut task = SampleRelay::new(Shared::downgrade(s));
    if post_delayed_task(ThreadId::UI, Some(&mut task), delay as i64) == 0 {
        stop_resources(s);
    }
}
wrap_task! {struct SampleRelay{state:Weak<RefCell<Shell>>}impl Task{fn execute(&self){
    let Some(s)=self.state.upgrade() else{return};
    let (interval,result)={
        let d=s.borrow();
        let Some(worker)=&d.governor.worker else{return};
        if d.window.is_none(){return}
        (d.governor.policy.sampling_interval_ms,worker.results.try_recv())
    };
    match result{
        Ok(result)=>{
            if let Some(sample)=result{
                let mut task=ApplySample::new(self.state.clone(),RefCell::new(Some(sample)));
                if post_task(ThreadId::UI,Some(&mut task))==0{stop_resources(&s);return}
            }
            schedule_sample(&s,interval);
        }
        Err(std::sync::mpsc::TryRecvError::Empty)=>schedule_sample(&s,100),
        Err(std::sync::mpsc::TryRecvError::Disconnected)=>stop_resources(&s),
    }
}}}
wrap_task! {struct ApplySample{state:Weak<RefCell<Shell>>,sample:RefCell<Option<super::resource_monitor::ResourceSample>>}impl Task{fn execute(&self){
    if let (Some(s),Some(sample))=(self.state.upgrade(),self.sample.take()){
        apply_sample(&s,sample);
    }
}}}

fn apply_sample(s: &State, mut sample: super::resource_monitor::ResourceSample) {
    game_control::update(s, power_state::Event::Sample(power_state::read()));
    let views = {
        let d = s.borrow();
        if d.closing || d.window.is_none() || d.governor.worker.is_none() {
            return;
        }
        d.tabs
            .iter()
            .filter_map(|t| Some((t.id, t.view.clone()?)))
            .collect::<Vec<_>>()
    };
    // Only the UI thread can query CEF. No Shell borrow during these calls.
    if let Some(manager) = task_manager_get() {
        for (id, view) in views {
            let Some(browser) = view.browser() else {
                continue;
            };
            let task = manager.task_id_for_browser_id(browser.identifier());
            let mut info = TaskInfo::default();
            if task >= 0 && manager.task_info(task, Some(&mut info)) != 0 && info.memory >= 0 {
                sample.per_tab_estimate.insert(id, info.memory as u64);
            }
        }
    }
    let (mut governor, monitor, active, mut tabs) = {
        let mut d = s.borrow_mut();
        if d.closing || d.window.is_none() || d.governor.worker.is_none() {
            return;
        }
        if !sample.partial && !d.private {
            let exceeded = d.profile_settings.memory_budget_mb.exceeded(sample.total_private_bytes);
            if exceeded && !d.budget_exceeded { diagnostics::hit::memory_budget_exceeded_count(); }
            d.budget_exceeded = exceeded;
        }
        d.resources.record(sample);
        let tabs = d
            .tabs
            .iter()
            .filter(|t| t.lifecycle == TabLifecycle::Background && t.view.is_some()
                && t.close_reason.is_none() && !t.data.url.is_empty())
            .map(|t| auto_discard::facts(t.id, t.data.pinned, protection::protections_for(&d, t)))
            .collect::<Vec<_>>();
        (
            std::mem::take(&mut d.governor),
            std::mem::take(&mut d.resources),
            Some(d.active),
            tabs,
        )
    };
    // Pure owned data only. No CEF calls or re-entry until the state is restored.
    let changed = governor.plan(&monitor, active, &mut tabs);
    diagnostics::hit::governor_tick_count();
    if changed {
        diagnostics::hit::governor_pressure_transition_count();
    }
    for action in &governor.actions_planned {
        match action {
            GovernorAction::StopPreload => diagnostics::hit::governor_action_stop_preload_count(),
            GovernorAction::FreeTempCaches => diagnostics::hit::governor_action_free_caches_count(),
            GovernorAction::DiscardCandidate(_) => {
                diagnostics::hit::governor_action_discard_candidates_count()
            }
            GovernorAction::DiscardBatch(ids) => {
                for _ in ids {
                    diagnostics::hit::governor_action_discard_candidates_count();
                }
            }
        }
    }
    let pressure = monitor.latest_pressure();
    let actions = governor.actions_planned.clone();
    let skipped = {
        let mut d = s.borrow_mut();
        d.resources = monitor;
        d.governor = governor;
        auto_discard::reserve(&mut d.last_auto_discard_at, pressure, &actions, Instant::now())
    };
    // UI thread. The live guard checks each tab again after CEF getters.
    let report = if skipped {
        auto_discard::AutoDiscardReport { skipped_rate_limit: true, ..Default::default() }
    } else {
        auto_discard::execute_actions(&actions, |id| request_discard(s, id, false))
    };
    s.borrow_mut().auto_discard_report = report;
    tabs::update_indicators(s);
    resource_panel::sampled(s);
}
wrap_window_delegate! {struct MainWindow{state:State,initial:Vec<SavedTab>,selected:usize}
    impl ViewDelegate{
        fn preferred_size(&self,_view:Option<&mut View>)->Size{let area=display_get_primary().map(|d|d.work_area()).unwrap_or(Rect{x:0,y:0,width:1920,height:1080});Size{width:(area.width-48).clamp(800,1280),height:(area.height-48).clamp(500,820)}}
        fn minimum_size(&self,_view:Option<&mut View>)->Size{Size{width:800,height:500}}
        fn on_layout_changed(&self,_view:Option<&mut View>,_bounds:Option<&Rect>){let Ok(mut d)=self.state.try_borrow_mut() else{
                let mut task=RetryBounds::new(Shared::downgrade(&self.state));
                post_task(ThreadId::UI,Some(&mut task));
                return
            };
            let size=_bounds.map(|r|(r.width,r.height));
            if d.ui.bounds==size && (size.is_some() || d.ui.running){return}
            d.ui.bounds=size;
            d.ui.dirty.layout=true;
            drop(d);
            schedule_ui(&self.state);
            library::adapt(&self.state);}
    }
    impl PanelDelegate{}
    impl WindowDelegate{
        fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
        fn can_resize(&self,_window:Option<&mut Window>)->i32{1}fn can_maximize(&self,_window:Option<&mut Window>)->i32{1}fn can_minimize(&self,_window:Option<&mut Window>)->i32{1}
        fn on_window_created(&self,window:Option<&mut Window>){super::startup::record("window_created");let Some(w)=window else{return};self.state.borrow_mut().window=Some(w.clone());privacy::register(&self.state);w.set_background_color(design::colors(&self.state.borrow().appearance).0);
            tabs::install(&self.state,w);resource_panel::install_drag(&self.state,w);design::window_icon(w);let root=w.set_to_box_layout(Some(&box_settings(false))).unwrap();let bars=vec![make_bar(38),make_bar(48)];for bar in &bars{w.add_child_view(Some(&mut View::from(bar)));}
            let mut content_delegate=Bar::new(0);let content=panel_create(Some(&mut content_delegate)).unwrap();content.set_to_fill_layout();
            {let mut d=self.state.borrow_mut();d.bars=bars.clone();d.content=Some(content.clone());}

            let mut rail_delegate=Rail::new();let rail=panel_create(Some(&mut rail_delegate)).unwrap();rail.set_to_box_layout(Some(&box_settings(false)));self.state.borrow_mut().rail=Some(rail.clone());
            for (i,label) in ["←","→","↻","⌂","Google","+"].iter().enumerate(){let mut delegate=Control::new(self.state.clone(),i as i32+1);let button=label_button_create(Some(&mut delegate),Some(&CefString::from(*label))).unwrap();if i!=5{let bar=if i==3{&rail}else{&bars[1]};bar.add_child_view(Some(&mut View::from(&button)));}button.set_id(i as i32+1);button.set_accessible_name(Some(&CefString::from(["Назад","Вперёд","Обновить","Новая вкладка","Поисковая система","Добавить вкладку"][i])));self.state.borrow_mut().controls.push(button);}
            for(c,label)in [(23,"☆"),(20,"◷"),(21,"☆"),(22,"↓")]{let mut d=Control::new(self.state.clone(),c);let b=label_button_create(Some(&mut d),Some(&CefString::from(label))).unwrap();b.set_id(c);b.set_accessible_name(Some(&CefString::from(match c{20=>"История",21=>"Закладки",22=>"Загрузки",_=>"Добавить в закладки"})));let target=if c==23{&bars[1]}else{&rail};target.add_child_view(Some(&mut View::from(&b)));self.state.borrow_mut().controls.push(b);}
            for(c,text)in [(11,"‹"),(10,"›")]{let mut d=Control::new(self.state.clone(),c);let b=label_button_create(Some(&mut d),Some(&CefString::from(text))).unwrap();b.set_id(c);b.set_accessible_name(Some(&CefString::from(if c==11{"Предыдущая вкладка"}else{"Следующая вкладка"})));bars[0].add_child_view(Some(&mut View::from(&b)));self.state.borrow_mut().controls.push(b);}
            let mut spacer_delegate=Bar::new(0);let spacer=panel_create(Some(&mut spacer_delegate)).unwrap();rail.add_child_view(Some(&mut View::from(&spacer)));if let Some(l)=rail.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&spacer)),1);}
            let mut d=Control::new(self.state.clone(),27);let settings=label_button_create(Some(&mut d),Some(&CefString::from("⚙"))).unwrap();settings.set_id(27);settings.set_accessible_name(Some(&CefString::from("Настройки")));rail.add_child_view(Some(&mut View::from(&settings)));self.state.borrow_mut().controls.push(settings);
            quick_tools::install(&self.state,&bars[1]);update_ui::install(&self.state,&bars[1]);
            for(c,text,name)in [(22,"↓","Загрузки"),(37,"☰","Меню браузера")]{let mut d=Control::new(self.state.clone(),c);let b=label_button_create(Some(&mut d),Some(&CefString::from(text))).unwrap();b.set_id(c);b.set_accessible_name(Some(&CefString::from(name)));bars[1].add_child_view(Some(&mut View::from(&b)));self.state.borrow_mut().controls.push(b);}
            if self.state.borrow().private{let mut d=Control::new(self.state.clone(),65);let b=label_button_create(Some(&mut d),Some(&CefString::from("Приватно"))).unwrap();b.set_enabled(0);b.set_accessible_name(Some(&CefString::from("Приватное окно: данные сессии не сохраняются")));bars[0].add_child_view(Some(&mut View::from(&b)));self.state.borrow_mut().controls.push(b);}
            let mut notice_delegate=Control::new(self.state.clone(),0);let notice=label_button_create(Some(&mut notice_delegate),Some(&CefString::from(""))).unwrap();notice.set_enabled(0);w.add_child_view(Some(&mut View::from(&notice)));self.state.borrow_mut().notice=Some(notice);
            let mut delegate=Address::new(self.state.clone());let address=textfield_create(Some(&mut delegate)).unwrap();address.set_accessible_name(Some(&CefString::from("Адресная строка")));address.set_placeholder_text(Some(&CefString::from("Адрес или поиск · g запрос · y запрос")));bars[1].add_child_view_at(Some(&mut View::from(&address)),3);if let Some(l)=bars[1].get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&address)),1);}self.state.borrow_mut().address=Some(address);
            let mut workspace_delegate=Bar::new(0);let workspace=panel_create(Some(&mut workspace_delegate)).unwrap();let flex=workspace.set_to_box_layout(Some(&box_settings(true))).unwrap();workspace.add_child_view(Some(&mut View::from(&rail)));workspace.add_child_view(Some(&mut View::from(&content)));flex.set_flex_for_view(Some(&mut View::from(&content)),1);w.add_child_view(Some(&mut View::from(&workspace)));root.set_flex_for_view(Some(&mut View::from(&workspace)),1);self.state.borrow_mut().workspace=Some(workspace);
            super::startup::record("controls_created");
            restore_tabs(&self.state, &self.initial, self.selected);
            super::startup::record("initial_tab_activated");
            for (cmd,key,shift,ctrl) in [(70,83,1,1),(71,70,1,1),(53,78,1,1),(54,73,1,1),(palette_model::OPEN,80,1,1),(palette_model::PIN,68,1,1),(81,37,1,1),(82,39,1,1),(27,188,0,1),(7,76,0,1),(6,84,0,1),(8,87,0,1),(9,84,1,1),(3,116,0,0),(10,9,0,1),(11,9,1,1),(23,68,0,1),(20,72,0,1),(22,74,0,1),(12,122,0,0),(13,27,0,0)]{w.set_accelerator(cmd,key,shift,ctrl,0,1);}
            super::startup::record("window_show_enter");w.show();super::startup::record("window_show_returned");layout(&self.state);library::check(&self.state);site::check(&self.state);
            #[cfg(windows)]
            start_resources(&self.state);
            super::startup::record("window_ready");
            if !global_switch("velocity-shell-check").is_empty(){let mut task=ShellCheck::new(self.state.clone(),0);post_delayed_task(ThreadId::UI,Some(&mut task),2000);}
        }
        fn on_window_fullscreen_transition(&self,_window:Option<&mut Window>,completed:i32){if completed!=0{invalidate(&self.state,|u|u.layout=true);}}
        fn on_accelerator(&self,_window:Option<&mut Window>,command_id:i32)->i32{self.state.borrow_mut().site.last_accelerator=command_id;if command_id==13{let d=self.state.borrow();if !d.manual_fullscreen&&d.page_fullscreen.is_none()&&d.resource_panel.is_none()&&d.library.panel.is_none()&&!d.menu_open.get(){return 0}}if command_id==palette_model::OPEN{command_palette::open(&self.state)}else{action(&self.state,command_id)}1}
        fn can_close(&self,_window:Option<&mut Window>)->i32{
            if self.state.borrow().tabs.is_empty(){return 1}
            if self.state.borrow().closing { return 0; }
            // Capture before close_tab removes tabs. Unload may still cancel exit.
            {
                let mut s = self.state.borrow_mut();
                if !s.private {
                    let mut flags = s.changes.get();
                    flags.session = true;
                    s.changes.set(flags);
                }
                s.closing = true;
            }
            submit_changes(&self.state);
            let id=self.state.borrow().active;close_tab(&self.state,id);0
        }
        fn on_window_destroyed(&self,_window:Option<&mut Window>){if self.state.borrow().game_mode.enabled { diagnostics::game_closed(); }
            if self.state.borrow().energy.mode.eco() { diagnostics::eco_closed(); }
            notes::close(&self.state);coding::close(&self.state);stop_resources(&self.state);resource_panel::close(&self.state);let ids=self.state.borrow().tabs.iter().map(|t|t.id).collect::<Vec<_>>();for id in ids{site::cancel(&self.state,id);}library::close(&self.state);design::clear_answer(&self.state,false);design::close(&self.state);privacy::close_dialog(&self.state);vault::lock(&self.state);let mut s=self.state.borrow_mut();s.window=None;s.updates=Default::default();s.controls.clear();s.bars.clear();s.content=None;s.workspace=None;s.vertical=None;s.rail=None;s.notice=None;s.address=None;s.progress=Default::default();s.context=None;diagnostics::set_lifecycle(s.window_id,None);drop(s);finish_saves(&self.state);privacy::destroyed(&self.state);}
    }
}
pub fn launch() {
    let profile = profile();
    let appearance = design::read(&profile);
    diagnostics::lite_home(appearance.lite_home);
    let mut home = design::home(&appearance,"google");
    let saved = fs::metadata(profile.join("session.json"))
        .ok()
        .filter(|m| m.len() < 512 * 1024)
        .and_then(|_| fs::read(profile.join("session.json")).ok())
        .and_then(|b| serde_json::from_slice::<Session>(&b).ok())
        .filter(|v| v.version == 1);
    let mut selected = 0;
    let mut engine = "google".to_string();
    let mut initial = vec![];
    let mut metadata = (vec![], None);
    if let Some(session) = saved {
        metadata = (session.groups, session.active_group);
        engine=search_engine::restore(&session.engine).into();
        home=design::home(&appearance,&engine);
        for (index, mut tab) in session.tabs.into_iter().take(32).enumerate() {
            if let Some(url) = safe_url(&tab.url, &home) {
                tab.url = url;
                if index == session.active { selected = initial.len(); }
                initial.push(tab);
            }
        }
    }
    let explicit = global_switch("url");
    if !explicit.is_empty() {
        if let Some(url) = safe_url(&explicit, &home) {
            metadata = Default::default();
            initial = vec![SavedTab { group_id:None, pinned:false,
                url,
                title: "Загрузка…".into(),
            }];
            selected = 0;
        }
    }
    if initial.is_empty() {
        initial.push(SavedTab { group_id:None, pinned:false,
            url: home.clone(),
            title: "Новая вкладка".into(),
        });
    }
    let (groups, selected) = group_data::Book::restore(metadata.0, &mut initial, selected, metadata.1);
    open_window(profile,appearance,engine,home,initial,selected,false,groups);
}
fn open_window(profile:PathBuf,appearance:design::Preferences,engine:String,home:String,initial:Vec<SavedTab>,selected:usize,private:bool,groups:group_data::Book){
    let context=if private{request_context_create_context(Some(&RequestContextSettings::default()),None)}else{request_context_get_global_context()};
    if context.is_none(){return}
    let privacy=privacy::read(&profile,private);
    diagnostics::hit::shell_created_count();
    let profile_settings = if private { ProfileSettings::default() } else { super::resource_profiles::engine_flags::START.get().copied().unwrap_or_else(||ProfileSettings::load(&profile)) };
    if !private { diagnostics::power(2,None,profile_settings.auto_eco_on_battery); }
    let resource_profile = profile_settings.active;
    let mut resources = Default::default();
    let mut governor = ResourceGovernor::default();
    resource_profile.install(&mut resources, &mut governor);
    resources.set_budget_policy(profile_settings.memory_budget_mb.policy());
    if !private { diagnostics::budget(profile_settings.memory_budget_mb.mb(),resources.effective_policy()); }
    if !private { diagnostics::profile_active(resource_profile as u64); }
    let extensions=extensions::restore(&profile,private);
    let state = Shared::new(RefCell::new(Shell {
        extensions,
        updates: Default::default(),
        palette: None,
        vertical:None, split:None,last_tab:None,
        notes:None,
        coding: None,
        progress: Default::default(),
        resource_panel: None,
        resource_events: [None;3],
        energy: Default::default(),
        game_mode: Default::default(),
        resources, resource_profile, profile_settings, budget_exceeded: false,
        governor,
        last_auto_discard_at: None,
        auto_discard_report: Default::default(),
        probe:Default::default(),vault:vault::Vault::default(),media:media::Media::default(),private,context,window_id:privacy::next_id(),privacy,
        window: None,
        ui:Default::default(),icon_cache: Default::default(),appearance,applied_theme:Default::default(),menu_open:std::cell::Cell::new(false),clear_window:None,settings_ui:design::SettingsUi::default(),
        address: None,
        controls: vec![],
        tabs: vec![],
        active: 0,
        next_id: 1,
        engine,
        library: if private { library::Library::default() } else {
            let loaded = library::read(&profile);
            super::startup::record("library_loaded");
            loaded
        },
        site: site::Sites::default(),
        notice: None,
        bars: vec![],
        content: None,workspace:None,rail:None,
        manual_fullscreen: false,
        page_fullscreen: None,last_switch_epoch_ms:0.0,
        profile,
        home,
        closing: false,
        save_pending: false,
        checking_save: false,
        writer: Default::default(),
        changes: Default::default(),
        groups,
        closed: vec![],
        error: None,
    }));
    privacy::apply(&state);
    let mut delegate = MainWindow::new(state, initial, selected);
    window_create_top_level(Some(&mut delegate));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn internal_url_allowlist(){assert_eq!(safe_url(design::SETTINGS_URL,""),Some(design::SETTINGS_URL.into()));assert!(safe_url("mayersttly://other","").is_none());}
    #[test]
    fn query_is_encoded() {
        let u = url::Url::parse(&resolve("y кот & dog#?", "google").unwrap()).unwrap();
        assert_eq!(u.host_str(), Some("yandex.ru"));
        assert_eq!(
            u.query_pairs().collect::<Vec<_>>(),
            vec![("text".into(), "кот & dog#?".into())]
        );
    }
    #[test]
    fn local_and_external_urls() {
        assert_eq!(
            resolve("localhost:8080/a", "google").unwrap(),
            "http://localhost:8080/a"
        );
        assert_eq!(
            resolve("localhost.evil.test", "google").unwrap(),
            "https://localhost.evil.test/"
        );
        assert!(resolve("javascript:alert(1)", "google").is_err());
        assert!(safe_url("https://user:password@example.com/", "").is_none());
    }
}

// Explicit developer-only smoke check; never enabled for normal browsing.
wrap_task! {struct ShellCheck{state:State,step:i32} impl Task{fn execute(&self){
    let path=global_switch("velocity-shell-check");
    match self.step {
        0=>{let before=snapshot(&self.state.borrow());let _=fs::write(format!("{path}.initial.json"),serde_json::to_vec_pretty(&before).unwrap());action(&self.state,6);action(&self.state,5);},
        1=>{action(&self.state,8);},
        2=>{action(&self.state,9);},
        _=>{let d=self.state.borrow();let report=serde_json::json!({"session":snapshot(&d),"created_views":d.tabs.iter().filter(|t|t.view.is_some()).count(),"controls":d.controls.len(),"address":d.address.is_some(),"error":d.error});let _=fs::write(&path,serde_json::to_vec_pretty(&report).unwrap());let w=d.window.clone();drop(d);if let Some(w)=w{w.close();}return;}
    }
    let mut next=ShellCheck::new(self.state.clone(),self.step+1);post_delayed_task(ThreadId::UI,Some(&mut next),1500);
}}}

fn shortcut(e:&KeyEvent)->Option<i32>{if e.type_!=KeyEventType::RAWKEYDOWN||e.modifiers&(8|128)!=0{return None}let shift=e.modifiers&2!=0;let ctrl=e.modifiers&4!=0;if ctrl{match(e.windows_key_code,shift){(83,true)=>Some(70),(70,true)=>Some(71),(78,true)=>Some(53),(73,true)=>Some(54),(key @ (80|68),true)=>palette_model::shifted(key),(37,true)=>Some(81),(39,true)=>Some(82),(188,false)=>Some(27),(76,false)=>Some(7),(84,false)=>Some(6),(87,false)=>Some(8),(84,true)=>Some(9),(9,false)=>Some(10),(9,true)=>Some(11),(68,false)=>Some(23),(72,false)=>Some(20),(74,false)=>Some(22),_=>None}}else if !shift{match e.windows_key_code{116=>Some(3),122=>Some(12),27=>Some(13),_=>None}}else{None}}
wrap_keyboard_handler!{struct ShellKeys{state:State,id:u64}impl KeyboardHandler{
#[cfg(windows)]
fn on_pre_key_event(&self,_browser:Option<&mut Browser>,event:Option<&KeyEvent>,_os_event:Option<&mut cef::sys::MSG>,_is_shortcut:Option<&mut i32>)->i32{let Some(cmd)=event.and_then(shortcut)else{return 0};{let d=self.state.borrow();if d.active!=self.id{return 0}if cmd==13&&!d.manual_fullscreen&&d.page_fullscreen.is_none()&&d.resource_panel.is_none()&&d.library.panel.is_none()&&!d.menu_open.get(){return 0}}self.state.borrow_mut().site.last_accelerator=cmd;if cmd==palette_model::OPEN{command_palette::open(&self.state)}else{action(&self.state,cmd)}1}
}}
