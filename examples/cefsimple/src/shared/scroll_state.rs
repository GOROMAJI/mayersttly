//! Runtime only. A discard keeps the last main-frame Y offset, never form
//! contents, POST bodies, history entries, JS objects or nested scrollers.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollState {
    pub y: Option<i32>,
    pub captured_at_ms: u64,
    pub token: i32,
    pub ended: bool,
    pub sent: bool,
    armed: bool,
    pending: Option<i32>,
    awaiting: Option<i32>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    Restored,
    Skipped,
}
impl ScrollState {
    pub fn arm(&mut self) {
        self.armed = true;
        self.sent = false;
        self.ended = false;
    }
    pub fn start(&mut self, same_url: bool) -> Outcome {
        let mut outcome = self.abort();
        if self.armed {
            if same_url {
                self.pending = self.y;
            }
            if self.pending.is_none() {
                outcome = Outcome::Skipped;
            }
        }
        self.armed = false;
        self.y = None;
        self.captured_at_ms = 0;
        self.token = self.token.wrapping_add(1);
        outcome
    }
    pub fn abort(&mut self) -> Outcome {
        self.ended = false;
        self.sent = false;
        let lost = self.pending.is_some() || self.awaiting.is_some();
        self.pending = None;
        self.awaiting = None;
        if lost {
            Outcome::Skipped
        } else {
            Outcome::None
        }
    }
    pub fn fail(&mut self) -> Outcome {
        let armed = std::mem::take(&mut self.armed);
        let outcome = self.abort();
        if armed { Outcome::Skipped } else { outcome }
    }
    pub fn install(&mut self) -> Option<(i32, Option<i32>)> {
        if self.sent || !self.ended || self.armed {
            return None;
        }
        self.sent = true;
        self.awaiting = self.pending.take();
        Some((self.token, self.awaiting))
    }
    pub fn capture(&mut self, token: i32, y: i32, now: u64) -> Option<Outcome> {
        if !self.sent || token != self.token || y < 0 {
            return None;
        }
        self.y = Some(y);
        self.captured_at_ms = now;
        Some(match self.awaiting.take() {
            Some(expected) if expected == y => Outcome::Restored,
            Some(_) => Outcome::Skipped,
            None => Outcome::None,
        })
    }
    pub fn timeout(&mut self, token: i32) -> Outcome {
        if self.token == token && self.awaiting.take().is_some() {
            Outcome::Skipped
        } else {
            Outcome::None
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscardWarning {
    PostNavigation,
    BackForwardHistory,
    SpaState,
    DeepScroll,
}
pub fn warnings_for(post: bool, bf: bool, spa: bool, scroll: ScrollState) -> Vec<DiscardWarning> {
    use DiscardWarning::*;
    // Roughly a viewport. Candidate for a configurable Memory Budget setting.
    [
        (post, PostNavigation),
        (bf, BackForwardHistory),
        (spa, SpaState),
        (scroll.y.is_some_and(|y| y >= 500), DeepScroll),
    ]
    .into_iter()
    .filter_map(|(flag, warning)| flag.then_some(warning))
    .collect()
}
pub fn commit_post(pending: &mut bool) -> bool {
    std::mem::take(pending)
}

#[cfg(test)]
mod tests {
    use super::*;
    use DiscardWarning::*;
    use Outcome::{Restored, Skipped};
    fn page(y: i32) -> ScrollState {
        let mut s = ScrollState::default();
        s.start(true);
        s.ended = true;
        let (token, target) = s.install().unwrap();
        assert_eq!(target, None);
        assert_eq!(s.capture(token, y, 123), Some(Outcome::None));
        assert_eq!(s.captured_at_ms, 123);
        s
    }
    fn resume(y: i32) -> ScrollState {
        let mut s = page(y);
        s.arm();
        assert_eq!(s.capture(s.token, 8, 124), None);
        assert_eq!(s.start(true), Outcome::None);
        assert_eq!(s.install(), None);
        s.ended = true;
        assert_eq!(s.install(), Some((s.token, Some(y))));
        s
    }
    #[test]
    fn capture_reset() {
        let mut s = page(1500);
        assert_eq!(s.y, Some(1500));
        s.start(true);
        assert_eq!((s.y, s.captured_at_ms), (None, 0));
    }
    #[test]
    fn once() {
        let mut s = resume(1500);
        assert_eq!(s.capture(s.token, 1500, 999), Some(Restored));
        assert_eq!(s.install(), None);
        s.start(true);
        s.ended = true;
        assert_eq!(s.install(), Some((s.token, None)));
    }
    #[test]
    fn zero() {
        let mut s = resume(0);
        assert_eq!(s.capture(s.token, 0, 9), Some(Restored));
    }
    #[test]
    fn clamp() {
        let mut s = resume(5000);
        assert_eq!(s.capture(s.token, 800, 456), Some(Skipped));
        assert_eq!(s.y, Some(800));
    }
    #[test]
    fn missing() {
        let mut s = ScrollState::default();
        s.arm();
        assert_eq!(s.start(true), Skipped);
    }
    #[test]
    fn redirect() {
        let mut s = page(1500);
        s.arm();
        assert_eq!(s.start(false), Skipped);
        s.ended = true;
        assert_eq!(s.install(), Some((s.token, None)));
    }
    #[test]
    fn error() {
        let mut s = page(42);
        s.arm();
        assert_eq!(s.fail(), Skipped);
        assert_eq!(s.fail(), Outcome::None);
        assert_eq!(s.start(true), Outcome::None);
    }
    #[test]
    fn stale() {
        let mut s = resume(42);
        assert_eq!(s.capture(s.token - 1, 42, 99), None);
        assert_eq!(s.capture(s.token, -1, 99), None);
        assert_eq!(s.timeout(s.token - 1), Outcome::None);
        assert_eq!(s.timeout(s.token), Skipped);
        assert_eq!(s.timeout(s.token), Outcome::None);
    }
    #[test]
    fn empty() {
        assert!(warnings_for(false, false, false, ScrollState::default()).is_empty());
    }
    #[test]
    fn post() {
        let mut p = true;
        assert_eq!(
            warnings_for(commit_post(&mut p), false, false, page(0)),
            [PostNavigation]
        );
        assert!(!commit_post(&mut p));
    }
    #[test]
    fn bf() {
        assert_eq!(
            warnings_for(false, true, false, page(0)),
            [BackForwardHistory]
        );
    }
    #[test]
    fn spa() {
        assert_eq!(warnings_for(false, false, true, page(0)), [SpaState]);
    }
    #[test]
    fn threshold() {
        assert!(warnings_for(false, false, false, page(499)).is_empty());
        assert_eq!(warnings_for(false, false, false, page(500)), [DeepScroll]);
    }
    #[test]
    fn combined() {
        assert_eq!(
            warnings_for(true, true, true, page(600)),
            [PostNavigation, BackForwardHistory, SpaState, DeepScroll]
        );
    }
}
