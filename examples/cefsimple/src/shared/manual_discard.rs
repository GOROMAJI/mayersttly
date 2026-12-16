//! Runtime transitions only. The accepted lifecycle model remains unchanged.
use super::tab_lifecycle::{CloseReason, TabLifecycle};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscardError {
    Missing,
    Closing,
    AlreadyDiscarding,
    AlreadyDiscarded,
    NotBackground,
    Protected,
    Unavailable,
    Stale,
}
pub fn check(state: TabLifecycle, eligible: bool, busy: bool) -> Result<(), DiscardError> {
    match state {
        TabLifecycle::Discarding => Err(DiscardError::AlreadyDiscarding),
        TabLifecycle::Discarded => Err(DiscardError::AlreadyDiscarded),
        TabLifecycle::Background if !eligible || busy => Err(DiscardError::Protected),
        TabLifecycle::Background => Ok(()),
        _ => Err(DiscardError::NotBackground),
    }
}
pub fn begin(
    state: &mut TabLifecycle,
    reason: &mut Option<CloseReason>,
    capture: &mut Option<u64>,
    generation: u64,
    expected: u64,
) -> Result<(), DiscardError> {
    if *state != TabLifecycle::Background
        || reason.is_some()
        || capture.is_some()
        || generation != expected
    {
        return Err(DiscardError::Stale);
    }
    *state = TabLifecycle::Discarding;
    *reason = Some(CloseReason::Discard);
    *capture = Some(generation);
    Ok(())
}
pub fn current(state: TabLifecycle, generation: u64, capture: Option<u64>) -> bool {
    state == TabLifecycle::Discarding && capture == Some(generation)
}
pub fn finish<V>(
    state: &mut TabLifecycle,
    generation: u64,
    capture: &mut Option<u64>,
    view: &mut Option<V>,
) -> Result<Option<V>, DiscardError> {
    if !current(*state, generation, *capture) {
        return Err(DiscardError::Stale);
    }
    // Move the final handle out for disposal after the Shell borrow ends.
    let detached = view.take();
    *state = TabLifecycle::Discarded;
    *capture = None;
    Ok(detached)
}
pub fn selectable(state: TabLifecycle) -> bool {
    state.selectable() || state == TabLifecycle::Discarded
}
pub fn activate(
    state: &mut TabLifecycle,
    view: bool,
    native: bool,
    generation: &mut u64,
    last: &mut Instant,
    now: Instant,
) -> bool {
    // Task 9 intentionally refuses Discarded. Reuse its first-mount logic only
    // after a successful creation, without exposing a transient Dormant state.
    if *state == TabLifecycle::Discarded {
        if !view || native {
            return false;
        }
        *state = TabLifecycle::Dormant;
    }
    state.activate(view, native, generation, last, now)
}

#[cfg(test)]
mod tests {
    use super::super::resource_governor::RecentTabs;
    use super::*;
    use DiscardError::*;
    use TabLifecycle::*;
    #[test]
    fn background() {
        assert_eq!(check(Background, true, false), Ok(()));
        assert_eq!(check(Background, true, true), Err(Protected));
    }
    #[test]
    fn ineligible() {
        for s in [
            Active,
            Dormant,
            TabLifecycle::Closing,
            Detached,
            NativeSettings,
        ] {
            assert_eq!(check(s, true, false), Err(NotBackground));
        }
    }
    #[test]
    fn force_only_ignores_recent() {
        let mut r = RecentTabs::new(3);
        r.touch(9);
        let empty = RecentTabs::new(0);
        for force in [true, false] {
            let effective = if force { &empty } else { &r };
            for (pinned, view, active) in [(true, true, 1), (false, false, 1), (false, true, 9)] {
                assert!(!Background.discardable(view, 9, active, pinned, effective));
            }
            assert_eq!(Background.discardable(true, 9, 1, false, effective), force);
        }
    }
    #[test]
    fn duplicate_requests() {
        assert_eq!(check(Discarding, false, true), Err(AlreadyDiscarding));
        assert_eq!(check(Discarded, false, false), Err(AlreadyDiscarded));
        assert!(!Discarded.discardable(false, 1, 2, false, &RecentTabs::default()));
    }
    #[test]
    fn capture_and_finish() {
        for detached in [false, true] {
            let (mut state, mut reason, mut capture) = (Background, None, None);
            begin(&mut state, &mut reason, &mut capture, 7, 7).unwrap();
            assert_eq!(
                (state, reason, capture),
                (Discarding, Some(CloseReason::Discard), Some(7))
            );
            let mut view = (!detached).then_some(42);
            assert_eq!(
                finish(&mut state, 7, &mut capture, &mut view),
                Ok((!detached).then_some(42))
            );
            assert_eq!((state, view, capture), (Discarded, None, None));
            assert_eq!(finish(&mut state, 7, &mut capture, &mut view), Err(Stale));
        }
    }
    #[test]
    fn stale_before_close() {
        let (mut s, mut reason, mut capture) = (Background, None, None);
        assert_eq!(begin(&mut s, &mut reason, &mut capture, 8, 7), Err(Stale));
        assert_eq!((s, reason, capture), (Background, None, None));
    }
    #[test]
    fn stale_callback() {
        for (mut state, mut captured) in
            [(Active, Some(3)), (Discarding, None), (Discarding, Some(2))]
        {
            let original = (state, captured);
            let mut view = Some(4);
            assert_eq!(finish(&mut state, 3, &mut captured, &mut view), Err(Stale));
            assert_eq!((state, captured), original);
            assert_eq!(view, Some(4));
        }
    }
    #[test]
    fn in_flight_click() {
        let mut state = Discarding;
        let mut n = 3;
        let mut last = Instant::now();
        assert!(!selectable(state));
        assert!(!activate(
            &mut state,
            true,
            false,
            &mut n,
            &mut last,
            Instant::now()
        ));
        assert_eq!((state, n), (Discarding, 3));
    }
    #[test]
    fn restore_only_after_creation() {
        let mut state = Discarded;
        let mut n = 3;
        let mut last = Instant::now();
        assert!(selectable(state));
        assert!(!activate(
            &mut state,
            false,
            false,
            &mut n,
            &mut last,
            Instant::now()
        ));
        assert_eq!((state, n), (Discarded, 3));
        assert!(activate(
            &mut state,
            true,
            false,
            &mut n,
            &mut last,
            Instant::now()
        ));
        assert_eq!((state, n), (Active, 4));
    }
    #[test]
    fn parallel_requests() {
        let mut a = Discarding;
        let mut b = Discarding;
        let mut first = Some(3);
        let mut second = Some(6);
        let mut av = Some(1);
        let mut bv = Some(2);
        finish(&mut b, 6, &mut second, &mut bv).unwrap();
        assert_eq!((a, first, av), (Discarding, Some(3), Some(1)));
        finish(&mut a, 3, &mut first, &mut av).unwrap();
        assert_eq!((av, bv), (None, None));
    }
}
