use super::scroll_state::{self, DiscardWarning, Outcome};
use super::*;

pub(super) fn discard_warnings_for(tab: &Tab) -> Vec<DiscardWarning> {
    scroll_state::warnings_for(
        tab.last_nav_post,
        tab.has_bf_history,
        tab.has_spa_state,
        tab.scroll,
    )
}
pub(super) fn count(outcome: Outcome) {
    match outcome {
        Outcome::Restored => diagnostics::hit::scroll_restored_count(),
        Outcome::Skipped => diagnostics::hit::scroll_restore_skipped_count(),
        Outcome::None => {}
    }
}

// Read all CEF values first. Bind replies to the live browser, document
// token and Shell tab ID, never a tab ID supplied by the page.
fn update(s: &State, id: u64, browser_id: i32, apply: impl FnOnce(&mut Tab)) {
    let mut d = s.borrow_mut();
    if d.site.browsers.get(&browser_id) != Some(&id) {
        return;
    }
    if let Some(t) = d.tabs.iter_mut().find(|t| {
        t.id == id && matches!(t.lifecycle, TabLifecycle::Active | TabLifecycle::Background)
    }) {
        apply(t);
    }
}
pub(super) fn before(s: &State, id: u64, b: &Browser, post: bool) {
    let bid = b.identifier();
    update(s, id, bid, |t| t.pending_post = post);
}
pub(super) fn start(s: &State, id: u64, bid: i32, url: &str) {
    update(s, id, bid, |t| {
        t.last_nav_post = scroll_state::commit_post(&mut t.pending_post);
        if t.last_nav_post {
            diagnostics::hit::post_navigation_detected_count();
        }
        t.has_spa_state = false;
        count(t.scroll.start(t.data.url == url));
    });
}
pub(super) fn history(s: &State, id: u64, b: &Browser) {
    let bid = b.identifier();
    let has = b.can_go_back() != 0 || b.can_go_forward() != 0;
    update(s, id, bid, |t| {
        if has && !t.has_bf_history {
            diagnostics::hit::bf_history_detected_count();
        }
        t.has_bf_history = has;
    });
}
pub(super) fn failed(s: &State, id: u64, bid: i32) {
    update(s, id, bid, |t| {
        t.pending_post = false;
        count(t.scroll.fail());
    });
}
pub(super) fn end(s: &State, id: u64, b: &Browser, f: &Frame, status: i32) {
    let bid = b.identifier();
    if !(200..400).contains(&status) {
        failed(s, id, bid);
        return;
    }
    update(s, id, bid, |t| t.scroll.ended = true);
    if b.is_loading() == 0 {
        install(s, id, b, f);
    }
}
wrap_task! {struct ScrollTimeout{state:Weak<RefCell<Shell>>,id:u64,bid:i32,token:i32}impl Task{
    fn execute(&self){
        if let Some(s)=self.state.upgrade(){
            update(&s,self.id,self.bid,|t|count(t.scroll.timeout(self.token)));
        }
    }
}}
pub(super) fn install(s: &State, id: u64, b: &Browser, f: &Frame) {
    let bid = b.identifier();
    let url = CefString::from(&f.url()).to_string();
    if !url.starts_with("https://") && !url.starts_with("http://") {
        failed(s, id, bid);
        return;
    }
    let mut job = None;
    update(s, id, bid, |t| job = t.scroll.install());
    let Some((token, target)) = job else { return };
    if let Some(mut msg) = process_message_create(Some(&CefString::from("mayer.scroll.install"))) {
        if let Some(a) = msg.argument_list() {
            a.set_int(0, token);
            a.set_int(1, target.unwrap_or(-1));
            a.set_string(2, Some(&CefString::from(url.as_str())));
            f.send_process_message(ProcessId::RENDERER, Some(&mut msg));
        }
    }
    if target.is_some() {
        let mut timeout = ScrollTimeout::new(Shared::downgrade(s), id, bid, token);
        if post_delayed_task(ThreadId::UI, Some(&mut timeout), 5000) == 0 {
            update(s, id, bid, |t| count(t.scroll.timeout(token)));
        }
    }
}
pub(super) fn report(
    s: &State,
    id: u64,
    browser: Option<&Browser>,
    frame: Option<&Frame>,
    source: ProcessId,
    message: Option<&ProcessMessage>,
) -> bool {
    let (Some(b), Some(f), Some(m)) = (browser, frame, message) else {
        return false;
    };
    if source != ProcessId::RENDERER
        || CefString::from(&m.name()).to_string() != "mayer.scroll.report"
    {
        return false;
    }
    if f.is_main() == 0 {
        return true;
    }
    let Some(a) = m.argument_list() else {
        return true;
    };
    if a.size() != 3
        || a.get_type(0) != ValueType::INT
        || a.get_type(1) != ValueType::INT
        || a.get_type(2) != ValueType::BOOL
    {
        return true;
    }
    let (token, y, spa, bid) = (a.int(0), a.int(1), a.bool(2) != 0, b.identifier());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    update(s, id, bid, |t| {
        let changed = t.scroll.y != Some(y);
        if let Some(result) = t.scroll.capture(token, y, now) {
            count(result);
            if changed {
                diagnostics::hit::scroll_captured_count();
            }
            if spa && !t.has_spa_state {
                diagnostics::hit::spa_state_detected_count();
            }
            t.has_spa_state = spa;
        }
    });
    true
}
