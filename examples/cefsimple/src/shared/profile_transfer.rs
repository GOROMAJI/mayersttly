use super::{ProfileSettings, group_data::Session, lite_home::Preferences, search_engine};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
#[path = "profile_zip.rs"]
mod zip;
type Result<T> = std::result::Result<T, String>;
fn invalid<T>() -> Result<T> {
    Err("Неверный или несовместимый ZIP профиля MayerSttly v1".into())
}
fn info(version: &str) -> String {
    format!("MayerSttly {version} / v1. Закладки, настройки и открытые вкладки. Нет истории, паролей, cookies и загрузок. Архив не зашифрован. Храните его в безопасном месте.")
}
const EXCLUDES: [&str; 8] = [
    "history",
    "downloads",
    "passwords",
    "cookies",
    "tokens",
    "cache",
    "coding",
    "extensions",
];
const INCLUDES: [&str; 4] = ["appearance", "profiles", "bookmarks", "session"];
const MB: usize = 1024 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mark {
    pub url: String,
    pub title: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Library {
    bookmarks: Vec<Mark>,
}
pub(super) struct Package {
    pub appearance: Preferences,
    pub profiles: ProfileSettings,
    pub marks: Vec<Mark>,
    pub session: Session,
    pub date: String,
}
fn manifest(date: &str) -> Value {
    json!({"version":1,"app_version":env!("CARGO_PKG_VERSION"),"exported_at":date,"includes":INCLUDES,"excludes":EXCLUDES})
}
pub(super) fn iso(seconds: u64) -> String {
    let mut days = seconds / 86400;
    let mut year = 1970;
    let leap = |y| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    while year < 9999 {
        let n = if leap(year) { 366 } else { 365 };
        if days < n {
            break;
        }
        days -= n;
        year += 1
    }
    let mut month = 1;
    for n in [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < n {
            break;
        }
        days -= n;
        month += 1
    }
    format!(
        "{year:04}-{month:02}-{:02}T{:02}:{:02}:{:02}Z",
        days + 1,
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60
    )
}
fn clean_url(raw: &str) -> Option<String> {
    let mut u = url::Url::parse(raw).ok()?;
    if !matches!(u.scheme(), "http" | "https") || !u.username().is_empty() || u.password().is_some()
    {
        return None;
    }
    u.set_fragment(None);
    u.set_query(None);
    let path = u.path().to_ascii_lowercase();
    if [
        "token",
        "reset-password",
        "magic-link",
        "/oauth",
        "/auth/",
        "sessionid",
        ";jsession",
        "/invite/",
    ]
    .iter()
    .any(|s| path.contains(s))
        || path.split('/').any(|p| {
            p.len() >= 32
                && p.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        })
    {
        u.set_path("/");
    }
    Some(u.into())
}
fn title(old: &str, url: &str, clean: &str) -> String {
    let lower = old.to_ascii_lowercase();
    let exposed = url.split_once(['?', '#']).is_some_and(|(_, params)| {
        params.split(['&', '#']).any(|pair| {
            let value = pair.split_once('=').map_or(pair, |(_, v)| v);
            !value.is_empty() && old.contains(value)
        })
    });
    if exposed
        || old.contains("://")
        || ["token=", "bearer ", "password=", "sessionid=", "api_key="]
            .iter()
            .any(|k| lower.contains(k))
        || (clean == "velocity:newtab" && url != clean)
    {
        return clean.into();
    }
    old.chars().filter(|c| !c.is_control()).take(512).collect()
}
fn bytes<T: Serialize>(v: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(v).map_err(|e| e.to_string())
}
fn typed<T: serde::de::DeserializeOwned + Serialize>(raw: &[u8]) -> Result<T> {
    let v: T = serde_json::from_slice(raw).map_err(|_| "Повреждены данные профиля".to_string())?;
    if bytes(&v)? != raw {
        return invalid();
    }
    Ok(v)
}
impl Package {
    pub fn export(mut self) -> Result<Vec<u8>> {
        self.marks.retain_mut(|m| {
            let Some(clean) = clean_url(&m.url) else {
                return false;
            };
            m.title = title(&m.title, &m.url, &clean);
            m.url = clean;
            true
        });
        for t in &mut self.session.tabs {
            let clean = if matches!(t.url.as_str(), "velocity:newtab" | "mayersttly://settings") {
                t.url.clone()
            } else {
                clean_url(&t.url).unwrap_or_else(|| "velocity:newtab".into())
            };
            t.title = title(&t.title, &t.url, &clean);
            t.url = clean;
        }
        let root = format!(
            "mayersttly-profile-{}-{}", env!("CARGO_PKG_VERSION"),
            self.date.replace([':', '-'], "")
        );
        let out = zip::encode(
            &root,
            &[
                &bytes(&manifest(&self.date))?,
                &bytes(&self.appearance)?,
                &bytes(&self.profiles)?,
                &bytes(&Library {
                    bookmarks: self.marks,
                })?,
                &bytes(&self.session)?,
                info(env!("CARGO_PKG_VERSION")).as_bytes(),
            ],
        )?;
        Self::inspect(&out)?;
        Ok(out)
    }
    pub fn inspect(raw: &[u8]) -> Result<Self> {
        let a = zip::decode(raw)?;
        let m: Value = typed(a[0])?;
        let date = m["exported_at"].as_str().unwrap_or("");
        let version = m["app_version"].as_str().unwrap_or("");
        let mut expected = manifest(date);
        // Task 46 and 0.23.0 both wrote 0.22.1 into v1 archives.
        if version == "0.22.1" {
            expected["app_version"] = json!(version);
        }
        if date.len() != 20
            || !date.bytes().zip(b"0000-00-00T00:00:00Z").all(|(c, &p)| {
                if p == b'0' {
                    c.is_ascii_digit()
                } else {
                    c == p
                }
            })
            || m != expected
            || a[5] != info(version).as_bytes()
            || a[1].len() >= 4096
            || a[2].len() > 4096
            || a[3].len() >= 8 * MB
            || a[4].len() >= 512 * 1024
        {
            return invalid();
        }
        let appearance: Preferences = typed(a[1])?;
        let profiles: ProfileSettings = typed(a[2])?;
        let library: Library = typed(a[3])?;
        let session: Session = typed(a[4])?;
        let strategy = &appearance.zapret_strategy;
        if strategy.len() > 240
            || strategy.contains(['/', '\\', ':', '\0', '\r', '\n'])
            || strategy.contains("..")
            || appearance.mascots > 3
            || appearance.update_skipped_version.len() > 64
            || !appearance
                .update_skipped_version
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'+'))
            || serde_json::to_value(profiles).unwrap()["version"] != 1
            || session.version != 1
            || session.engine != search_engine::restore(&session.engine)
            || session.tabs.len() > 32
            || session.tabs.is_empty()
            || session.active >= session.tabs.len()
            || library.bookmarks.len() > 2000
        {
            return invalid();
        }
        for t in &session.tabs {
            if !matches!(t.url.as_str(), "velocity:newtab" | "mayersttly://settings")
                && clean_url(&t.url).as_ref() != Some(&t.url)
            {
                return invalid();
            }
        }
        if library
            .bookmarks
            .iter()
            .any(|b| clean_url(&b.url).as_ref() != Some(&b.url))
        {
            return invalid();
        }
        Ok(Self {
            appearance,
            profiles,
            marks: library.bookmarks,
            session,
            date: date.into(),
        })
    }
    pub fn read(path: &Path) -> Result<Self> {
        let raw = bounded(path, zip::LIMIT)?;
        Self::inspect(&raw)
    }
    pub fn install(self, dir: &Path) -> Result<()> {
        let target = dir.join("library.json");
        let mut local: Value = if target.try_exists().map_err(ioerr)? {
            let v: Value = serde_json::from_slice(&bounded(&target, 8 * MB - 1)?)
                .map_err(|_| "Повреждена местная библиотека".to_string())?;
            if !v["history"].is_array() || !v["downloads"].is_array() || !v["bookmarks"].is_array()
            {
                return Err("Проверьте местную библиотеку".into());
            }
            v
        } else {
            json!({"history":[],"bookmarks":[],"downloads":[]})
        };
        local["bookmarks"] = Value::Array(
            self.marks
                .iter()
                .map(|m| json!({"url":m.url,"title":m.title,"visited":0}))
                .collect(),
        );
        let lib = bytes(&local)?;
        if lib.len() >= 8 * MB {
            return Err("После объединения библиотека превышает 8 МБ".into());
        }
        replace(
            dir,
            [
                ("appearance.json", bytes(&self.appearance)?),
                ("profiles.json", bytes(&self.profiles)?),
                ("library.json", lib),
                ("session.json", bytes(&self.session)?),
            ],
        )
    }
}
fn ioerr(e: std::io::Error) -> String {
    e.to_string()
}
fn bounded(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let mut buf = vec![];
    fs::File::open(path)
        .map_err(ioerr)?
        .take(limit as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(ioerr)?;
    if buf.len() > limit {
        return Err("Превышен размер файла".into());
    }
    Ok(buf)
}
pub(super) fn write(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_file_name(format!(
        ".mayer-profile-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(ioerr)?;
    let r = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    let r = r.and_then(|_| fs::rename(&tmp, path));
    if r.is_err() {
        let _ = fs::remove_file(tmp);
    }
    r.map_err(ioerr)
}
// Prepare all data before replacing any target. Keep the previous bytes in
// memory for rollback, never extract file names from the supplied archive.
fn replace(dir: &Path, items: [(&str, Vec<u8>); 4]) -> Result<()> {
    let mut before = vec![];
    for (n, _) in &items {
        let p = dir.join(n);
        before.push(if p.try_exists().map_err(ioerr)? {
            Some(bounded(&p, 8 * MB)?)
        } else {
            None
        });
    }
    for (i, (n, data)) in items.iter().enumerate() {
        if let Err(e) = write(&dir.join(n), data) {
            let mut errors = vec![e];
            for j in (0..i).rev() {
                let p = dir.join(items[j].0);
                let r = if let Some(b) = &before[j] {
                    write(&p, b)
                } else {
                    fs::remove_file(p).map_err(ioerr)
                };
                if let Err(err) = r {
                    errors.push(format!("Ошибка отката {}: {err}", items[j].0))
                }
            }
            return Err(errors.join("\n"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Package {
        let session=serde_json::from_value(json!({"version":1,"active":0,"engine":"google","tabs":[{"title":"Site","url":"https://example.org/doc?token=secret#session"}]})).unwrap();
        Package {
            appearance: Default::default(),
            profiles: Default::default(),
            marks: vec![Mark {
                url: "https://example.org/".into(),
                title: "Пример".into(),
            }],
            session,
            date: iso(1704067200),
        }
    }
    fn archive() -> Vec<u8> {
        fixture().export().unwrap()
    }
    fn changed(index: usize, data: &[u8]) -> Vec<u8> {
        let raw = archive();
        let mut parts = zip::decode(&raw).unwrap();
        parts[index] = data;
        zip::encode("mayersttly-profile-1", &parts).unwrap()
    }
    #[test]
    fn date() {
        assert_eq!(iso(1704067200), "2024-01-01T00:00:00Z");
        assert_eq!(iso(1709164800), "2024-02-29T00:00:00Z")
    }
    #[test]
    fn current_archive_version() {
        let raw = archive();
        let parts = zip::decode(&raw).unwrap();
        let m: Value = typed(parts[0]).unwrap();
        assert_eq!(m["app_version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(parts[5], info(env!("CARGO_PKG_VERSION")).as_bytes());
    }
    #[test]
    fn legacy_zip_and_mismatched_metadata() {
        let raw = archive();
        let mut parts = zip::decode(&raw).unwrap();
        let mut m: Value = typed(parts[0]).unwrap();
        m["app_version"] = json!("0.22.1");
        let meta = bytes(&m).unwrap();
        let old = info("0.22.1");
        parts[0] = &meta;
        let encode = |files: &[&[u8]]| zip::encode("mayersttly-profile-0.22.1-20241231", files).unwrap();
        assert!(Package::inspect(&encode(&parts)).is_err());
        parts[5] = old.as_bytes();
        assert!(Package::inspect(&encode(&parts)).is_ok());
    }
    #[test]
    fn valid_zip() {
        let b = archive();
        assert!(b.starts_with(b"PK\x03\x04"));
        let files = zip::decode(&b).unwrap();
        assert_eq!(files.len(), 6);
        assert_eq!(
            typed::<Value>(files[0]).unwrap()["includes"],
            json!(INCLUDES)
        )
    }
    #[test]
    fn no_history() {
        let b = archive();
        let a = zip::decode(&b).unwrap();
        let lib: Value = serde_json::from_slice(a[3]).unwrap();
        assert_eq!(
            lib,
            json!({"bookmarks":[{"url":"https://example.org/","title":"Пример"}]})
        )
    }
    #[test]
    fn secrets() {
        let mut p = fixture();
        p.marks.push(Mark {
            url: "https://user:secret@example.net/".into(),
            title: "secret".into(),
        });
        let b = p.export().unwrap();
        assert!(!String::from_utf8_lossy(&b).contains("secret"));
        let p = Package::inspect(&b).unwrap();
        assert_eq!(p.marks.len(), 1);
        assert_eq!(p.session.tabs[0].url, "https://example.org/doc")
    }
    #[test]
    fn local_files() {
        assert!(clean_url("file:///C:/Passwords.csv").is_none());
        assert!(clean_url("javascript:alert(1)").is_none())
    }
    #[test]
    fn bad_zip() {
        let b = archive();
        for n in [0, 2, 29, 100, b.len() - 1] {
            assert!(Package::inspect(&b[..n]).is_err())
        }
        let mut b = b;
        b[50] ^= 1;
        assert!(Package::inspect(&b).is_err())
    }
    #[test]
    fn bad_manifest() {
        let mut m = manifest(&iso(0));
        m["version"] = json!(2);
        assert!(Package::inspect(&changed(0, &bytes(&m).unwrap())).is_err());
        m["version"] = json!(1);
        m["includes"] = json!(["passwords"]);
        assert!(Package::inspect(&changed(0, &bytes(&m).unwrap())).is_err())
    }
    #[test]
    fn injected_fields() {
        for k in ["passwords", "cookies", "history", "token"] {
            let v = json!({"bookmarks":[],(k):["secret"]});
            assert!(Package::inspect(&changed(3, &bytes(&v).unwrap())).is_err())
        }
    }
    #[test]
    fn extra_entry() {
        let mut b = archive();
        b.extend(b"PK\x03\x04passwords.json");
        assert!(Package::inspect(&b).is_err())
    }
    #[test]
    fn encrypted() {
        let mut b = archive();
        b[6] = 1;
        assert!(Package::inspect(&b).is_err())
    }
    #[test]
    fn traversal() {
        let b = archive();
        let parts = zip::decode(&b).unwrap();
        let f = zip::encode("../tmp", &parts).unwrap();
        assert!(Package::inspect(&f).is_err())
    }
    #[test]
    fn install() {
        let dir = std::env::temp_dir().join(format!(
            "mayer46-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let lib = dir.join("library.json");
        let local = json!({"history":[{"title":"local"}],"downloads":[{"id":7}],"bookmarks":[]});
        fs::write(&lib, bytes(&local).unwrap()).unwrap();
        let vault = dir.join("vault");
        fs::write(&vault, b"untouched").unwrap();
        let b = archive();
        let path = dir.join("test.zip");
        write(&path, &b).unwrap();
        Package::read(&path).unwrap().install(&dir).unwrap();
        let restored: Value = serde_json::from_slice(&fs::read(&lib).unwrap()).unwrap();
        for k in ["history", "downloads"] {
            assert_eq!(local[k], restored[k])
        }
        assert_eq!(restored["bookmarks"][0]["title"], "Пример");
        assert_eq!(fs::read(&vault).unwrap(), b"untouched");
        fs::write(&lib, b"broken").unwrap();
        assert!(fixture().install(&dir).is_err());
        assert_eq!(fs::read(lib).unwrap(), b"broken");
        for n in [
            "appearance.json",
            "profiles.json",
            "session.json",
            "library.json",
            "vault",
            "test.zip",
        ] {
            fs::remove_file(dir.join(n)).unwrap()
        }
        fs::remove_dir(dir).unwrap()
    }
    #[test]
    fn diagnostics() {
        let keys = super::super::diagnostics::snapshot();
        for name in [
            "profile_import_count",
            "profile_export_count",
            "profile_import_errors_count",
            "profile_export_size_bytes",
        ] {
            assert!(keys.iter().any(|(k, _)| *k == name))
        }
    }
}
