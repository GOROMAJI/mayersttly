#[derive(Clone, Copy)]
pub(super) struct Drag {
    pub source: u64,
    start: (i32, i32),
    pub active: bool,
}
impl Drag {
    pub fn new(source: u64, x: i32, y: i32) -> Self {
        Self {
            source,
            start: (x, y),
            active: false,
        }
    }
    pub fn advance(&mut self, x: i32, y: i32) -> bool {
        if self.active || (x - self.start.0).abs() + (y - self.start.1).abs() <= 8 {
            return false;
        }
        self.active = true;
        true
    }
    pub fn target(&self, hit: Option<u64>, tabs: impl Iterator<Item = (u64, bool)>) -> Option<u64> {
        let target = hit?;
        if !self.active || target == self.source {
            return None;
        }
        let (mut a, mut b) = (None, None);
        for (id, pinned) in tabs {
            if id == self.source {
                a = Some(pinned)
            }
            if id == target {
                b = Some(pinned)
            }
        }
        (a? == b?).then_some(target)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn drag() -> Drag {
        let mut d = Drag::new(1, 10, 10);
        assert!(d.advance(10, 25));
        d
    }
    #[test]
    fn click() {
        let mut d = Drag::new(1, 0, 0);
        assert!(!d.advance(5, 3));
        assert_eq!(
            d.target(Some(2), [(1, false), (2, false)].into_iter()),
            None
        );
    }
    #[test]
    fn start_once() {
        assert!(!drag().advance(50, 50));
    }
    #[test]
    fn outside() {
        assert_eq!(drag().target(None, [(1, false)].into_iter()), None);
    }
    #[test]
    fn pinned() {
        assert_eq!(
            drag().target(Some(2), [(1, true), (2, false)].into_iter()),
            None
        );
    }
    #[test]
    fn stale() {
        assert_eq!(drag().target(Some(2), [(2, true)].into_iter()), None);
    }
    #[test]
    fn same() {
        assert_eq!(drag().target(Some(1), [(1, true)].into_iter()), None);
    }
    #[test]
    fn valid() {
        assert_eq!(
            drag().target(Some(2), [(2, true), (1, true)].into_iter()),
            Some(2)
        );
    }
}
