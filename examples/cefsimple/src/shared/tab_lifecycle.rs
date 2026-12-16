//! Runtime-only states. SavedTab deliberately contains none of this data.
use super::resource_governor::RecentTabs;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabLifecycle {
    Dormant,    // Never mounted. No BrowserView.
    Active,     // BrowserView present, selected.
    Background, // BrowserView present, not selected.
    #[allow(dead_code)]
    Discarding, // Reserved. The view may already have detached.
    #[allow(dead_code)]
    Discarded, // Previously mounted, no BrowserView.
    Closing,    // Close requested, BrowserView still present.
    Detached,   // CEF do_close took the view; awaiting on_before_close.
    NativeSettings, // Native panel, never backed by a BrowserView.
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    User,
    #[allow(dead_code)]
    Discard,
}

impl TabLifecycle {
    pub fn valid(self, view: bool, selected: bool) -> bool {
        match self {
            Self::Active => view && selected,
            Self::Background => view && !selected,
            Self::Closing => view,
            Self::Discarding => true,
            Self::Dormant | Self::Discarded | Self::Detached | Self::NativeSettings => !view,
        }
    }
    pub fn selectable(self) -> bool {
        matches!(
            self,
            Self::Active | Self::Background | Self::Dormant | Self::NativeSettings
        )
    }
    pub fn deactivate(&mut self) {
        if *self == Self::Active {
            *self = Self::Background;
        }
    }
    pub fn activate(
        &mut self,
        has_view: bool,
        native: bool,
        generation: &mut u64,
        last: &mut Instant,
        now: Instant,
    ) -> bool {
        if !self.selectable() || !(has_view || native) {
            return false;
        }
        *self = if has_view {
            Self::Active
        } else {
            Self::NativeSettings
        };
        *last = now;
        *generation = generation.wrapping_add(1);
        debug_assert!(self.valid(has_view, true));
        true
    }
    pub fn request_close(&mut self, reason: &mut Option<CloseReason>) -> bool {
        if !matches!(self, Self::Active | Self::Background) || reason.is_some() {
            return false;
        }
        *reason = Some(CloseReason::User);
        *self = Self::Closing;
        true
    }
    pub fn cancel_close(&mut self, reason: &mut Option<CloseReason>, selected: bool) {
        if *self == Self::Closing && *reason == Some(CloseReason::User) {
            *reason = None;
            *self = if selected {
                Self::Active
            } else {
                Self::Background
            };
        }
    }
    pub fn discardable(
        self,
        view: bool,
        id: u64,
        active: u64,
        pinned: bool,
        recent: &RecentTabs,
    ) -> bool {
        self == Self::Background && view && id != active && !pinned && !recent.contains(id)
    }
}
pub fn take_reason(slot: &mut Option<CloseReason>) -> CloseReason {
    // Window.close() and other CEF-initiated closes have no explicit request.
    slot.take().unwrap_or(CloseReason::User)
}

pub fn counts(tabs: impl Iterator<Item = (TabLifecycle, u64)>) -> [u64; 5] {
    let mut out = [0u64; 5];
    for (state, generation) in tabs {
        match state {
            TabLifecycle::Dormant => out[0] += 1,
            TabLifecycle::Active => out[1] += 1,
            TabLifecycle::Background => out[2] += 1,
            TabLifecycle::Discarded => out[3] += 1,
            _ => {}
        }
        out[4] = out[4].wrapping_add(generation);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::resource_governor::ResourceGovernor;
    use super::*;
    use TabLifecycle::*;
    use std::time::Duration;

    fn activate(state: &mut TabLifecycle, generation: &mut u64, last: &mut Instant) {
        let now = *last + Duration::from_secs(1);
        assert!(state.activate(true, false, generation, last, now));
    }
    #[test]
    fn transitions() {
        let (mut state, mut generation, mut last) = (Dormant, 1, Instant::now());
        activate(&mut state, &mut generation, &mut last);
        assert_eq!(state, Active);
        state.deactivate();
        assert_eq!(state, Background);
        activate(&mut state, &mut generation, &mut last);
        assert_eq!(state, Active);
        assert_eq!(generation, 3);
    }
    #[test]
    fn double_activation() {
        let (mut state, mut generation, mut last) = (Dormant, 1, Instant::now());
        activate(&mut state, &mut generation, &mut last);
        assert_eq!(generation, 2);
        activate(&mut state, &mut generation, &mut last);
        assert_eq!(generation, 3);
    }
    #[test]
    fn timestamps() {
        let mut state = Dormant;
        let start = Instant::now();
        let mut last = start;
        activate(&mut state, &mut 1, &mut last);
        state.deactivate();
        assert_eq!(last, start + Duration::from_secs(1));
    }
    #[test]
    fn failed_creation() {
        let mut state = Dormant;
        let mut generation = 1;
        let start = Instant::now();
        let mut last = start;
        assert!(!state.activate(
            false,
            false,
            &mut generation,
            &mut last,
            start + Duration::from_secs(1)
        ));
        assert_eq!((state, generation, last), (Dormant, 1, start));
    }
    #[test]
    fn eligible() {
        assert!(Background.discardable(true, 2, 1, false, &RecentTabs::default()));
    }
    #[test]
    fn protection() {
        let mut recent = RecentTabs::default();
        for state in [
            Active,
            Dormant,
            Discarded,
            Closing,
            Discarding,
            Detached,
            NativeSettings,
        ] {
            assert!(!state.discardable(true, 2, 1, false, &recent));
            assert!(!state.discardable(false, 2, 1, false, &recent));
        }
        assert!(!Background.discardable(false, 2, 1, false, &recent));
        assert!(!Background.discardable(true, 2, 2, false, &recent));
        assert!(!Background.discardable(true, 2, 1, true, &recent));
        recent.touch(2);
        assert!(!Background.discardable(true, 2, 1, false, &recent));
    }
    #[test]
    fn overlapping_reasons() {
        let mut slots = [None, None];
        let mut a = Active;
        let mut b = Background;
        assert!(a.request_close(&mut slots[0]));
        assert!(b.request_close(&mut slots[1]));
        assert!(!a.request_close(&mut slots[0]));
        assert_eq!(take_reason(&mut slots[1]), CloseReason::User);
        assert_eq!(slots, [Some(CloseReason::User), None]);
        assert_eq!(take_reason(&mut slots[0]), CloseReason::User);
        assert_eq!(slots, [None, None]);
        slots[1] = Some(CloseReason::Discard);
        assert_eq!(take_reason(&mut slots[0]), CloseReason::User);
        assert_eq!(take_reason(&mut slots[1]), CloseReason::Discard);
    }
    #[test]
    fn invariants() {
        for selected in [true, false] {
            assert_eq!(Active.valid(true, selected), selected);
            assert_eq!(Background.valid(true, selected), !selected);
            for s in [Active, Background, Closing] {
                assert!(!s.valid(false, selected));
            }
            for s in [Dormant, Discarded, Detached, NativeSettings] {
                assert!(s.valid(false, selected));
                assert!(!s.valid(true, selected));
            }
            assert!(Closing.valid(true, selected));
            assert!(Discarding.valid(true, selected) && Discarding.valid(false, selected));
        }
    }
    #[test]
    fn restore_and_switch() {
        let mut states = [(Dormant, 1); 24];
        let mut last = Instant::now();
        assert_eq!(counts(states.into_iter()), [24, 0, 0, 0, 24]);
        let mut g = ResourceGovernor::default();
        for id in [5, 3, 5] {
            for (s, _) in &mut states {
                s.deactivate();
            }
            let (s, n) = &mut states[id];
            activate(s, n, &mut last);
            g.touch(id as u64);
            if *n == 2 && id == 5 {
                assert_eq!(counts(states.into_iter()), [23, 1, 0, 0, 25]);
            }
        }
        assert_eq!(g.recent_tabs.protected_ids(), [3, 5]);
        assert_eq!(counts(states.into_iter()), [22, 1, 1, 0, 27]);
        assert_eq!(states[5].1, 3);
    }
    #[test]
    fn closing_removal() {
        let mut tabs = vec![(Background, 2), (Active, 3)];
        let mut slot = None;
        assert!(tabs[0].0.request_close(&mut slot));
        assert_eq!(tabs[0].0, Closing);
        assert_eq!(counts(tabs.iter().copied()), [0, 1, 0, 0, 5]);
        tabs[0].0 = Detached;
        if take_reason(&mut slot) == CloseReason::User {
            tabs.remove(0);
        }
        assert_eq!(counts(tabs.into_iter()), [0, 1, 0, 0, 3]);
    }
    #[test]
    fn cancel_beforeunload() {
        let mut state = Active;
        let mut slot = None;
        assert!(state.request_close(&mut slot));
        assert!(!state.selectable());
        state.cancel_close(&mut slot, false);
        assert_eq!((state, slot), (Background, None));
        assert!(state.request_close(&mut slot));
        state.cancel_close(&mut slot, true);
        assert_eq!((state, slot), (Active, None));
    }
    #[test]
    fn native_panel() {
        let mut state = Dormant;
        let mut n = 1;
        let mut last = Instant::now();
        assert!(state.activate(false, true, &mut n, &mut last, Instant::now()));
        assert_eq!(state, NativeSettings);
        assert!(state.valid(false, true));
        activate(&mut state, &mut n, &mut last);
        assert_eq!(state, Active);
    }
    #[test]
    fn no_discard_restore() {
        let mut s = Discarded;
        let mut n = 1;
        assert!(!s.activate(true, false, &mut n, &mut Instant::now(), Instant::now()));
        assert_eq!((s, n), (Discarded, 1));
    }
}
