use super::diagnostics;
use std::path::{Path, PathBuf};
pub(super) fn destination(dir: &Path, ms: u128) -> PathBuf {
    dir.join("screenshots").join(format!("MayerSttly-{ms}.png"))
}
pub(super) fn save_png(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::{fs, io::Write};
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?
    }
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(file)?;
    if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = fs::remove_file(file);
        return Err(e);
    }
    diagnostics::hit::screenshot_count();
    Ok(())
}
pub(super) fn clip(v: &serde_json::Value) -> Option<serde_json::Value> {
    let a = v.as_array()?;
    if a.len() != 4 {
        return None;
    }
    let [x, y, w, h] = [
        a[0].as_f64()?,
        a[1].as_f64()?,
        a[2].as_f64()?,
        a[3].as_f64()?,
    ];
    if x < 0. || y < 0. || w < 1. || h < 1. || w > 8192. || h > 8192. || w * h > 32000000. {
        return None;
    }
    Some(serde_json::json!({"x":x,"y":y,"width":w,"height":h,"scale":1}))
}
#[cfg(test)]
fn counter(n: &str) {
    assert!(diagnostics::snapshot().iter().any(|(k, _)| *k == n))
}
#[cfg(test)]
mod shots {
    use super::*;
    #[test]
    fn path() {
        assert!(destination(Path::new("root"), 1).ends_with("screenshots/MayerSttly-1.png"))
    }
    #[test]
    fn invalid() {
        assert!(save_png(Path::new("bad"), b"not png").is_err())
    }
    #[test]
    fn capture() {
        let f = std::env::temp_dir().join(format!("mayer-shot-{}.png", std::process::id()));
        let b = b"\x89PNG\r\n\x1a\nmock";
        save_png(&f, b).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b);
        assert!(save_png(&f, b).is_err());
        std::fs::remove_file(f).unwrap()
    }
    #[test]
    fn region() {
        assert!(clip(&serde_json::json!([1, 2, 100, 20])).is_some());
        assert!(clip(&serde_json::json!([0, 0, 20000, 100])).is_none())
    }
    #[test]
    fn counts() {
        counter("screenshot_count")
    }
}

pub(super) fn reader_script(bg: u32, fg: u32) -> String {
    include_str!("reader.js")
        .replace("__BG__", &format!("#{:06x}", bg & 0xffffff))
        .replace("__FG__", &format!("#{:06x}", fg & 0xffffff))
}
pub(super) fn reader_result(value: &str) -> Result<bool, ()> {
    match value {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(()),
    }
}
#[cfg(test)]
mod reader {
    use super::*;
    #[test]
    fn toggle() {
        assert_eq!(reader_result("on"), Ok(true));
        assert_eq!(reader_result("off"), Ok(false))
    }
    #[test]
    fn missing() {
        assert!(reader_result("empty").is_err())
    }
    #[test]
    fn theme() {
        let s = reader_script(0xff001122, 0xffffffff);
        assert!(s.contains("#001122") && s.contains("#ffffff") && !s.contains("__BG__"))
    }
    #[test]
    fn text_only() {
        let s = reader_script(0, 0);
        assert!(!s.contains("innerHTML"));
        assert!(s.contains("el.textContent=text"))
    }
    #[test]
    fn fallback() {
        let s = reader_script(0, 0);
        assert!(s.contains("article,main") && s.contains("score(a)") && s.contains("section,div"))
    }
    #[test]
    fn count() {
        counter("reader_mode_count")
    }
}

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(h: *mut std::ffi::c_void, buf: *mut u8, len: u32, flags: u32) -> i32;
}
pub(super) fn generate(length: usize, mode: usize) -> Option<String> {
    if !(8..=64).contains(&length) || mode > 3 {
        return None;
    }
    let groups = [
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "0123456789",
        "!#$%&()*+,-./:;=?@[]^_{}~",
    ];
    let sets: Vec<_> = groups
        .iter()
        .enumerate()
        .filter(|(i, _)| *i == 0 || mode & (1 << (*i - 1)) != 0)
        .map(|(_, s)| *s)
        .collect();
    let all = sets.join("");
    let n = all.len();
    let mut buf = [0u8; 256];
    for _ in 0..128 {
        if unsafe { BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32, 2) }
            != 0
        {
            return None;
        }
        let out: String = buf
            .iter()
            .map(|&x| x as usize)
            .filter(|x| *x < 256 / n * n)
            .map(|x| all.as_bytes()[x % n] as char)
            .take(length)
            .collect();
        if out.len() == length && sets.iter().all(|s| out.chars().any(|c| s.contains(c))) {
            return Some(out);
        }
    }
    None
}
#[link(name = "crypt32")]
unsafe extern "system" {
    fn CryptHashCertificate2(
        alg: *const u16,
        flags: u32,
        reserved: *mut std::ffi::c_void,
        data: *const u8,
        len: u32,
        out: *mut u8,
        size: *mut u32,
    ) -> i32;
}
pub(super) fn range(password: &str) -> Option<(String, String)> {
    let alg: Vec<_> = "SHA1\0".encode_utf16().collect();
    let mut bytes = [0u8; 20];
    let mut len = 20;
    if unsafe {
        CryptHashCertificate2(
            alg.as_ptr(),
            0,
            std::ptr::null_mut(),
            password.as_ptr(),
            password.len().try_into().ok()?,
            bytes.as_mut_ptr(),
            &mut len,
        )
    } == 0
        || len != 20
    {
        return None;
    }
    let mut hex: String = bytes.iter().map(|v| format!("{v:02X}")).collect();
    let suffix = hex.split_off(5);
    Some((format!("/range/{hex}"), suffix))
}
pub(super) fn matches_hibp(suffix: &str, body: Option<&[u8]>) -> Option<u64> {
    let mut found = None;
    for line in std::str::from_utf8(body?).ok()?.lines() {
        let (hash, n) = line.split_once(':')?;
        if hash.len() != 35 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let n = n.parse::<u64>().ok()?;
        if hash.eq_ignore_ascii_case(suffix) {
            found = Some(n)
        } else {
            found.get_or_insert(0);
        }
    }
    found
}
#[cfg(test)]
mod passwords {
    use super::*;
    #[test]
    fn limits() {
        for n in [7, 65, 0] {
            assert!(generate(n, 3).is_none())
        }
        for n in [8, 20, 64] {
            assert_eq!(generate(n, 3).unwrap().len(), n)
        }
    }
    #[test]
    fn symbols() {
        for m in 0..4 {
            let v = generate(22, m).unwrap();
            assert_eq!(v.bytes().any(|c| c.is_ascii_digit()), m & 1 != 0);
            assert_eq!(v.bytes().any(|c| c.is_ascii_punctuation()), m & 2 != 0)
        }
    }
    #[test]
    fn independent() {
        assert_ne!(generate(32, 3), generate(32, 3))
    }
    #[test]
    fn prefix() {
        let (url, tail) = range("abc").unwrap();
        assert_eq!(url, "/range/A9993");
        assert_eq!(tail.len(), 35);
        assert!(!url.contains(&tail))
    }
    #[test]
    fn found() {
        let (_, tail) = range("sample").unwrap();
        assert_eq!(
            matches_hibp(&tail, Some(format!("{tail}:12\r\n").as_bytes())),
            Some(12)
        )
    }
    #[test]
    fn absent() {
        let (_, tail) = range("sample").unwrap();
        assert_eq!(
            matches_hibp(&tail, Some(format!("{}:55\n", "A".repeat(35)).as_bytes())),
            Some(0)
        )
    }
    #[test]
    fn failure() {
        for raw in [None, Some(b"".as_slice()), Some(b"bad".as_slice())] {
            assert_eq!(matches_hibp("foo", raw), None)
        }
    }
    #[test]
    fn counters() {
        counter("password_generated_count");
        counter("hibp_check_count")
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Notes {
    pub items: Vec<String>,
    #[serde(skip)]
    pub selected: usize,
    #[serde(skip)]
    pub revision: u64,
}
impl Notes {
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(Self::default());
        }
        let b = std::fs::read(path).map_err(|e| e.to_string())?;
        serde_json::from_slice(&b).map_err(|e| e.to_string())
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(self).map_err(|e| e.to_string())?)
            .and_then(|_| std::fs::rename(tmp, path))
            .map_err(|e| e.to_string())
    }
    pub fn create(&mut self) {
        self.items.insert(0, String::new());
        self.selected = 0;
        self.revision += 1;
        diagnostics::hit::note_created_count()
    }
    pub fn delete(&mut self) {
        if self.selected < self.items.len() {
            self.items.remove(self.selected);
            self.selected = self.selected.min(self.items.len().saturating_sub(1));
            self.revision += 1;
            diagnostics::hit::note_deleted_count()
        }
    }
    pub fn update(&mut self, text: String) -> u64 {
        if self.items.is_empty() {
            self.create()
        }
        self.items[self.selected] = text;
        self.revision += 1;
        self.revision
    }
    pub fn hits(&self, query: &str) -> Vec<usize> {
        let q = query.to_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, t)| t.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }
}
#[cfg(test)]
mod notes {
    use super::*;
    #[test]
    fn create() {
        let mut n = Notes::default();
        n.create();
        n.update("a".into());
        n.create();
        assert_eq!(n.items[1], "a")
    }
    #[test]
    fn save() {
        let f = std::env::temp_dir().join(format!(
            "notes-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut n = Notes::default();
        n.update("пример".into());
        n.save(&f).unwrap();
        assert_eq!(Notes::load(&f).unwrap().items, n.items);
        std::fs::remove_file(f).unwrap()
    }
    #[test]
    fn find() {
        let mut n = Notes::default();
        n.update("Поиск".into());
        assert_eq!(n.hits("ИСК"), vec![0])
    }
    #[test]
    fn delete() {
        let mut n = Notes::default();
        n.create();
        n.delete();
        n.delete();
        assert!(n.items.is_empty())
    }
    #[test]
    fn debounce() {
        let mut n = Notes::default();
        let old = n.update("a".into());
        let new = n.update("b".into());
        assert_ne!(n.revision, old);
        assert_eq!(n.revision, new)
    }
    #[test]
    fn counts() {
        counter("note_created_count");
        counter("note_deleted_count")
    }
}

pub(super) const SERVICE: &str = "MayersttlyZapret";
pub(super) const SERVICE_ROOT: &str = r"C:\Program Files\MayerSttlyZapret";
pub(super) fn service_args(action: usize, params: &str) -> Option<String> {
    let verb = match action {
        7 => "create",
        8 => "start",
        9 => "stop",
        10 => "delete",
        _ => return None,
    };
    if action != 7 {
        return Some(format!("{verb} {SERVICE}"));
    }
    if !params.starts_with("--")
        || params.contains(['\0', '\r', '\n'])
        || params.len() > 24000
        || params.matches('"').count() % 2 != 0
    {
        return None;
    }
    let path = format!(r#""{SERVICE_ROOT}\bin\winws.exe" {params}"#);
    let quoted = path.replace('"', r#"\""#);
    Some(format!(
        r#"create {SERVICE} binPath= "{quoted}" start= auto DisplayName= "MayerSttly Zapret""#
    ))
}
pub(super) fn service_exit(id: usize, code: u32) -> Result<(), String> {
    match code {
        0 => {
            if id == 7 {
                diagnostics::hit::service_installed_count()
            }
            Ok(())
        }
        5 => Err("Недостаточно прав".into()),
        1060 => Err("Служба не установлена".into()),
        1073 => Err("Служба уже установлена".into()),
        _ => Err(format!("Ошибка службы Windows: {code}")),
    }
}
#[cfg(test)]
mod service {
    use super::*;
    #[test]
    fn install() {
        let v = service_args(7, "--test").unwrap();
        assert!(v.starts_with("create MayersttlyZapret "));
        assert!(v.contains("start= auto"));
        assert!(v.contains(r#"\"C:\Program Files\MayerSttlyZapret\bin\winws.exe\""#))
    }
    #[test]
    fn start() {
        assert_eq!(service_args(8, "").unwrap(), "start MayersttlyZapret")
    }
    #[test]
    fn stop() {
        assert_eq!(service_args(9, "").unwrap(), "stop MayersttlyZapret")
    }
    #[test]
    fn delete() {
        assert_eq!(service_args(10, "").unwrap(), "delete MayersttlyZapret")
    }
    #[test]
    fn reject() {
        assert!(service_args(6, "").is_none());
        assert!(service_args(7, "cmd").is_none());
        assert!(service_args(7, "--bad\n").is_none())
    }
    #[test]
    fn result() {
        assert!(service_exit(7, 1073).is_err());
        assert!(service_exit(7, 5).is_err());
        assert!(service_exit(9, 0).is_ok())
    }
    #[test]
    fn counter_exists() {
        counter("service_installed_count")
    }
}

pub(super) fn column(vertical: bool, full: bool) -> i32 {
    if vertical && !full { 212 } else { 0 }
}
pub(super) fn rail_label(title: &str, pinned: bool, sleeping: bool) -> String {
    format!(
        "{}{}{}",
        if pinned { "◆ " } else { "" },
        if sleeping { "☾ " } else { "" },
        title.chars().take(24).collect::<String>()
    )
}
#[cfg(test)]
mod vertical {
    use super::super::lite_home::Preferences;
    use super::*;
    #[test]
    fn hidden() {
        assert_eq!(column(false, false), 0);
        assert_eq!(column(true, true), 0)
    }
    #[test]
    fn toggle() {
        assert_eq!(column(true, false), 212)
    }
    #[test]
    fn mark() {
        assert!(rail_label("site", true, true).starts_with("◆ ☾"))
    }
    #[test]
    fn roundtrip() {
        let mut p = Preferences::default();
        p.vertical_tabs = true;
        let bytes = serde_json::to_vec(&p).unwrap();
        let next: Preferences = serde_json::from_slice(&bytes).unwrap();
        assert!(next.vertical_tabs)
    }
    #[test]
    fn old() {
        let p: Preferences = serde_json::from_str("{}").unwrap();
        assert!(!p.vertical_tabs);
        assert!(
            serde_json::to_value(p)
                .unwrap()
                .get("vertical_tabs")
                .is_none()
        )
    }
    #[test]
    fn count() {
        counter("vertical_tabs_count")
    }
}

pub fn pair(active: u64, previous: Option<u64>, live: &[u64]) -> Option<[u64; 2]> {
    if !live.contains(&active) {
        return None;
    }
    let other = previous
        .filter(|i| *i != active && live.contains(i))
        .or_else(|| live.iter().copied().find(|i| *i != active))?;
    Some([other, active])
}
#[cfg(test)]
mod pairing {
    use super::*;
    #[test]
    fn chosen() {
        assert_eq!(pair(3, Some(2), &[1, 2, 3]), Some([2, 3]))
    }
    #[test]
    fn single() {
        assert_eq!(pair(1, None, &[1]), None)
    }
    #[test]
    fn missing_active() {
        assert_eq!(pair(3, None, &[1, 2]), None)
    }
    #[test]
    fn closed_partner() {
        assert_eq!(pair(3, Some(2), &[1, 3]), Some([1, 3]))
    }
    #[test]
    fn same() {
        assert_eq!(pair(3, Some(3), &[1, 3]), Some([1, 3]))
    }
    #[test]
    fn reverse() {
        assert_eq!(pair(1, Some(2), &[1, 2]), Some([2, 1]))
    }
}
