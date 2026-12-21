use serde::{Deserialize, Serialize};
use std::path::Path;
type R<T> = Result<T, &'static str>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    name: String,
    version: String,
    #[serde(default)]
    permissions: Vec<String>,
    #[serde(default)]
    content_scripts: Vec<Script>,
    popup: Option<String>,
    background: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Script {
    matches: Vec<String>,
    js: Vec<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extension {
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub code: Vec<(String, String)>,
    pub popup: Option<String>,
}
fn origin(pattern: &str) -> R<String> {
    let raw = pattern
        .strip_suffix("/*")
        .ok_or("Укажите https://домен/*")?;
    let url = url::Url::parse(raw).map_err(|_| "Неверный адрес")?;
    if !matches!(url.scheme(), "https" | "http")
        || url.host_str().is_none()
        || raw.contains(['*', '@'])
        || url.origin().ascii_serialization() != raw
        || url
            .host_str()
            .is_some_and(|h| h.trim_end_matches('.').ends_with(".invalid"))
        || raw.len() > 220
    {
        return Err("Укажите точный HTTP(S) origin без маски или пути");
    }
    Ok(raw.into())
}
fn file(dir: &Path, name: &str, ext: &str) -> R<String> {
    if !name.ends_with(ext)
        || name.starts_with('.')
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    {
        return Err("Нужен файл из корня пакета");
    }
    let p = dir.join(name);
    let meta = p.symlink_metadata().map_err(|_| "Файл не найден")?;
    if !meta.is_file()
        || meta.len() > 131072
        || p.canonicalize().ok().as_deref().and_then(Path::parent) != Some(dir)
    {
        return Err("Ссылка или слишком большой файл");
    }
    std::fs::read_to_string(p).map_err(|_| "Нужен текст UTF-8")
}
pub fn load(folder: &Path) -> R<Extension> {
    let dir = folder.canonicalize().map_err(|_| "Папка недоступна")?;
    parse(&file(&dir, "manifest.json", ".json")?, |n, e| {
        file(&dir, n, e)
    })
}
fn parse(raw: &str, read: impl Fn(&str, &str) -> R<String>) -> R<Extension> {
    let m: Manifest = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|_| "Неверный manifest.json")?;
    if m.background.is_some() || !m.permissions.is_empty() {
        return Err("Фоновые скрипты и дополнительные API пока не поддерживаются");
    }
    if m.name.trim().is_empty()
        || m.name.len() > 100
        || m.name
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        || m.version.len() > 24
        || !m.version.split('.').all(|n| n.parse::<u16>().is_ok())
    {
        return Err("Проверьте имя и версию");
    }
    let popup = m.popup.map(|n| read(&n, ".html")).transpose()?;
    let mut code = Vec::new();
    let mut size = 0;
    for script in m.content_scripts {
        if script.matches.is_empty()
            || script.matches.len() > 8
            || script.js.is_empty()
            || script.js.len() > 8
            || code.len() + script.matches.len() > 8
        {
            return Err("Допускается до 8 правил и файлов");
        }
        let mut source = String::new();
        for js in script.js {
            source.push_str(&read(&js, ".js")?);
            source.push_str("\n;\n");
        }
        size += source.len() * script.matches.len();
        if size > 262144 {
            return Err("Лимит скриптов 256 КиБ");
        }
        for pattern in script.matches {
            code.push((origin(&pattern)?, source.clone()))
        }
    }
    if code.is_empty() && popup.is_none() {
        return Err("Не указаны скрипты или popup");
    }
    Ok(Extension {
        name: m.name,
        version: m.version,
        enabled: true,
        code,
        popup,
    })
}
impl Extension {
    pub fn consent(&self) -> String {
        format!(
            "Расширения имеют доступ к страницам. Устанавливайте только доверенные.\n\n{} {}\nЧтение и изменение DOM, возможна передача данных сайта.\n{}\n{}\nУстановить?",
            self.name,
            self.version,
            self.code
                .iter()
                .map(|(h, _)| h.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            if self.popup.is_some() {
                "Отдельная HTML-страница"
            } else {
                ""
            }
        )
    }
    pub fn script(&self, url: &str) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let u = url::Url::parse(url).ok()?;
        if !matches!(u.scheme(), "http" | "https") {
            return None;
        }
        let host = u.origin().ascii_serialization();
        let s = self
            .code
            .iter()
            .filter(|(h, _)| *h == host)
            .map(|(_, js)| js.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if s.is_empty() {
            return None;
        }
        Some(format!(
            "(()=>{{if(location.origin!=={}||window.top!==window||globalThis.__mayerStarted)return;globalThis.__mayerStarted=true;\n{s}\n}})()",
            serde_json::to_string(&host).ok()?
        ))
    }
    pub fn popup_url(&self) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let html = format!(
            "<meta charset=utf-8><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'\">{}",
            self.popup.as_ref()?
        );
        Some(format!(
            "data:text/html;charset=utf-8,{}",
            url::form_urlencoded::byte_serialize(html.as_bytes())
                .collect::<String>()
                .replace('+', "%20")
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const OK: &str = r#"{"name":"Sample","version":"1.0","content_scripts":[{"matches":["https://example.org/*"],"js":["a.js"]}],"popup":"p.html"}"#;
    fn sample() -> Extension {
        parse(OK, |_, _| Ok("hello".into())).unwrap()
    }
    #[test]
    fn directory() {
        let dir = std::env::temp_dir().join(format!(
            "mst-extension-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("manifest.json"), OK).unwrap();
        assert!(load(&dir).is_err());
        std::fs::write(dir.join("p.html"), "<title>Demo</title>").unwrap();
        std::fs::write(dir.join("a.js"), "document.title='Demo'").unwrap();
        let e = load(&dir).unwrap();
        assert!(e.script("https://example.org/").unwrap().contains("Demo"));
        for n in ["manifest.json", "p.html", "a.js"] {
            std::fs::remove_file(dir.join(n)).unwrap()
        }
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn background() {
        assert!(parse(&OK.replace("popup", "background"), |_, _| unreachable!()).is_err())
    }
    #[test]
    fn internal() {
        assert!(origin("https://coding.mayersttly.invalid:8443/*").is_err())
    }
    #[test]
    fn valid() {
        assert_eq!(sample().name, "Sample")
    }
    #[test]
    fn bad() {
        assert!(parse("{}", |_, _| unreachable!()).is_err())
    }
    #[test]
    fn grant() {
        assert!(sample().consent().contains("https://example.org"))
    }
    #[test]
    fn popup() {
        assert!(sample().popup_url().unwrap().starts_with("data:text/html"))
    }
    #[test]
    fn domain() {
        assert!(sample().script("https://example.org.evil.com/").is_none());
        assert!(
            sample()
                .script("https://example.org/page")
                .unwrap()
                .contains("hello")
        )
    }
    #[test]
    fn off() {
        let mut e = sample();
        e.enabled = false;
        assert!(e.script("https://example.org/").is_none() && e.popup_url().is_none())
    }
    #[test]
    fn mask() {
        assert!(origin("https://*.org/*").is_err());
        assert!(origin("file://box/*").is_err())
    }
    #[test]
    fn path() {
        assert!(file(Path::new("."), "../a.js", ".js").is_err())
    }
    #[test]
    fn permissions() {
        assert!(
            parse(
                &OK.replace("\"name\"", "\"permissions\":[\"tabs\"],\"name\""),
                |_, _| unreachable!()
            )
            .is_err()
        )
    }
    #[test]
    fn store() {
        let e: Extension = serde_json::from_slice(&serde_json::to_vec(&sample()).unwrap()).unwrap();
        assert_eq!(e.code, sample().code)
    }
    #[test]
    fn counters() {
        for n in [
            "extension_loaded_count",
            "extension_enabled_count",
            "extension_error_count",
        ] {
            assert!(
                super::super::diagnostics::snapshot()
                    .iter()
                    .any(|(k, _)| *k == n)
            )
        }
    }
}
