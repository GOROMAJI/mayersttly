//! Bounded, window-local media observations. No URLs, license data or keys.
use serde_json::{Value, json};
pub const NAMES: [&str; 12] = [
    "AAC-LC",
    "HE-AAC",
    "MP3",
    "Opus Ogg",
    "Opus WebM",
    "H.264 Baseline",
    "H.264 Main",
    "H.264 High",
    "HEVC",
    "AV1",
    "VP9",
    "VP8",
];
pub fn service(url: &str) -> Option<&'static str> {
    let u = url::Url::parse(url).ok()?;
    if u.scheme() != "https" {
        return None;
    }
    match u.host_str()? {
        "www.spotify.com" if u.path().ends_with("/why-not-available/") => Some("Spotify"),
        "open.spotify.com" => Some("Spotify"),
        "music.yandex.ru" | "music.yandex.com" => Some("Яндекс Музыка"),
        _ => None,
    }
}
#[derive(Default)]
pub struct Probe {
    pub panel: Option<u64>,
    pub watched: Vec<u64>,
    pub disk: Option<bool>,
    pub codecs: Value,
    pub widevine: Option<bool>,
    pub eme: Value,
    pub events: Vec<String>,
    pub errors: u64,
}
impl Probe {
    pub fn results(&mut self, s: &str) -> bool {
        if s.len() > 2048 {
            return false;
        }
        let Ok(v) = serde_json::from_str::<Value>(s) else {
            return false;
        };
        let Some(c) = v["codecs"].as_array() else {
            return false;
        };
        let Some(e) = v["eme"].as_array() else {
            return false;
        };
        if c.len() != 12
            || c.iter()
                .any(|a| !matches!(a.as_str(), Some("" | "maybe" | "probably")))
        {
            return false;
        }
        if e.len() != 3
            || e.iter().any(|a| {
                !matches!(
                    a.as_str(),
                    Some(
                        "ok" | "timeout"
                            | "no-api"
                            | "NotSupportedError"
                            | "SecurityError"
                            | "NotAllowedError"
                            | "other"
                    )
                )
            })
        {
            return false;
        }
        self.codecs = Value::Object(
            NAMES
                .iter()
                .zip(c)
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        );
        self.widevine = if e.iter().any(|a| a == "ok") {
            Some(true)
        } else if e.iter().all(|a| a == "NotSupportedError") {
            Some(false)
        } else {
            None
        };
        self.eme = v["eme"].clone();
        true
    }
    pub fn record(&mut self, site: &str, kind: &str) -> bool {
        if !matches!(
            kind,
            "encrypted"
                | "waitingforkey"
                | "playing"
                | "loadedmetadata"
                | "MEDIA_ERR_ABORTED"
                | "MEDIA_ERR_NETWORK"
                | "MEDIA_ERR_DECODE"
                | "MEDIA_ERR_SRC_NOT_SUPPORTED"
                | "error"
                | "load_failed"
                | "HTTP 2xx"
                | "HTTP 3xx"
                | "HTTP 4xx"
                | "HTTP 5xx"
                | "EME NotSupportedError"
                | "EME SecurityError"
                | "EME NotAllowedError"
                | "EME other"
                | "EME ok"
                | "MSE AAC"
                | "MSE Opus"
                | "MSE MP3"
                | "MSE H264"
                | "MSE VP9"
                | "MSE other"
                | "регион недоступен"
                | "probe AAC"
                | "probe MP3"
                | "probe Opus"
                | "probe H264"
                | "probe VP9"
        ) {
            return false;
        }
        let error = kind.starts_with("EME ") && kind != "EME ok";
        self.errors += u64::from(error);
        if self.events.len() == 48 {
            self.events.remove(0);
        }
        self.events.push(format!("{site} · {kind}"));
        error
    }
    pub fn publish(&self, v: &mut Value, gpu: Option<bool>) {
        v["media_codecs_supported"] = self.codecs.clone();
        v["widevine_available"] = json!(self.widevine);
        v["widevine_probes"] = self.eme.clone();
        v["widevine_file_found"] = json!(self.disk);
        v["media_foundation_enabled"] = Value::Null;
        v["gpu_process_running"] = json!(gpu);
        v["media_events"] = json!(self.events);
        v["eme_errors_count"] = self.errors.into();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(e: Value) -> Probe {
        let mut p = Probe::default();
        assert!(p.results(&json!({"codecs":vec!["maybe";12],"eme":e}).to_string()));
        p
    }
    #[test]
    fn widevine() {
        assert_eq!(
            sample(json!(["NotSupportedError", "ok", "timeout"])).widevine,
            Some(true)
        );
    }
    #[test]
    fn missing() {
        assert_eq!(
            sample(json!(vec!["NotSupportedError"; 3])).widevine,
            Some(false)
        );
    }
    #[test]
    fn unknown() {
        assert_eq!(sample(json!(vec!["timeout"; 3])).widevine, None);
    }
    #[test]
    fn bad() {
        assert!(!Probe::default().results("{}"));
    }
    #[test]
    fn output() {
        let mut v = json!({});
        sample(json!(vec!["ok"; 3])).publish(&mut v, Some(true));
        assert_eq!(v["media_codecs_supported"]["VP9"], "maybe");
        assert_eq!(v["gpu_process_running"], true);
        assert!(v["media_foundation_enabled"].is_null());
    }
    #[test]
    fn origins() {
        assert!(service("https://open.spotify.com.evil.test").is_none());
        assert_eq!(service("https://music.yandex.ru/"), Some("Яндекс Музыка"));
    }
    #[test]
    fn bounded() {
        let mut p = Probe::default();
        for _ in 0..60 {
            p.record("test", "encrypted");
        }
        p.record("test", "EME NotSupportedError");
        p.record("test", "waitingforkey");
        assert_eq!(p.events.len(), 48);
        assert_eq!(p.errors, 1);
    }
}
