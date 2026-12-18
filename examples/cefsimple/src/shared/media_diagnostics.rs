use super::*;
pub fn url() -> Option<String> {
    let path = std::env::current_exe()
        .ok()?
        .parent()?
        .join("assets/media-diagnostics.html");
    Some(url::Url::from_file_path(path).ok()?.into())
}
pub fn open(s: &State) {
    let Some(page) = url() else { return };
    let existing = {
        let d = s.borrow();
        d.tabs
            .iter()
            .find(|t| t.data.url == page && t.data.group_id == d.groups.active)
            .map(|t| t.id)
    };
    if let Some(id) = existing {
        activate(s, id);
        return;
    }
    if s.borrow().tabs.len() >= 32 {
        return;
    }
    diagnostics::hit::media_diagnostics_opened_count();
    let id = s.borrow().next_id;
    s.borrow_mut().probe.panel = Some(id);
    new_tab(
        s,
        SavedTab {
            group_id: None,
            pinned: false,
            url: page,
            title: "Диагностика медиа".into(),
        },
        true,
    );
}
pub fn gpu(d: &Shell) -> Option<bool> {
    let m = d.resources.latest()?;
    if m.gpu_process_private_bytes > 0 {
        Some(true)
    } else if m.partial {
        None
    } else {
        Some(false)
    }
}
fn run(f: &Frame, js: &str) {
    f.execute_java_script(Some(&CefString::from(js)), None, 0);
}
fn update(s: &State) {
    let (view, v) = {
        let Ok(d) = s.try_borrow() else { return };
        let Some(id) = d.probe.panel else { return };
        let mut v = serde_json::json!({});
        d.probe.publish(&mut v, gpu(&d));
        (
            d.tabs
                .iter()
                .find(|t| t.id == id)
                .and_then(|t| t.view.clone()),
            v,
        )
    };
    if let Some(f) = view.and_then(|v| v.browser()).and_then(|b| b.main_frame()) {
        if Some(CefString::from(&f.url()).to_string()) == url() {
            run(&f, &format!("window.showProbe?.({v})"));
        }
    }
}
pub fn watch(s: &State, parent: u64, id: u64, target: &str) {
    if media_probe::service(target).is_none() {
        return;
    }
    let mut d = s.borrow_mut();
    if d.probe.panel == Some(parent) {
        d.probe.watched.push(id);
    }
}
pub fn start(s: &State, id: u64, f: &Frame, page: &str) {
    let mut d = s.borrow_mut();
    if d.probe.panel == Some(id) && Some(page) != url().as_deref() {
        stop(&d);
        d.probe = Default::default();
    }
    if d.probe.watched.contains(&id) && media_probe::service(page).is_some() {
        drop(d);
        run(f, include_str!("media_watch.js"));
    }
}
pub fn status(s: &State, id: u64, page: &str, status: i32) {
    let Some(site) = media_probe::service(page) else {
        return;
    };
    let mut d = s.borrow_mut();
    if !d.probe.watched.contains(&id) {
        return;
    }
    d.probe.record(
        site,
        match status {
            200..=299 if site == "Spotify" && page.starts_with("https://www.spotify.com/") => {
                "регион недоступен"
            }
            200..=299 => "HTTP 2xx",
            300..=399 => "HTTP 3xx",
            400..=499 => "HTTP 4xx",
            500..=599 => "HTTP 5xx",
            _ => "load_failed",
        },
    );
    drop(d);
    update(s);
}
pub fn console(s: &State, id: u64, b: Option<&mut Browser>, msg: Option<&CefString>) -> i32 {
    let Ok(d) = s.try_borrow() else { return 0 };
    if d.probe.panel != Some(id) && !d.probe.watched.contains(&id) {
        return 0;
    }
    drop(d);
    let Some(msg) = msg else { return 0 };
    let line = msg.to_string();
    let Some(data) = line.strip_prefix("MST33:") else {
        return 0;
    };
    let Some(f) = b.and_then(|b| b.main_frame()) else {
        return 0;
    };
    let page = CefString::from(&f.url()).to_string();
    let Ok(mut d) = s.try_borrow_mut() else {
        return 0;
    };
    if d.probe.panel == Some(id) && Some(page.as_str()) == url().as_deref() {
        if data != "refresh" && !d.probe.results(data) {
            return 1;
        }
        if d.probe.disk.is_none() {
            let mut roots = vec![d.profile.clone(), d.profile.join("Default")];
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    roots.push(dir.to_owned());
                }
            }
            d.probe.disk = Some(roots.iter().any(|p| {
                let w = p.join("WidevineCdm");
                p.join("widevinecdm.dll").is_file()
                    || dll(&w)
                    || std::fs::read_dir(w)
                        .is_ok_and(|it| it.take(32).flatten().any(|e| dll(&e.path())))
            }));
        }
    } else if let Some(site) = media_probe::service(&page) {
        if d.probe.record(site, data) {
            diagnostics::hit::eme_errors_count();
        }
    } else {
        return 0;
    }
    drop(d);
    update(s);
    1
}
fn dll(p: &std::path::Path) -> bool {
    p.join("widevinecdm.dll").is_file()
        || p.join("_platform_specific/win_x64/widevinecdm.dll")
            .is_file()
}

pub fn stop(d: &Shell) {
    for t in d.tabs.iter().filter(|t| d.probe.watched.contains(&t.id)) {
        if let Some(f) = t
            .view
            .as_ref()
            .and_then(|v| v.browser())
            .and_then(|b| b.main_frame())
        {
            if media_probe::service(&CefString::from(&f.url()).to_string()).is_some() {
                run(&f, "window.__mst33Stop?.()");
            }
        }
    }
}
