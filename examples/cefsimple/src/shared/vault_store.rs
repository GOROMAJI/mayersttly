//! DPAPI envelope and bounded import parsers. Never log plaintext parse errors.
use super::*;
use zeroize::{Zeroize, Zeroizing};
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Record {
    pub origin: String,
    pub username: String,
    pub password: String,
}
impl Drop for Record {
    fn drop(&mut self) {
        self.username.zeroize();
        self.password.zeroize();
    }
}
#[derive(Serialize, Deserialize)]
struct Payload {
    version: u32,
    entries: Vec<Record>,
}
pub(super) fn origin(value: &str) -> Option<String> {
    let u = url::Url::parse(value).ok()?;
    let local = matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    (u.host_str().is_some()
        && u.username().is_empty()
        && u.password().is_none()
        && (u.scheme() == "https" || (u.scheme() == "http" && local)))
        .then(|| u.origin().ascii_serialization())
}
pub(super) fn valid(r: &Record) -> bool {
    origin(&r.origin).as_ref() == Some(&r.origin)
        && r.username.len() <= 1024
        && !r.password.is_empty()
        && r.password.len() <= 4096
}
#[cfg(windows)]
fn crypt(input: &[u8], decrypt: bool) -> Result<Zeroizing<Vec<u8>>, String> {
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    if input.len() > 16 * 1024 * 1024 {
        return Err("Слишком большой файл хранилища".into());
    }
    let src = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr() as *mut u8,
    };
    let mut dest = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        if decrypt {
            CryptUnprotectData(
                &src,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dest,
            )
        } else {
            CryptProtectData(
                &src,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dest,
            )
        }
    };
    if ok == 0 {
        return Err(
            "DPAPI: не удалось открыть или защитить хранилище этой учётной записи Windows".into(),
        );
    }
    let data = unsafe {
        Zeroizing::new(std::slice::from_raw_parts(dest.pbData, dest.cbData as usize).to_vec())
    };
    unsafe {
        std::slice::from_raw_parts_mut(dest.pbData, dest.cbData as usize).zeroize();
        LocalFree(dest.pbData as *mut _);
    }
    Ok(data)
}
#[cfg(not(windows))]
fn crypt(_input: &[u8], _decrypt: bool) -> Result<Zeroizing<Vec<u8>>, String> {
    Err("Хранилище этой версии поддерживает только Windows DPAPI".into())
}
pub(super) fn load(path: &std::path::Path) -> Result<Vec<Record>, String> {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(_) => return Err("Не удалось прочитать хранилище".into()),
    };
    if meta.len() > 16 * 1024 * 1024 {
        return Err("Слишком большой файл хранилища".into());
    }
    let bytes = fs::read(path).map_err(|_| "Не удалось прочитать хранилище")?;
    if !bytes.starts_with(b"MYRVLT01") {
        return Err("Неизвестный или повреждённый формат хранилища".into());
    }
    let plain = crypt(&bytes[8..], true)?;
    let p: Payload = serde_json::from_slice(&plain).map_err(|_| "Повреждены данные хранилища")?;
    if p.version != 1 || p.entries.len() > 2000 || p.entries.iter().any(|r| !valid(r)) {
        return Err("Недопустимый формат записей хранилища".into());
    }
    let mut keys = std::collections::BTreeSet::new();
    if p.entries
        .iter()
        .any(|r| !keys.insert((r.origin.clone(), r.username.clone())))
    {
        return Err("Повреждены ключи записей хранилища".into());
    }
    Ok(p.entries)
}
pub(super) fn save(path: &std::path::Path, records: &[Record]) -> Result<(), String> {
    if records.len() > 2000 || records.iter().any(|r| !valid(r)) {
        return Err("Недопустимые записи или лимит 2000 паролей".into());
    }
    let plain = Zeroizing::new(
        serde_json::to_vec(&Payload {
            version: 1,
            entries: records.to_vec(),
        })
        .map_err(|_| "Не удалось подготовить хранилище")?,
    );
    let encrypted = crypt(&plain, false)?;
    let tmp = path.with_extension("dat.tmp");
    let result = (|| {
        use std::io::Write;
        let mut f =
            fs::File::create(&tmp).map_err(|_| "Не удалось записать зашифрованное хранилище")?;
        f.write_all(b"MYRVLT01")
            .and_then(|_| f.write_all(&encrypted))
            .and_then(|_| f.sync_all())
            .map_err(|_| "Не удалось записать зашифрованное хранилище")?;
        fs::rename(&tmp, path).map_err(|_| "Не удалось заменить хранилище")
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(str::to_string)
}
pub(super) fn merged(base: &[Record], new: &[Record]) -> Result<Vec<Record>, String> {
    let mut out = base.to_vec();
    for r in new {
        if let Some(old) = out
            .iter_mut()
            .find(|x| x.origin == r.origin && x.username == r.username)
        {
            *old = r.clone();
        } else if out.len() < 2000 {
            out.push(r.clone());
        } else {
            return Err("Лимит 2000 записей: импорт не выполнен".into());
        }
    }
    Ok(out)
}
fn csv(input: &str, delimiter: char) -> Result<Vec<Vec<Zeroizing<String>>>, String> {
    let mut rows = vec![];
    let mut row = vec![];
    let mut field = Zeroizing::new(String::new());
    let mut quoted = false;
    let mut ended = false;
    let mut it = input.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = it.next() {
        if quoted {
            if c == '"' {
                if it.peek() == Some(&'"') {
                    it.next();
                    field.push('"');
                } else {
                    quoted = false;
                    ended = true;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' {
            if !field.is_empty() || ended {
                return Err("Некорректные кавычки CSV".into());
            }
            quoted = true;
        } else if c == delimiter || c == '\n' || c == '\r' {
            row.push(std::mem::replace(&mut field, Zeroizing::new(String::new())));
            ended = false;
            if c != delimiter {
                if c == '\r' && it.peek() == Some(&'\n') {
                    it.next();
                }
                if row.iter().any(|f| !f.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
        } else {
            if ended {
                return Err("Символы после закрывающей кавычки CSV".into());
            }
            field.push(c);
        }
        if field.len() > 32768 || rows.len() > 10000 || row.len() > 32 {
            return Err("Превышены ограничения CSV".into());
        }
    }
    if quoted {
        return Err("Незакрытые кавычки CSV".into());
    }
    if !field.is_empty() || !row.is_empty() || ended {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}
pub(super) fn passwords(input: &str) -> Result<(Vec<Record>, usize), String> {
    let mut rows = csv(input, ',')?;
    if rows.first().map(|r| r.len()).unwrap_or(0) < 3 {
        rows = csv(input, ';')?;
    }
    let header = rows.first().ok_or("CSV пуст")?;
    let headers = header
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .collect::<Vec<_>>();
    if headers
        .iter()
        .enumerate()
        .any(|(i, h)| headers[..i].contains(h))
    {
        return Err("Повторяющиеся заголовки CSV".into());
    }
    let index = |names: &[&str]| headers.iter().position(|h| names.contains(&h.as_str()));
    let u = index(&["url", "origin", "website"]).ok_or("В CSV нет url")?;
    let n = index(&["username", "login", "user_name"]).ok_or("В CSV нет username/login")?;
    let p = index(&["password"]).ok_or("В CSV нет password")?;
    let mut records = vec![];
    let mut skipped = 0;
    for row in rows.iter().skip(1) {
        if row.len() != headers.len() {
            return Err("Неодинаковое число столбцов CSV: импорт отменён".into());
        }
        let Some(o) = origin(&row[u]) else {
            skipped += 1;
            continue;
        };
        let r = Record {
            origin: o,
            username: row[n].to_string(),
            password: row[p].to_string(),
        };
        if valid(&r) {
            records.push(r)
        } else {
            skipped += 1
        }
    }
    let records = merged(&[], &records)?;
    Ok((records, skipped))
}
fn entities(s: &str) -> String {
    let mut out = String::new();
    let mut tail = s;
    while let Some(pos) = tail.find('&') {
        out.push_str(&tail[..pos]);
        tail = &tail[pos..];
        let Some(end) = tail.find(';').filter(|e| *e < 16) else {
            out.push_str(tail);
            return out;
        };
        let entity = &tail[1..end];
        let ch = match entity {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "nbsp" => Some(' '),
            _ if entity.starts_with("#x") => u32::from_str_radix(&entity[2..], 16)
                .ok()
                .and_then(char::from_u32),
            _ if entity.starts_with('#') => entity[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        if let Some(c) = ch {
            out.push(c)
        } else {
            out.push_str(&tail[..=end])
        }
        tail = &tail[end + 1..];
    }
    out.push_str(tail);
    out
}
pub(super) fn bookmarks(input: &str) -> Result<(Vec<library::Entry>, usize), String> {
    let lower = input.to_ascii_lowercase();
    let mut cursor = 0;
    let mut records = vec![];
    let mut skipped = 0;
    while let Some(start) = lower[cursor..].find('<') {
        let start = cursor + start;
        if lower[start..].starts_with("<!--") {
            cursor = lower[start..]
                .find("-->")
                .map(|n| start + n + 3)
                .unwrap_or(lower.len());
            continue;
        }
        let mut end = start + 1;
        let mut quote = None;
        for (i, c) in input[start + 1..].char_indices() {
            if let Some(q) = quote {
                if c == q {
                    quote = None
                }
            } else if c == '\'' || c == '"' {
                quote = Some(c)
            } else if c == '>' {
                end = start + 1 + i;
                break;
            }
        }
        if end <= start + 1 {
            break;
        }
        cursor = end + 1;
        let inside = &input[start + 1..end];
        let tag = inside
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if tag == "script" || tag == "style" {
            if let Some(n) = lower[cursor..].find(&format!("</{tag}")) {
                cursor += n;
            } else {
                break;
            }
            continue;
        }
        if tag != "a" {
            continue;
        }
        let attrs = &inside[1..];
        let mut attrs = attrs.trim();
        let mut href = None;
        while !attrs.is_empty() {
            let keyend = attrs
                .find(|c: char| c.is_whitespace() || c == '=')
                .unwrap_or(attrs.len());
            let key = &attrs[..keyend];
            attrs = attrs[keyend..].trim_start();
            if !attrs.starts_with('=') {
                if keyend == 0 {
                    break;
                }
                continue;
            }
            attrs = attrs[1..].trim_start();
            if attrs.is_empty() {
                break;
            }
            let (val, rest) = if attrs.starts_with('"') || attrs.starts_with('\'') {
                let q = attrs.chars().next().unwrap();
                let Some(e) = attrs[1..].find(q) else { break };
                (&attrs[1..e + 1], &attrs[e + 2..])
            } else {
                let e = attrs.find(char::is_whitespace).unwrap_or(attrs.len());
                (&attrs[..e], &attrs[e..])
            };
            if key.eq_ignore_ascii_case("href") {
                href = Some(entities(val));
            }
            attrs = rest.trim_start();
        }
        let Some(close) = lower[cursor..].find("</a>") else {
            break;
        };
        let title = entities(input[cursor..cursor + close].trim());
        cursor += close + 4;
        let Some(url) = href.and_then(|h| {
            let u = url::Url::parse(&h).ok()?;
            if !matches!(u.scheme(), "http" | "https") {
                return None;
            }
            safe_url(&h, "")
        }) else {
            skipped += 1;
            continue;
        };
        if url == design::SETTINGS_URL {
            skipped += 1;
            continue;
        }
        if records.len() >= 2000 {
            return Err("Лимит 2000 импортируемых закладок".into());
        }
        records.push(library::Entry {
            url,
            title: title.chars().take(512).collect(),
            visited: 0,
        });
    }
    if records.is_empty() && skipped == 0 {
        return Err("В HTML не найдены закладки".into());
    }
    Ok((records, skipped))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn realm() {
        assert_eq!(
            origin("https://example.com:8443/path").unwrap(),
            "https://example.com:8443"
        );
        assert!(origin("http://example.com").is_none());
        assert!(origin("https://u:p@example.com").is_none());
        assert!(origin("http://127.0.0.1:42").is_some());
    }
    #[test]
    fn quoted_csv() {
        let (r, s) = passwords(
            "name,url,username,password\r\nN,https://example.com,\"a,b\",\"two\"\"q\nline\"\r\n",
        )
        .unwrap();
        assert_eq!(s, 0);
        assert_eq!(r[0].username, "a,b");
        assert_eq!(r[0].password, "two\"q\nline");
        assert!(passwords("url,username,password\nhttps://e.test,a,\"oops").is_err());
    }
    #[test]
    fn yandex_csv() {
        let (r, s) = passwords(
            "\u{feff}url;login;password\nhttps://example.com;test;secret\nhttp://insecure.test;u;p",
        )
        .unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(s, 1);
    }
    #[test]
    fn bookmark_html() {
        let(r,s)=bookmarks("<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p><DT><A ADD_DATE='1' HREF=\"https://example.com/?a=1&amp;b=2\">A &amp; B</A><DT><A HREF='javascript:alert(1)'>No</A></DL>").unwrap();
        assert_eq!(r[0].title, "A & B");
        assert!(r[0].url.contains("a=1&b=2"));
        assert_eq!(s, 1);
        let (r, s) = bookmarks("<A HREF=\"\">Empty</A>").unwrap();
        assert!(r.is_empty());
        assert_eq!(s, 1);
    }
    #[test]
    fn unclosed_bookmark_file_is_rejected(){assert!(bookmarks(&"<A HREF=\"https://example.test\">".repeat(10000)).is_err());}
    #[test]
    #[cfg(windows)]
    fn dpapi_integrity() {
        let input = b"fixture-only credential";
        let enc = crypt(input, false).unwrap();
        assert!(!enc.windows(input.len()).any(|x| x == input));
        assert_eq!(&**crypt(&enc, true).unwrap(), input);
        let mut tampered = enc.to_vec();
        let n = tampered.len() - 1;
        tampered[n] ^= 1;
        assert!(crypt(&tampered, true).is_err());
    }
}
