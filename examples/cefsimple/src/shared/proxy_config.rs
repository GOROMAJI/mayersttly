use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv6Addr};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProxyConfig {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    #[serde(rename = "type")]
    pub kind: String,
}
impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: "127.0.0.1".into(),
            port: 1080,
            kind: "socks5".into(),
        }
    }
}
impl ProxyConfig {
    pub fn parse(enabled: bool, host: &str, port: &str) -> Option<Self> {
        let host = host.trim();
        let port = port.trim();
        if !port.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let port = port.parse::<u16>().ok().filter(|n| *n > 0)?;
        let host = if let Some(inner) = host.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            inner.parse::<Ipv6Addr>().ok()?.to_string()
        } else if let Ok(ip) = host.parse::<IpAddr>() {
            ip.to_string()
        } else {
            if host.len() > 253
                || host.bytes().all(|c| c.is_ascii_digit() || c == b'.')
                || !host.split('.').all(|l| {
                    !l.is_empty()
                        && l.len() <= 63
                        && !l.starts_with('-')
                        && !l.ends_with('-')
                        && l.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                })
            {
                return None;
            }
            host.to_ascii_lowercase()
        };
        Some(Self {
            enabled,
            host,
            port,
            ..Default::default()
        })
    }
    pub fn server(&self) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        Some(format!("socks5://{host}:{}", self.port))
    }
    pub fn flags(&self) -> Vec<(&'static str, Option<String>)> {
        match self.server() {
            Some(uri) => vec![("proxy-server", Some(uri)), ("disable-quic", None)],
            None => vec![],
        }
    }
    pub fn pending<'a>(&self, saved: &'a Self) -> Option<&'a Self> {
        (self != saved).then_some(saved)
    }
    pub fn publish(&self, out: &mut serde_json::Value, next: &Self) {
        out["proxy_enabled"] = self.enabled.into();
        out["proxy_host"] = self.host.clone().into();
        out["proxy_port"] = self.port.into();
        out["proxy_pending"] = serde_json::json!(self.pending(next));
    }
}
pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ProxyConfig, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value::<ProxyConfig>(v)
        .ok()
        .filter(|p| p.kind == "socks5")
        .and_then(|p| ProxyConfig::parse(p.enabled, &p.host, &p.port.to_string()))
        .unwrap_or_default())
}
#[cfg(test)]
mod tests {
    use super::super::Preferences;
    use super::*;
    fn on() -> ProxyConfig {
        ProxyConfig::parse(true, "127.0.0.1", "1080").unwrap()
    }
    #[test]
    fn off() {
        assert!(!ProxyConfig::default().enabled);
        assert!(ProxyConfig::default().flags().is_empty());
    }
    #[test]
    fn old() {
        let c: Preferences = serde_json::from_str(r#"{"light":true,"lite_home":true}"#).unwrap();
        assert!(c.light && c.lite_home && !c.proxy.enabled);
    }
    #[test]
    fn roundtrip() {
        let c = Preferences {
            proxy: on(),
            ..Default::default()
        };
        let v = serde_json::to_value(c).unwrap();
        assert_eq!(v["proxy"]["type"], "socks5");
        assert_eq!(
            serde_json::from_value::<Preferences>(v).unwrap().proxy,
            on()
        );
    }
    #[test]
    fn server() {
        assert_eq!(on().server().unwrap(), "socks5://127.0.0.1:1080");
    }
    #[test]
    fn quic() {
        assert_eq!(on().flags()[1], ("disable-quic", None));
    }
    #[test]
    fn port() {
        for p in ["", "0", "65536", "-1", "1.5", "+1"] {
            assert!(ProxyConfig::parse(true, "localhost", p).is_none())
        }
    }
    #[test]
    fn hosts() {
        for h in [
            "",
            "bad host",
            "x:22",
            "foo;direct://",
            "user@host",
            "-host",
            "127.0.0.999",
            "a/b",
            "a,b",
            "x?y",
        ] {
            assert!(ProxyConfig::parse(true, h, "1").is_none())
        }
    }
    #[test]
    fn ipv6() {
        assert_eq!(
            ProxyConfig::parse(true, "[::1]", "65535")
                .unwrap()
                .server()
                .unwrap(),
            "socks5://[::1]:65535"
        );
    }
    #[test]
    fn domain() {
        assert_eq!(
            ProxyConfig::parse(true, " Proxy.Example ", "80")
                .unwrap()
                .host,
            "proxy.example"
        );
    }
    #[test]
    fn damaged() {
        let c: Preferences = serde_json::from_str(
            r#"{"decor":false,"proxy":{"type":"http","enabled":true,"host":"x","port":8000}}"#,
        )
        .unwrap();
        assert!(!c.decor && !c.proxy.enabled);
    }
    #[test]
    fn clean_start() { assert!(on().pending(&on()).is_none()); }
    #[test]
    fn edited_port() {
        let saved = ProxyConfig::parse(true, "localhost", "1081").unwrap();
        assert_eq!(on().pending(&saved), Some(&saved));
    }
    #[test]
    fn restarted() {
        let saved = on();
        let boot: ProxyConfig = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert!(boot.pending(&saved).is_none());
    }
    #[test]
    fn reverted() {
        let boot = on();
        assert!(boot.pending(&ProxyConfig::default()).is_some());
        assert!(boot.pending(&on()).is_none());
    }
    #[test]
    fn pending() {
        let mut v = serde_json::json!({});
        ProxyConfig::default().publish(&mut v, &on());
        assert_eq!(v["proxy_enabled"], false);
        assert_eq!(v["proxy_pending"]["enabled"], true);
        on().publish(&mut v, &on());
        assert_eq!(v["proxy_port"], 1080);
        assert_eq!(v["proxy_host"], "127.0.0.1");
        assert!(v["proxy_pending"].is_null());
    }
}
