use super::{Profile, diagnostics, discard_guard::DiscardError};
use std::collections::HashSet;
#[derive(Default)]
pub(crate) struct GameMode {
    pub enabled: bool,
    previous: Option<Profile>,
    pending: HashSet<u64>,
    pub accepted: usize,
    pub protected: usize,
    pub failed: usize,
}
impl GameMode {
    pub fn switch(&mut self, on: bool, current: Profile) -> Option<Profile> {
        if self.enabled == on {
            return None;
        }
        self.enabled = on;
        diagnostics::game_switch(on);
        if on {
            self.previous = Some(current);
            self.accepted = 0;
            self.protected = 0;
            self.failed = 0;
            Some(Profile::Game)
        } else {
            Some(self.previous.take().unwrap_or_default())
        }
    }
    pub fn prepare(&mut self, id: u64, check: Result<(), DiscardError>) -> bool {
        if !self.enabled {
            return false;
        }
        if let Err(e) = check {
            self.rejected(e);
            return false;
        }
        self.pending.insert(id)
    }
    fn rejected(&mut self, e: DiscardError) {
        match e {
            DiscardError::Blocked(_) | DiscardError::NeedsConfirmation(_) => {
                self.protected += 1;
                diagnostics::hit::game_mode_blocked_count();
            }
            _ => self.failed += 1,
        }
    }
    pub fn result(&mut self, id: u64, result: Result<(), DiscardError>) {
        if let Err(e) = result {
            self.pending.remove(&id);
            self.rejected(e)
        } else {
            self.accepted += 1
        }
    }
    pub fn finished(&mut self, id: u64) {
        if self.pending.remove(&id) {
            diagnostics::hit::game_mode_initial_discards();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::super::{
        RecentTabs, TabLifecycle,
        discard_guard::{ProtectionLevel::*, ProtectionReason::*, authorize},
    };
    use super::*;
    use Profile::*;
    fn start() -> GameMode {
        let mut g = GameMode::default();
        assert_eq!(g.switch(true, Work), Some(Game));
        g
    }
    #[test]
    fn off_at_start() {
        assert!(!GameMode::default().enabled)
    }
    #[test]
    fn remembers() {
        assert_eq!(start().previous, Some(Work))
    }
    #[test]
    fn restores() {
        for p in Profile::ALL {
            let mut g = GameMode::default();
            g.switch(true, p);
            assert_eq!(g.switch(false, Game), Some(p));
        }
    }
    #[test]
    fn fallback() {
        let mut g = start();
        g.previous = None;
        assert_eq!(g.switch(false, Game), Some(Balanced))
    }
    #[test]
    fn duplicate_on() {
        let mut g = start();
        assert_eq!(g.switch(true, Game), None);
        assert_eq!(g.previous, Some(Work))
    }
    #[test]
    fn duplicate_off() {
        assert_eq!(GameMode::default().switch(false, Game), None)
    }
    #[test]
    fn strong() {
        let mut g = start();
        assert!(!g.prepare(2, authorize(&vec![(MediaSession, Strong)], false, &[])));
        assert_eq!(g.protected, 1)
    }
    #[test]
    fn blocking() {
        let mut g = start();
        assert!(!g.prepare(2, authorize(&vec![(ScreenShare, Blocking)], false, &[])));
        assert_eq!(g.protected, 1)
    }
    #[test]
    fn recheck() {
        let mut g = start();
        assert!(g.prepare(2, Ok(())));
        g.result(2, Err(DiscardError::Blocked(MediaSession)));
        assert_eq!((g.protected, g.accepted, g.pending.len()), (1, 0, 0))
    }
    fn simulate(media: bool) -> usize {
        let mut g = start();
        for id in 1..=10 {
            let life = if id == 1 {
                TabLifecycle::Active
            } else {
                TabLifecycle::Background
            };
            if !life.discardable(true, id, 1, id == 2, &RecentTabs::new(0)) {
                continue;
            }
            let protections = if id == 3 && media {
                vec![(MediaSession, Strong)]
            } else {
                vec![]
            };
            if g.prepare(id, authorize(&protections, false, &[])) {
                g.result(id, Ok(()));
                g.finished(id)
            }
        }
        assert!(g.pending.is_empty());
        g.accepted
    }
    #[test]
    fn ten_tabs() {
        assert_eq!(simulate(true), 7);
        assert_eq!(simulate(false), 8)
    }
}
