use super::diagnostics;
use std::collections::BTreeMap;
#[derive(Default)]
pub(super) struct Loads(BTreeMap<u64, bool>);
impl Loads {
    pub fn visible(&self, id: u64) -> bool {
        self.0.contains_key(&id)
    }
    pub fn icon(&self, id: u64) -> &'static str {
        if self.visible(id) { "⟳ " } else { "" }
    }
    pub fn abort(&mut self, id: u64) {
        if let Some(v) = self.0.get_mut(&id) {
            *v = true;
        }
    }
    pub fn change(&mut self, id: u64, start: bool) -> bool {
        if start == self.visible(id) {
            return false;
        }
        diagnostics::hit::loading_state_change_count();
        if start {
            self.0.insert(id, false);
            diagnostics::hit::loading_started_count()
        } else if self.0.remove(&id) == Some(true) {
            diagnostics::hit::loading_cancelled_count()
        } else {
            diagnostics::hit::loading_completed_count()
        }
        true
    }
}
pub(super) fn segment(width: i32, ms: u128) -> (i32, i32) {
    let len = (width / 4).max(1).min(width.max(0));
    let phase = (ms % 1800) as f64 * std::f64::consts::TAU / 1800.;
    (
        ((width - len).max(0) as f64 * (1. - phase.cos()) * 0.5).round() as i32,
        len,
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn start() {
        let mut l = Loads::default();
        assert!(l.change(9, true));
        assert!(l.visible(9));
        assert!(!l.visible(1))
    }
    #[test]
    fn end() {
        let mut l = Loads::default();
        l.change(5, true);
        assert!(l.change(5, false));
        assert!(!l.visible(5))
    }
    #[test]
    fn cancel() {
        let mut l = Loads::default();
        l.change(1, true);
        l.abort(1);
        assert_eq!(l.0[&1], true);
        l.change(1, false);
        assert!(!l.visible(1))
    }
    #[test]
    fn icon() {
        let mut l = Loads::default();
        l.change(2, true);
        assert!(!l.icon(2).is_empty());
        l.change(2, false);
        assert!(l.icon(2).is_empty())
    }
    #[test]
    fn duplicate() {
        let mut l = Loads::default();
        assert!(!l.change(3, false));
        l.change(3, true);
        assert!(!l.change(3, true))
    }
    #[test]
    fn bounds() {
        for ms in 0..3601 {
            let (x, w) = segment(503, ms);
            assert!(x >= 0 && w > 0 && x + w <= 503)
        }
        assert_ne!(segment(503, 0), segment(503, 900))
    }
    #[test]
    fn counters() {
        let keys = diagnostics::snapshot();
        for name in [
            "loading_state_change_count",
            "loading_started_count",
            "loading_completed_count",
            "loading_cancelled_count",
        ] {
            assert!(keys.iter().any(|(k, _)| *k == name))
        }
    }
}
