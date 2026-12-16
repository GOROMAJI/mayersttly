//! CEF-independent presentation and batch selection.
use super::super::resource_monitor::MemoryPressure;
use super::{
    TabLifecycle,
    discard_guard::{ProtectionLevel, Protections},
};

pub(super) fn bytes(n: u64) -> String {
    let (unit, scale) = match n {
        0..=999 => return format!("{n} Б"),
        1000..=999_999 => ("КБ", 1000u64),
        1_000_000..=999_999_999 => ("МБ", 1_000_000),
        1_000_000_000..=999_999_999_999 => ("ГБ", 1_000_000_000),
        _ => ("ТБ", 1_000_000_000_000),
    };
    let value = format!("{:.2}", n as f64 / scale as f64);
    format!(
        "{} {unit}",
        value.trim_end_matches('0').trim_end_matches('.')
    )
}

pub(super) fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60)
}

pub(super) fn pressure(p: MemoryPressure, light: bool) -> (&'static str, u32) {
    use MemoryPressure::*;
    let (text, dark, pale) = match p {
        Normal => ("● Normal", 0xff65d5a5, 0xff126443),
        Elevated => ("● Elevated", 0xffedd46c, 0xff745900),
        High => ("● High", 0xffffaa62, 0xff954200),
        Critical => ("● Critical", 0xffff8890, 0xffae2036),
    };
    (text, if light { pale } else { dark })
}

pub(super) fn counts(states: impl Iterator<Item = TabLifecycle>) -> (usize, usize, usize) {
    use TabLifecycle::*;
    states.fold((0, 0, 0), |(n, loaded, gone), s| {
        (
            n + 1,
            loaded + usize::from(matches!(s, Active | Background)),
            gone + usize::from(s == Discarded),
        )
    })
}

pub(super) fn estimate(state: TabLifecycle, n: Option<u64>) -> String {
    if matches!(state, TabLifecycle::Active | TabLifecycle::Background) {
        if let Some(v) = n {
            return format!("≈ {}", bytes(v));
        }
    }
    "—".into()
}

#[derive(Default)]
pub(super) struct Selection {
    pub ids: Vec<u64>,
    pub strong: usize,
    pub blocking: usize,
}
impl Selection {
    pub fn consider(&mut self, id: u64, eligible: bool, list: &Protections) {
        use ProtectionLevel::*;
        if list.iter().any(|x| x.1 == Blocking) {
            self.blocking += 1
        } else if list.iter().any(|x| x.1 == Strong) {
            self.strong += 1
        } else if eligible {
            self.ids.push(id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::discard_guard::{ProtectionLevel::*, ProtectionReason::*};
    use super::*;
    use TabLifecycle::*;
    #[test]
    fn units() {
        for (n, t) in [
            (0, "0 Б"),
            (1000, "1 КБ"),
            (1_000_000, "1 МБ"),
            (842_000_000, "842 МБ"),
            (1_000_000_000, "1 ГБ"),
            (1_000_000_000_000, "1 ТБ"),
        ] {
            assert_eq!(bytes(n), t)
        }
    }
    #[test]
    fn rounding() {
        assert_eq!(bytes(1_239_999_999), "1.24 ГБ")
    }
    #[test]
    fn times() {
        assert_eq!(clock(90_061_000), "01:01:01")
    }
    #[test]
    fn levels() {
        use MemoryPressure::*;
        for p in [Normal, Elevated, High, Critical] {
            let (t, c) = pressure(p, false);
            assert_eq!(t, format!("● {p:?}"));
            assert_ne!(c, pressure(p, true).1)
        }
    }
    #[test]
    fn mixed() {
        assert_eq!(
            counts([Active, Background, Discarded, Dormant].into_iter()),
            (4, 2, 1)
        )
    }
    #[test]
    fn empty() {
        assert_eq!(counts(std::iter::empty()), (0, 0, 0))
    }
    #[test]
    fn all_gone() {
        assert_eq!(counts([Discarded; 4].into_iter()), (4, 0, 4))
    }
    #[test]
    fn estimates() {
        assert_eq!(estimate(Discarded, Some(123)), "—");
        assert_eq!(estimate(Background, None), "—");
        assert_eq!(estimate(Background, Some(84_000_000)), "≈ 84 МБ")
    }
    #[test]
    fn allowed() {
        let mut x = Selection::default();
        x.consider(1, true, &vec![(SpaState, Info)]);
        x.consider(2, false, &vec![]);
        assert_eq!(x.ids, [1])
    }
    #[test]
    fn protected() {
        let mut x = Selection::default();
        x.consider(1, true, &vec![(DeepScroll, Strong)]);
        x.consider(
            2,
            true,
            &vec![(UnsavedForms, Strong), (WebRtcAudio, Blocking)],
        );
        assert_eq!((x.strong, x.blocking, x.ids.len()), (1, 1, 0))
    }
}
