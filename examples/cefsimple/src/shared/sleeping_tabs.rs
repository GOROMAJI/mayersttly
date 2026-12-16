use super::{
    TabLifecycle,
    discard_guard::{ProtectionLevel, ProtectionReason, Protections},
};
use std::time::Instant;

pub(super) fn reason(r: ProtectionReason) -> &'static str {
    use ProtectionReason::*;
    match r {
        PostNavigation => "страница открыта запросом POST",
        BackForwardHistory => "история переходов",
        SpaState => "состояние веб-приложения",
        DeepScroll => "глубокая прокрутка",
        MediaSession => "воспроизведение медиа",
        MediaPending => "ожидание ответа медиаплеера",
        ActiveDownload => "активная загрузка",
        WebRtcAudio => "активный звонок (микрофон)",
        WebRtcVideo => "активный видеозвонок (камера)",
        ScreenShare => "демонстрация экрана",
        UnsavedForms => "заполненная форма",
        FocusInEditable => "курсор в поле ввода",
    }
}
fn lifecycle(l: TabLifecycle) -> &'static str {
    use TabLifecycle::*;
    match l {
        Active => "Активна",
        Background => "Загружена",
        Discarded => "Выгружена",
        Dormant => "Ещё не открыта",
        Discarding => "Выгружается",
        Closing => "Закрывается",
        Detached => "Отсоединена",
        NativeSettings => "Настройки",
    }
}
fn form(n: u64, words: [&'static str; 3]) -> &'static str {
    words[if (11..=14).contains(&(n % 100)) {
        2
    } else {
        match n % 10 {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        }
    }]
}
fn age(minutes: u64) -> String {
    if minutes == 0 {
        return "только что".into();
    }
    let (n, words) = if minutes < 60 {
        (minutes, ["минуту", "минуты", "минут"])
    } else {
        (minutes / 60, ["час", "часа", "часов"])
    };
    format!("{n} {} назад", form(n, words))
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Indicator {
    pub state: TabLifecycle,
    pub pinned: bool,
    pub minutes: u64,
    pub protections: Protections,
}
impl Indicator {
    pub fn elapsed(since: Instant, now: Instant) -> u64 {
        now.saturating_duration_since(since).as_secs() / 60
    }
    pub fn prefix(&self, active: bool) -> &'static str {
        if active {
            "● "
        } else {
            match self.state {
                TabLifecycle::Discarded => "◌ ",
                TabLifecycle::Dormant => "○ ",
                _ if self.pinned => "◆ ",
                _ => "",
            }
        }
    }
    pub fn panel_age(&self) -> String {
        age(self.minutes)
    }
    pub fn summary(&self) -> String {
        if self.state == TabLifecycle::Discarded {
            format!("Выгружена {}", self.panel_age())
        } else {
            lifecycle(self.state).into()
        }
    }
    pub fn tip(&self, title: &str) -> String {
        let mut lines = vec![title.to_owned()];
        if self.pinned {
            lines.push("Закреплена".into());
        }
        if self.state == TabLifecycle::Discarded {
            lines.push(format!(
                "Вкладка выгружена {}. Будет восстановлена при открытии.",
                age(self.minutes)
            ));
        } else {
            lines.push(self.summary());
            for level in [ProtectionLevel::Blocking, ProtectionLevel::Strong] {
                let reasons = self
                    .protections
                    .iter()
                    .filter(|(_, l)| *l == level)
                    .map(|(r, _)| reason(*r))
                    .collect::<Vec<_>>();
                if !reasons.is_empty() {
                    let text = reasons.join(", ");
                    lines.push(if level == ProtectionLevel::Blocking {
                        format!("Защищена: {text}. Не будет выгружена автоматически.")
                    } else {
                        format!("Защищена: {text}. Автовыгрузка запрещена.")
                    });
                }
            }
        }
        lines.join("\n")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ProtectionReason::*;
    use TabLifecycle::*;
    fn item(state: TabLifecycle) -> Indicator {
        Indicator {
            state,
            pinned: false,
            minutes: 5,
            protections: vec![],
        }
    }
    #[test]
    fn all_reasons() {
        for r in [
            PostNavigation,
            BackForwardHistory,
            SpaState,
            DeepScroll,
            MediaSession,
            MediaPending,
            ActiveDownload,
            WebRtcAudio,
            WebRtcVideo,
            ScreenShare,
            UnsavedForms,
            FocusInEditable,
        ] {
            assert!(!reason(r).is_empty());
        }
    }
    #[test]
    fn states() {
        for l in [
            Active,
            Background,
            Discarded,
            Dormant,
            Discarding,
            Closing,
            Detached,
            NativeSettings,
        ] {
            assert!(!lifecycle(l).is_empty())
        }
    }
    #[test]
    fn minutes() {
        for (n, s) in [
            (0, "только что"),
            (1, "1 минуту назад"),
            (2, "2 минуты назад"),
            (5, "5 минут назад"),
            (11, "11 минут назад"),
            (14, "14 минут назад"),
            (21, "21 минуту назад"),
            (24, "24 минуты назад"),
            (25, "25 минут назад"),
        ] {
            assert_eq!(age(n), s)
        }
    }
    #[test]
    fn hours() {
        for (n, s) in [
            (60, "1 час назад"),
            (120, "2 часа назад"),
            (300, "5 часов назад"),
            (660, "11 часов назад"),
            (1260, "21 час назад"),
        ] {
            assert_eq!(age(n), s)
        }
    }
    #[test]
    fn elapsed() {
        let t = Instant::now();
        for s in [0, 59, 60, 300, 7200] {
            assert_eq!(
                Indicator::elapsed(t, t + std::time::Duration::from_secs(s)),
                s / 60
            )
        }
    }
    #[test]
    fn discarded() {
        let t = item(Discarded).tip("X");
        assert!(t.contains("5 минут назад") && t.contains("Будет восстановлена"))
    }
    #[test]
    fn panel() {
        assert_eq!(item(Discarded).panel_age(), "5 минут назад");
        assert_eq!(item(Discarded).summary(), "Выгружена 5 минут назад")
    }
    #[test]
    fn blocking() {
        let mut i = item(Background);
        i.protections.push((ScreenShare, ScreenShare.level()));
        assert!(i.tip("X").contains("демонстрация экрана"))
    }
    #[test]
    fn strong() {
        let mut i = item(Background);
        i.protections.push((UnsavedForms, UnsavedForms.level()));
        let t = i.tip("X");
        assert!(t.contains("заполненная форма") && t.contains("Автовыгрузка запрещена"))
    }
    #[test]
    fn info_only() {
        let mut i = item(Background);
        i.protections.push((MediaPending, MediaPending.level()));
        assert_eq!(i.tip("X"), "X\nЗагружена");
        assert_eq!(item(Active).tip("X"), "X\nАктивна")
    }
    #[test]
    fn markers() {
        assert_eq!(item(Active).prefix(true), "● ");
        assert_eq!(item(Background).prefix(false), "");
        assert_ne!(item(Discarded).prefix(false), item(Dormant).prefix(false));
        let mut i = item(Background);
        i.pinned = true;
        assert_eq!(i.prefix(false), "◆ ")
    }
}
