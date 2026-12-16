//! UI-thread batch. Model changes are synchronous; only rendering is merged.
#[derive(Default, Debug, PartialEq)]
pub struct UiDirty {
    pub theme: bool,
    pub layout: bool,
    pub address: bool,
    pub navigation: bool,
    pub active_tab: bool,
    pub changed_tabs: Vec<u64>,
}
impl UiDirty {
    pub fn mark_tab_changed(&mut self, id: u64) {
        if !self.changed_tabs.contains(&id) {
            self.changed_tabs.push(id);
        }
    }
    pub fn url(&mut self) {
        self.address = true;
        self.navigation = true;
    }
    pub fn activate(&mut self, old: u64, new: u64, visible: bool) {
        self.active_tab = true;
        self.layout |= !visible;
        self.url();
        self.mark_tab_changed(old);
        self.mark_tab_changed(new);
    }
}
#[derive(Default)]
pub struct Queue {
    pub bounds: Option<(i32, i32)>,
    pub dirty: UiDirty,
    pub posted: bool,
    pub running: bool,
}
impl Queue {
    pub fn can_flush(&self, closing: bool, window: bool) -> bool {
        !self.running && !closing && window
    }
    pub fn schedule(&mut self) -> bool {
        if self.posted || self.running || self.dirty == UiDirty::default() {
            return false;
        }
        self.posted = true;
        true
    }
    pub fn take(&mut self) -> UiDirty {
        std::mem::take(&mut self.dirty)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shutdown_and_cancel() {
        let mut q = Queue::default();
        q.dirty.mark_tab_changed(1);
        assert!(q.schedule());
        assert!(!q.can_flush(true, true));
        assert!(!q.can_flush(false, false));
        assert!(q.can_flush(false, true));
        assert_eq!(q.take().changed_tabs, [1]);
    }
    #[test]
    fn titles() {
        let mut q = Queue::default();
        for first in [true, false] {
            q.dirty.mark_tab_changed(1);
            assert_eq!(q.schedule(), first);
        }
        assert_eq!(q.take().changed_tabs, [1]);
    }
    #[test]
    fn mixed() {
        let mut q = Queue::default();
        q.dirty.mark_tab_changed(2);
        q.dirty.url();
        assert_eq!(
            q.take(),
            UiDirty {
                address: true,
                navigation: true,
                changed_tabs: vec![2],
                ..Default::default()
            }
        );
        assert_eq!(q.dirty, UiDirty::default());
    }
    #[test]
    fn activation() {
        for visible in [true, false] {
            let mut d = UiDirty::default();
            d.activate(3, 5, visible);
            assert_eq!(
                d,
                UiDirty {
                    theme: false,
                    layout: !visible,
                    address: true,
                    navigation: true,
                    active_tab: true,
                    changed_tabs: vec![3, 5]
                }
            );
        }
    }
    #[test]
    fn theme() {
        let mut q = Queue::default();
        q.dirty.theme = true;
        assert_eq!(
            q.take(),
            UiDirty {
                theme: true,
                ..Default::default()
            }
        );
        assert_eq!(q.dirty, UiDirty::default());
    }
    #[test]
    fn round_trip() {
        let mut d = UiDirty::default();
        d.activate(1, 2, false);
        d.activate(2, 1, true);
        assert!(d.layout);
        assert_eq!(d.changed_tabs, [1, 2]);
    }
    #[test]
    fn reentrant() {
        let mut q = Queue::default();
        q.dirty.url();
        q.running = true;
        let batch = q.take();
        q.dirty.mark_tab_changed(5);
        assert!(!q.schedule());
        assert!(batch.address);
        q.running = false;
        assert!(q.schedule());
        assert_eq!(q.take().changed_tabs, [5]);
    }
}
