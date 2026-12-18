#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Off,
    Checking,
    Ready,
    Error,
}
#[derive(PartialEq, Eq, Debug)]
pub struct Item {
    pub title: String,
    pub tip: String,
    pub tone: Tone,
}

fn short(s: &str) -> String {
    if s.chars().count() > 16 {
        format!("{}…", s.chars().take(15).collect::<String>())
    } else {
        s.into()
    }
}

pub fn socks(server: Option<&str>, result: Option<bool>) -> Item {
    let Some(server) = server else {
        return Item {
            title: "○  SOCKS5 · выкл".into(),
            tip: "Прокси выключен. Открыть настройки SOCKS5".into(),
            tone: Tone::Off,
        };
    };
    let host = server.trim_start_matches("socks5://");
    let (tone, state) = match result {
        Some(true) => (Tone::Ready, "сервер отвечает"),
        Some(false) => (Tone::Error, "нет ответа SOCKS5"),
        None => (Tone::Checking, "проверка…"),
    };
    Item {
        title: format!("●  SOCKS5 · {}", short(host)),
        tip: format!("SOCKS5 · {host} · {state}. Открыть настройки"),
        tone,
    }
}

pub fn winws(pid: Option<u32>, busy: bool, error: &str, strategy: &str) -> Item {
    let label = if strategy.is_empty() {
        "WinWS"
    } else {
        strategy
    };
    let details = pid.map_or_else(|| label.to_owned(), |id| format!("{label} · PID {id}"));
    if busy {
        return Item {
            title: "●  zapret · ожидание".into(),
            tip: format!("Ожидание UAC или процесса · {details}"),
            tone: Tone::Checking,
        };
    }
    if !error.is_empty() {
        return Item {
            title: "●  zapret · ошибка".into(),
            tip: format!("zapret · {details} · {error}"),
            tone: Tone::Error,
        };
    }
    if pid.is_some() {
        return Item {
            title: format!("●  zapret · {}", short(label)),
            tip: format!("zapret · {details}. Открыть настройки"),
            tone: Tone::Ready,
        };
    }
    Item {
        title: "○  zapret · выкл".into(),
        tip: format!("WinWS остановлен · {label}. Открыть настройки zapret"),
        tone: Tone::Off,
    }
}

pub fn target(slot: usize, private: bool) -> Option<i32> {
    match (slot, private) {
        (0, _) => Some(7900),
        (1, false) => Some(7901),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const HOST: Option<&str> = Some("socks5://127.0.0.1:1080");
    #[test]
    fn off() {
        for item in [socks(None, None), winws(None, false, "", "")] {
            assert_eq!(item.tone, Tone::Off);
            assert!(item.title.contains("выкл"));
            assert!(item.tip.contains("Открыть"))
        }
    }
    #[test]
    fn reachable() {
        let item = socks(HOST, Some(true));
        assert!(item.title.contains("127.0.0.1:1080"));
        assert!(item.tip.contains("отвечает"));
        assert_eq!(item.tone, Tone::Ready)
    }
    #[test]
    fn unavailable() {
        let item = socks(HOST, Some(false));
        assert_eq!(item.tone, Tone::Error);
        assert!(item.tip.contains("нет ответа"))
    }
    #[test]
    fn waiting() {
        assert_eq!(socks(HOST, None).tone, Tone::Checking);
        assert_eq!(winws(None, true, "", "").tone, Tone::Checking)
    }
    #[test]
    fn running() {
        let item = winws(Some(12345), false, "", "general");
        assert!(item.title.contains("general"));
        assert!(item.tip.contains("PID 12345"))
    }
    #[test]
    fn failed() {
        let item = winws(None, false, "UAC отменён", "general");
        assert!(item.title.contains("ошибка"));
        assert!(item.tip.contains("UAC отменён"))
    }
    #[test]
    fn together() {
        for item in [
            socks(HOST, Some(true)),
            winws(Some(7), false, "", "general"),
        ] {
            assert_eq!(item.tone, Tone::Ready)
        }
    }
    #[test]
    fn update() {
        assert_ne!(socks(HOST, Some(true)), socks(HOST, Some(false)));
        assert_ne!(
            winws(Some(1), false, "", "a"),
            winws(Some(2), false, "", "a")
        )
    }
    #[test]
    fn long_names() {
        let name = "general (FAKE TLS AUTO ALT2)";
        let v = winws(Some(7), false, "", name);
        assert!(v.title.ends_with('…'));
        assert!(v.tip.contains(name))
    }
    #[test]
    fn clicks() {
        assert_eq!(target(0, false), Some(7900));
        assert_eq!(target(1, false), Some(7901));
        assert_eq!(target(1, true), None)
    }
}
