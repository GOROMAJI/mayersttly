#[cfg(test)]
use super::diagnostics;
pub const TOOL: i32 = 7950;
pub fn badge(phase: &str, strategy: &str, pid: Option<u32>, error: &str) -> (u32, String) {
    match phase {
        "Starting" => (0xffedb82a, "zapret · запуск…".into()),
        "Error" => (0xffef5350, format!("zapret · ошибка · {error}")),
        "Running" => (
            0xff28bf76,
            format!("zapret · {strategy} (PID {})", pid.unwrap_or_default()),
        ),
        _ => (0xff9299a6, "zapret · выкл".into()),
    }
}
pub fn translate_path(text: &str) -> Result<String, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Сначала выделите текст на странице");
    }
    if text.len() > 500
        || text
            .chars()
            .any(|c| c == '\0' || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err("Выберите простой текст до 500 байт");
    }
    let lang = if text.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё')) {
        "ru|en"
    } else {
        "en|ru"
    };
    Ok(format!(
        "/get?{}",
        url::form_urlencoded::Serializer::new(String::new())
            .append_pair("q", text)
            .append_pair("langpair", lang)
            .finish()
    ))
}
pub fn translated(bytes: Option<&[u8]>) -> Result<String, &'static str> {
    let v: serde_json::Value = serde_json::from_slice(bytes.ok_or("Ошибка сети MyMemory")?)
        .map_err(|_| "Неверный ответ MyMemory")?;
    if v["responseStatus"] != 200 {
        return Err("Сервис перевода недоступен или исчерпан лимит");
    }
    v["responseData"]["translatedText"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() < 8192 && !s.contains('\0'))
        .map(str::to_string)
        .ok_or("Нет перевода")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn off() {
        assert_eq!(badge("Off", "", None, "").0, 0xff9299a6)
    }
    #[test]
    fn active() {
        assert!(
            badge("Running", "general", Some(123), "")
                .1
                .contains("general (PID 123)")
        )
    }
    #[test]
    fn problem() {
        assert_ne!(
            badge("Starting", "", None, "").0,
            badge("Error", "", None, "x").0
        )
    }
    #[test]
    fn toolbar() {
        assert_eq!(TOOL, 7950);
        assert!(
            diagnostics::snapshot()
                .iter()
                .any(|(k, _)| *k == "toolbar_zapret_click_count")
        )
    }
    #[test]
    fn english() {
        assert!(
            translate_path("a&b")
                .unwrap()
                .contains("q=a%26b&langpair=en%7Cru")
        )
    }
    #[test]
    fn russian() {
        assert!(translate_path("мир").unwrap().ends_with("ru%7Cen"))
    }
    #[test]
    fn size() {
        assert!(translate_path(&"я".repeat(251)).is_err());
        assert!(translate_path(" ").is_err())
    }
    #[test]
    fn offline() {
        assert!(translated(None).is_err());
        assert!(translated(Some(b"{}")).is_err())
    }
    #[test]
    fn result() {
        assert_eq!(
            translated(Some(
                br#"{"responseStatus":200,"responseData":{"translatedText":"hi"}}"#
            ))
            .unwrap(),
            "hi"
        )
    }
    #[test]
    fn counter() {
        assert!(
            diagnostics::snapshot()
                .iter()
                .any(|(k, _)| *k == "translate_count")
        )
    }
}
