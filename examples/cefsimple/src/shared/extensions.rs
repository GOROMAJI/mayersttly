use super::*;
use extension_model::Extension;
use serde_json::json;
use std::ffi::c_void;
#[repr(C)]
struct Browse {
    owner: *mut c_void,
    root: *const c_void,
    label: *mut u16,
    title: *const u16,
    flags: u32,
    callback: usize,
    param: isize,
    image: i32,
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn SHBrowseForFolderW(b: *mut Browse) -> *mut c_void;
    fn SHGetPathFromIDListW(p: *const c_void, out: *mut u16) -> i32;
}
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(p: *mut c_void);
}
fn choose(s: &State) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let w = s.borrow().window.clone()?;
    let title: Vec<u16> = "Папка расширения с manifest.json\0"
        .encode_utf16()
        .collect();
    let mut buf = [0u16; 520];
    let mut b = Browse {
        owner: w.window_handle().0 as _,
        root: std::ptr::null(),
        label: buf.as_mut_ptr(),
        title: title.as_ptr(),
        flags: 0x51,
        callback: 0,
        param: 0,
        image: 0,
    };
    unsafe {
        let id = SHBrowseForFolderW(&mut b);
        if id.is_null() {
            return None;
        }
        let ok = SHGetPathFromIDListW(id, buf.as_mut_ptr());
        CoTaskMemFree(id);
        if ok == 0 {
            return None;
        }
    }
    Some(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|v| *v == 0)?]).into())
}
pub(super) fn restore(profile: &std::path::Path, private: bool) -> Vec<Extension> {
    if private {
        return vec![];
    }
    let file = profile.join("extensions-v1.json");
    if !file.exists() {
        return vec![];
    }
    let data = fs::metadata(&file)
        .ok()
        .filter(|m| m.len() <= 12 * 1024 * 1024)
        .and_then(|_| fs::read(file).ok())
        .and_then(|b| serde_json::from_slice::<Vec<Extension>>(&b).ok())
        .filter(|v| v.len() <= 4);
    data.unwrap_or_else(|| {
        diagnostics::hit::extension_error_count();
        vec![]
    })
}
pub(super) fn page(
    s: &State,
    body: &Panel,
    c: &mut Vec<LabelButton>,
    l: &mut Vec<(LabelButton, bool)>,
) {
    let label = |text: &str, l: &mut Vec<_>| design::settings_label(s, body, text, false, l);
    if s.borrow().private {
        label("В приватном окне расширения отключены", l);
        return;
    }
    design::settings_actions(s, body, &[(7961, "Загрузить расширение")], c);
    label(
        "Доступ к страницам · только доверенные папки. После изменений обновите вкладки.",
        l,
    );
    let d = s.borrow();
    for (i, e) in d.extensions.iter().enumerate() {
        let id = 7970 + i as i32 * 3;
        label(&format!("{} · {}", e.name, e.version), l);
        let mut actions = vec![
            (
                id,
                if e.enabled {
                    "Отключить"
                } else {
                    "Включить"
                },
            ),
            (id + 1, "Удалить"),
        ];
        if e.enabled && e.popup.is_some() {
            actions.push((id + 2, "Открыть"))
        }
        design::settings_actions(s, body, &actions, c);
    }
}
pub(super) fn action(s: &State, id: i32) {
    if s.borrow().private {
        return;
    }
    if id == 7960 {
        design::settings_section(s, 9);
        return;
    }
    if let Err(e) = change(s, id) {
        diagnostics::hit::extension_error_count();
        quick_tools::message(s, "Расширения", &e, false);
    }
}
fn change(s: &State, id: i32) -> Result<(), String> {
    let mut list = s.borrow().extensions.clone();
    let mut loaded = false;
    let enabled;
    if id == 7961 {
        if list.len() >= 4 {
            return Err("Установлено четыре расширения. Сначала удалите одно.".into());
        }
        let Some(dir) = choose(s) else { return Ok(()) };
        let e = extension_model::load(&dir)?;
        if list.iter().any(|x| x.name == e.name) {
            return Err("Уже установлено. Удалите предыдущую копию.".into());
        }
        if !quick_tools::message(s, "Права расширения", &e.consent(), true) {
            return Ok(());
        }
        loaded = true;
        enabled = true;
        list.push(e);
    } else {
        let i = ((id - 7970) / 3) as usize;
        let Some(e) = list.get_mut(i) else {
            return Ok(());
        };
        match (id - 7970) % 3 {
            0 => {
                e.enabled = !e.enabled;
                enabled = e.enabled;
            }
            1 => {
                list.remove(i);
                enabled = false;
            }
            _ => {
                if let Some(url) = e.popup_url() {
                    if s.borrow().tabs.len() >= 32 {
                        return Err("Лимит вкладок".into());
                    }
                    super::new_tab(
                        s,
                        SavedTab {
                            url,
                            title: e.name.clone(),
                            pinned: false,
                            group_id: None,
                        },
                        true,
                    )
                }
                return Ok(());
            }
        }
    }
    let file = s.borrow().profile.join("extensions-v1.json");
    let bytes = serde_json::to_vec(&list).map_err(|e| e.to_string())?;
    if bytes.len() > 12 * 1024 * 1024 {
        return Err("Слишком большой пакет".into());
    }
    profile_transfer::write(&file, &bytes)?;
    s.borrow_mut().extensions = list;
    if loaded {
        diagnostics::hit::extension_loaded_count()
    }
    if enabled {
        diagnostics::hit::extension_enabled_count()
    }
    design::settings_section(s, 9);
    Ok(())
}
fn active(s: &State, e: &Shared<Extension>) -> bool {
    s.borrow()
        .extensions
        .iter()
        .any(|x| x.enabled && x.name == e.name && x.version == e.version && x.code == e.code)
}
pub(super) fn inject(s: &State, b: &Browser, f: &Frame) {
    let d = s.borrow();
    if d.private || d.extensions.is_empty() {
        return;
    }
    let url = CefString::from(&f.url()).to_string();
    let jobs = d
        .extensions
        .iter()
        .filter_map(|e| Some((Shared::new(e.clone()), e.script(&url)?)))
        .collect::<Vec<_>>();
    drop(d);
    for (e, script) in jobs {
        let browser = b.clone();
        let doc = url.clone();
        wave::for_browser(s, b.clone(), "Page.getFrameTree", json!({}), move |s, v| {
            let frame = &v["frameTree"]["frame"];
            if frame["url"].as_str() != doc.split('#').next() || !active(s, &e) {
                return;
            }
            let Some(id) = frame["id"].as_str() else {
                diagnostics::hit::extension_error_count();
                return;
            };
            wave::for_browser(
                s,
                browser.clone(),
                "Page.createIsolatedWorld",
                json!({"frameId":id,"worldName":format!("Mayer/{}",e.name),"grantUniveralAccess":false}),
                move |s, v| {
                    let Some(ctx) = v["executionContextId"].as_i64().filter(|id| *id > 0) else {
                        diagnostics::hit::extension_error_count();
                        return;
                    };
                    if !active(s, &e) {
                        return;
                    }
                    wave::for_browser(
                        s,
                        browser,
                        "Runtime.evaluate",
                        json!({"contextId":ctx,"expression":script,"allowUnsafeEvalBlockedByCSP":false,"timeout":1500}),
                        |_, v| {
                            if v.is_null() || v.get("exceptionDetails").is_some() {
                                diagnostics::hit::extension_error_count()
                            }
                        },
                    );
                },
            );
        });
    }
}
