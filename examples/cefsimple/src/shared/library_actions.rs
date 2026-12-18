use std::path::Path;

pub fn close_on_click(open: bool, mode: i32, id: i32) -> bool {
    open && mode == id && matches!(id, 21 | 22)
}

pub fn open(path: &str, launch: impl FnOnce(&str) -> bool) -> &'static str {
    let file = Path::new(path);
    if !file.is_absolute() || path.contains('\0') || !file.is_file() {
        return "Файл не найден";
    }
    if launch(path) { "Файл передан Windows" } else { "Не удалось открыть файл" }
}

#[cfg(windows)]
pub fn launch(path: &str) -> bool {
    // Win32_UI_Shell isn't enabled in this workspace.
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(hwnd: isize, verb: *const u16, file: *const u16,
            args: *const u16, dir: *const u16, show: i32) -> isize;
    }
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let verb = wide("open");
    let file = wide(path);
    let null = std::ptr::null();
    unsafe { ShellExecuteW(0, verb.as_ptr(), file.as_ptr(), null, null, 1) > 32 }
}
#[cfg(not(windows))]
pub fn launch(_: &str) -> bool { false }

#[test]
fn existing_file() {
    let exe = std::env::current_exe().unwrap();
    let s = exe.to_str().unwrap();
    assert_eq!(open(s, |arg| arg == s), "Файл передан Windows");
}
#[test]
fn missing_file() {
    let missing = std::env::current_exe().unwrap().join("missing");
    assert_eq!(open(missing.to_str().unwrap(), |_| panic!()), "Файл не найден");
}
#[test]
fn failed_launch() {
    assert_eq!(open(std::env::current_exe().unwrap().to_str().unwrap(), |_| false), "Не удалось открыть файл");
}
#[test]
fn closed() { assert!(!close_on_click(false, 22, 22)); }
#[test]
fn downloads() { assert!(close_on_click(true, 22, 22)); }
#[test]
fn bookmarks() { assert!(close_on_click(true, 21, 21)); }
#[test]
fn switch_section() { assert!(!close_on_click(true, 22, 21)); }
