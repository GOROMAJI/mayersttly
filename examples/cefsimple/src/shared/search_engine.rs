pub(super) fn resolve(input: &str, engine: &str) -> Result<String, String> {
    let input = input.trim();
    if let Some(q) = input.strip_prefix("d ") {
        return Ok(search("duckduckgo", q.trim()));
    }
    let (engine, input) = if let Some(q) = input.strip_prefix("g ") {
        ("google", q.trim())
    } else if let Some(q) = input.strip_prefix("y ") {
        ("yandex", q.trim())
    } else {
        (engine, input)
    };
    if input.is_empty() {
        return Err("Введите адрес или поисковый запрос".into());
    }
    if let Ok(u) = url::Url::parse(input) {
        if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() {
            if !u.username().is_empty() || u.password().is_some() {
                return Err("Адрес с логином или паролем не поддерживается".into());
            }
            return Ok(u.into());
        }
        if input.contains("://") || matches!(u.scheme(), "javascript" | "data" | "file") {
            return Err("Поддерживаются адреса HTTP и HTTPS".into());
        }
    }
    let authority = input.split('/').next().unwrap_or(input);
    if !input.chars().any(char::is_whitespace)
        && (authority.contains('.')
            || authority == "localhost"
            || authority.starts_with("localhost:"))
    {
        let host = authority.split(':').next().unwrap_or(authority);
        let scheme = if matches!(host, "localhost" | "127.0.0.1") {
            "http"
        } else {
            "https"
        };
        let u = url::Url::parse(&format!("{scheme}://{input}")).map_err(|e| e.to_string())?;
        return super::safe_url(u.as_str(), "").ok_or("Некорректный адрес".into());
    }
    Ok(search(engine, input))
}
fn search(engine: &str, input: &str) -> String {
    let mut u = url::Url::parse(match engine {
        "duckduckgo" => "https://duckduckgo.com/",
        "yandex" => "https://yandex.ru/search/",
        _ => "https://www.google.com/search",
    })
    .unwrap();
    u.query_pairs_mut()
        .append_pair(if engine == "yandex" { "text" } else { "q" }, input);
    u.into()
}
pub(super) fn restore(s: &str) -> &'static str {
    match s {
        "duckduckgo" => "duckduckgo",
        "yandex" => "yandex",
        _ => "google",
    }
}
pub(super) fn next(s: &str) -> &'static str {
    match s {
        "google" => "yandex",
        "yandex" => "duckduckgo",
        _ => "google",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn url_template() {
        assert_eq!(
            resolve("rust", "duckduckgo").unwrap(),
            "https://duckduckgo.com/?q=rust"
        );
    }
    #[test]
    fn prefix() {
        assert_eq!(
            resolve("d example.com", "google").unwrap(),
            "https://duckduckgo.com/?q=example.com"
        );
    }
    #[test]
    fn encoding() {
        assert_eq!(
            resolve("d a b&+#", "yandex").unwrap(),
            "https://duckduckgo.com/?q=a+b%26%2B%23"
        );
    }
    #[test]
    fn legacy() {
        assert_eq!(restore("google"), "google");
        assert_eq!(restore("yandex"), "yandex");
        assert_eq!(restore("unknown"), "google");
    }
    #[test]
    fn cycle() {
        assert_eq!(next(next("google")), "duckduckgo");
        assert_eq!(next("duckduckgo"), "google");
    }
    #[test]
    fn session() {
        use super::super::group_data::Session;
        let mut s: Session =
            serde_json::from_str(r#"{"version":1,"engine":"google","tabs":[],"active":0}"#)
                .unwrap();
        s.engine = next("yandex").into();
        let loaded: Session = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(restore(&loaded.engine), "duckduckgo");
    }
    #[test]
    fn existing() {
        assert!(
            resolve("y кот", "duckduckgo")
                .unwrap()
                .starts_with("https://yandex.ru/")
        );
        assert_eq!(
            resolve("domain.org", "duckduckgo").unwrap(),
            "https://domain.org/"
        );
    }
}
