//! Windows x64 release policy. Never use a URL supplied by a cache file.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const DAY: u64 = 86400;
const API: &str = "/repos/GOROMAJI/mayersttly/releases/latest";
const SUMS: &str = "SHA256SUMS.txt";
const MAX: usize = 512 * 1024 * 1024;
type Res<T> = Result<T, &'static str>;
pub fn later(action: i32) -> bool {
    action == 0
}
pub fn due(now: u64, last: u64) -> bool {
    last == 0 || last > now || now - last >= DAY
}
fn version(v: &str) -> Option<[u64; 3]> {
    let mut parts = v.split('.');
    let mut out = [0; 3];
    for x in &mut out {
        let n = parts.next()?;
        if n.is_empty()
            || !n.bytes().all(|b| b.is_ascii_digit())
            || n.len() > 1 && n.starts_with('0')
        {
            return None;
        }
        *x = n.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub notes: Vec<String>,
}
impl Release {
    fn name(&self) -> String {
        format!("MayerSttly-{}-setup.exe", self.version)
    }
    fn path(&self, name: &str) -> String {
        format!(
            "/GOROMAJI/mayersttly/releases/download/v{}/{name}",
            self.version
        )
    }
    pub fn available(&self, current: &str, skip: &str) -> bool {
        self.version != skip
            && matches!((version(&self.version),version(current)),(Some(v),Some(c)) if v>c)
    }
}
fn parse(bytes: &[u8]) -> Res<Release> {
    let j: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| "Некорректный ответ GitHub")?;
    if j["draft"] == true || j["prerelease"] == true {
        return Err("Не стабильный релиз");
    }
    let v = j["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .filter(|v| version(v).is_some())
        .ok_or("Недопустимый тег")?;
    let notes = j["body"]
        .as_str()
        .unwrap_or("")
        .lines()
        .map(|l| l.trim().trim_start_matches('#').trim())
        .filter(|s| !s.is_empty() && !s.starts_with("!["))
        .take(4)
        .map(|s| {
            s.chars()
                .filter(|c| {
                    !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
                .take(72)
                .collect()
        })
        .collect();
    let r = Release {
        version: v.into(),
        notes,
    };
    let assets = j["assets"].as_array().ok_or("Нет списка файлов")?;
    for name in [r.name(), SUMS.to_owned()] {
        let expected = format!("https://github.com{}", r.path(&name));
        let mut found = assets.iter().filter(|a| a["name"].as_str() == Some(&name));
        if found
            .next()
            .and_then(|a| a["browser_download_url"].as_str())
            != Some(expected.as_str())
            || found.next().is_some()
        {
            return Err("Не найден однозначный установщик или SHA256SUMS.txt");
        }
    }
    Ok(r)
}
fn expected(sums: &[u8], name: &str) -> Res<String> {
    let mut match_hash = None;
    for line in std::str::from_utf8(sums)
        .map_err(|_| "Формат SHA256SUMS.txt")?
        .trim_start_matches('\u{feff}')
        .lines()
    {
        let mut parts = line.split_ascii_whitespace();
        let Some(hash) = parts.next() else { continue };
        if parts
            .next()
            .is_some_and(|s| s.strip_prefix('*').unwrap_or(s) == name)
        {
            if match_hash.is_some()
                || parts.next().is_some()
                || hash.len() != 64
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err("Некорректная SHA-256");
            }
            match_hash = Some(hash.to_ascii_lowercase());
        }
    }
    match_hash.ok_or("В SHA256SUMS.txt нет установщика")
}
pub fn check() -> Res<Release> {
    parse(&net::get("api.github.com", API, 2 * 1024 * 1024)?)
}
pub fn log(dir: &Path, msg: &str) {
    eprintln!("MayerSttly update: {msg}");
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("update.log"))
    {
        let _ = writeln!(f, "{} {msg}", now());
    }
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn backup(dir: &Path, current: &str) -> Res<PathBuf> {
    let dll = dir.join("velocity_cef.dll");
    let dest = dir.join(format!("velocity_cef.dll.backup-{current}"));
    let mut source = fs::File::open(&dll).map_err(|_| "DLL недоступна")?;
    let err = "Не удалось создать резервную копию DLL";
    if dest.exists() {
        if dest
            .symlink_metadata()
            .map_err(|_| err)?
            .file_type()
            .is_file()
            && fs::read(&dest).map_err(|_| err)? == fs::read(&dll).map_err(|_| err)?
        {
            return Ok(dest);
        }
        return Err("Уже есть отличающаяся резервная копия DLL");
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .map_err(|_| err)?;
    if std::io::copy(&mut source, &mut file)
        .and_then(|_| file.sync_all())
        .is_err()
    {
        drop(file);
        let _ = fs::remove_file(&dest);
        return Err(err);
    }
    Ok(dest)
}
fn verify(data: &[u8], hash: &str) -> Res<()> {
    if net::sha(data)?.eq_ignore_ascii_case(hash) {
        Ok(())
    } else {
        Err("SHA-256 не совпадает. Установка отменена")
    }
}
pub struct Ready {
    pub file: PathBuf,
    pub guard: fs::File,
    pub dir: PathBuf,
}
pub fn download(r: &Release) -> Res<Ready> {
    if !r.available(CURRENT, "") {
        return Err("Недопустимая версия");
    }
    let name = r.name();
    let sum = expected(&net::get("github.com", &r.path(SUMS), 128 * 1024)?, &name)?;
    let data = net::get("github.com", &r.path(&name), MAX)?;
    verify(&data, &sum)?;
    let err = "Ошибка записи установщика";
    let root = std::env::temp_dir().join("mayersttly-update");
    fs::create_dir_all(&root).map_err(|_| err)?;
    let folder = root.join(format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir(&folder).map_err(|_| err)?;
    let file = folder.join(name);
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
        .map_err(|_| err)?;
    f.write_all(&data)
        .and_then(|_| f.sync_all())
        .map_err(|_| err)?;
    drop(f);
    drop(data);
    let mut opts = fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1);
    }
    let mut guard = opts.read(true).open(&file).map_err(|_| err)?;
    let mut disk = Vec::new();
    (&mut guard)
        .take(MAX as u64 + 1)
        .read_to_end(&mut disk)
        .map_err(|_| err)?;
    verify(&disk, &sum)?;
    let exe = std::env::current_exe().map_err(|_| err)?;
    let dir = exe.parent().ok_or(err)?.to_path_buf();
    backup(&dir, CURRENT)?;
    Ok(Ready { file, guard, dir })
}
#[path = "update_net.rs"]
mod net;

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> serde_json::Value {
        let asset = |n: &str| serde_json::json!({"name":n,"browser_download_url":format!("https://github.com/GOROMAJI/mayersttly/releases/download/v0.23.0/{n}")});
        serde_json::json!({"tag_name":"v0.23.0","body":"## Changes\nOne\nTwo\nThree\nFour","assets":[asset("MayerSttly-0.23.0-setup.exe"),asset(SUMS)]})
    }
    fn release() -> Release {
        parse(sample().to_string().as_bytes()).unwrap()
    }
    fn scratch() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "mst-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap().replace(':', "-")
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn github_latest() {
        let r = release();
        assert_eq!(r.version, "0.23.0");
        assert_eq!(r.notes, ["Changes", "One", "Two", "Three"]);
    }
    #[test]
    fn wrong_origin() {
        let mut j = sample();
        j["assets"][0]["browser_download_url"] = "https://example.org/setup.exe".into();
        assert!(parse(j.to_string().as_bytes()).is_err());
    }
    #[test]
    fn no_sums() {
        let mut j = sample();
        j["assets"].as_array_mut().unwrap().pop();
        assert!(parse(j.to_string().as_bytes()).is_err());
    }
    #[test]
    fn reject_preview() {
        let mut j = sample();
        j["prerelease"] = true.into();
        assert!(parse(j.to_string().as_bytes()).is_err());
        assert!(version("1.2.3-beta").is_none());
    }
    #[test]
    fn versions() {
        assert!(release().available("0.22.1", ""));
        assert!(!release().available("0.23.0", ""));
        assert!(!release().available("1.0.0", ""));
        assert!(version("1.10.0") > version("1.9.9"));
        assert!(version("1.01.0").is_none());
    }
    #[test]
    fn throttle() {
        assert!(due(100, 0));
        assert!(!due(100 + DAY - 1, 100));
        assert!(due(100 + DAY, 100));
        assert!(due(1, 2));
    }
    #[test]
    fn skip() {
        assert!(!release().available("0.22.1", "0.23.0"));
        assert!(release().available("0.22.1", "0.22.9"));
    }
    #[test]
    fn postpone() {
        let r = release();
        assert!(later(0));
        assert!(!later(1));
        assert!(r.available("0.22.1", ""));
    }
    #[test]
    fn checksum_name() {
        let h = "AB".repeat(32);
        let data = format!("{h}  file.exe\r\n");
        assert_eq!(
            expected(data.as_bytes(), "file.exe").unwrap(),
            h.to_lowercase()
        );
        assert!(expected(data.as_bytes(), "other.exe").is_err());
        assert!(expected(data.repeat(2).as_bytes(), "file.exe").is_err());
    }
    #[cfg(windows)]
    #[test]
    fn sha_matches() {
        verify(
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )
        .unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn sha_mismatch() {
        assert!(
            verify(
                b"abcd",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            )
            .is_err()
        );
    }
    #[test]
    fn backup_before_update() {
        let d = scratch();
        let source = d.join("velocity_cef.dll");
        fs::write(&source, b"original").unwrap();
        let copy = backup(&d, "0.22.1").unwrap();
        assert_eq!(copy, d.join("velocity_cef.dll.backup-0.22.1"));
        assert!(backup(&d, "0.22.1").is_ok());
        fs::write(&source, b"replaced").unwrap();
        assert!(backup(&d, "0.22.1").is_err());
        assert_eq!(fs::read(&copy).unwrap(), b"original");
        fs::remove_file(copy).unwrap();
        fs::remove_file(source).unwrap();
        fs::remove_dir(d).unwrap();
    }
    #[test]
    fn network_error() {
        let d = scratch();
        let reply: Res<Release> = Err("offline");
        if let Err(msg) = reply {
            log(&d, msg)
        }
        let f = d.join("update.log");
        assert!(fs::read_to_string(&f).unwrap().contains("offline"));
        fs::remove_file(f).unwrap();
        fs::remove_dir(d).unwrap();
    }
}
