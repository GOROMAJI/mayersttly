//! Pure planning policy. No browser handles, commands or OS calls.
use super::resource_monitor::{MemoryPressure, ResourceMonitor};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    StopPreload,
    FreeTempCaches,
    DiscardOldest,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GovernorAction {
    StopPreload, // Preloading is not implemented yet.
    FreeTempCaches,
    DiscardCandidate(u64),
    DiscardBatch(Vec<u64>),
}
#[derive(Clone)]
pub struct GovernorPolicy {
    pub recent_tabs_limit: usize,
    pub sampling_interval_ms: u64,
    pub elevated_actions: Vec<ActionKind>,
    pub high_actions: Vec<ActionKind>,
    pub critical_actions: Vec<ActionKind>,
}
impl Default for GovernorPolicy {
    fn default() -> Self {
        use ActionKind::*;
        Self {
            recent_tabs_limit: 3, // Candidate setting for Task 12 (Memory Budget).
            sampling_interval_ms: 5000,
            elevated_actions: vec![StopPreload],
            high_actions: vec![FreeTempCaches, DiscardOldest],
            critical_actions: vec![DiscardOldest],
        }
    }
}
#[derive(Clone)]
pub struct RecentTabs {
    order: VecDeque<u64>,
    limit: usize,
}
impl Default for RecentTabs {
    fn default() -> Self {
        Self::new(GovernorPolicy::default().recent_tabs_limit)
    }
}
impl RecentTabs {
    pub fn new(limit: usize) -> Self {
        Self {
            order: VecDeque::new(),
            limit,
        }
    }
    pub fn touch(&mut self, id: u64) {
        self.order.retain(|&x| x != id);
        self.order.push_back(id);
        if self.order.len() > self.limit {
            self.order.pop_front();
        }
    }
    pub fn contains(&self, id: u64) -> bool {
        self.order.contains(&id)
    }
    pub fn protected_ids(&self) -> Vec<u64> {
        self.order.iter().copied().collect()
    }
    pub fn active_count(&self) -> usize {
        self.order.len()
    }
}
#[derive(Default, Clone, Copy)]
pub struct TabFacts {
    pub id: u64,
    pub pinned: bool,
    pub media: bool,
    pub pending: bool,
    pub downloading: bool,
    pub webrtc_audio: bool,
    pub webrtc_video: bool,
    pub screen_share: bool,
    pub unsaved_forms: bool,
    pub focus_in_editable: bool,
    pub post_navigation: bool,
    pub bf_history: bool,
    pub spa_state: bool,
    pub deep_scroll: bool,
}

// A monitor has neither residency nor tab protections. Supply ordered resident
// tabs explicitly, independent of the optional CEF task memory estimates.
pub fn evaluate(
    policy: &GovernorPolicy,
    pressure: MemoryPressure,
    recent: &RecentTabs,
    active: Option<u64>,
    monitor: &ResourceMonitor,
    oldest_first: &[TabFacts],
) -> Vec<GovernorAction> {
    use MemoryPressure::*;
    let Some(sample) = monitor.latest() else {
        return vec![];
    };
    // Partial totals are lower bounds. Keep non-tab hints, suppress discard plans.
    let kinds = match pressure {
        Normal => return vec![],
        Elevated => &policy.elevated_actions,
        High => &policy.high_actions,
        Critical => &policy.critical_actions,
    };
    let mut plan = Vec::new();
    for kind in kinds {
        match kind {
            ActionKind::StopPreload => plan.push(GovernorAction::StopPreload),
            ActionKind::FreeTempCaches => plan.push(GovernorAction::FreeTempCaches),
            ActionKind::DiscardOldest => {
                if sample.partial {
                    continue;
                }
                let mut ids = oldest_first
                    .iter()
                    .filter(|t| {
                        Some(t.id) != active
                            && !recent.contains(t.id)
                            && !t.pinned
                            && !t.media
                            && !t.pending
                            && !t.downloading
                            && !t.webrtc_audio
                            && !t.webrtc_video
                            && !t.screen_share
                            && !t.unsaved_forms
                            && !t.post_navigation
                            && !t.deep_scroll
                            // Focus, history and SPA are informational only.
                    })
                    .map(|t| t.id);
                if pressure == Critical {
                    let batch: Vec<_> = ids.take(4).collect();
                    if !batch.is_empty() {
                        plan.push(GovernorAction::DiscardBatch(batch));
                    }
                } else if let Some(id) = ids.next() {
                    plan.push(GovernorAction::DiscardCandidate(id));
                }
            }
        }
    }
    plan
}

pub struct ResourceGovernor {
    pub(crate) worker: Option<super::resource_sampler::Worker>,
    pub policy: GovernorPolicy,
    pub recent_tabs: RecentTabs,
    pub pressure_transitions: u64,
    // Last tick only: bounded even during prolonged pressure.
    pub actions_planned: Vec<GovernorAction>,
    previous: MemoryPressure,
    // Oldest to newest activations, bounded by the number of open tabs.
    activity: VecDeque<u64>,
}
impl Default for ResourceGovernor {
    fn default() -> Self {
        Self::new(Default::default())
    }
}
impl ResourceGovernor {
    pub fn new(policy: GovernorPolicy) -> Self {
        Self {
            recent_tabs: RecentTabs::new(policy.recent_tabs_limit),
            policy,
            pressure_transitions: 0,
            actions_planned: vec![],
            worker: None,
            previous: MemoryPressure::Normal,
            activity: VecDeque::new(),
        }
    }
    pub fn touch(&mut self, id: u64) {
        self.recent_tabs.touch(id);
        self.activity.retain(|&v| v != id);
        self.activity.push_back(id);
    }
    pub(crate) fn set_recent_limit(&mut self, limit: usize) {
        self.policy.recent_tabs_limit = limit;
        self.recent_tabs.limit = limit;
        self.restore_recent();
    }
    pub fn forget(&mut self, id: u64) {
        self.activity.retain(|&v| v != id);
        self.restore_recent();
    }
    fn restore_recent(&mut self) {
        let skip = self.activity.len().saturating_sub(self.recent_tabs.limit);
        self.recent_tabs.order = self.activity.iter().skip(skip).copied().collect();
    }
    pub fn plan(
        &mut self,
        monitor: &ResourceMonitor,
        active: Option<u64>,
        tabs: &mut [TabFacts],
    ) -> bool {
        // Never activated first, creation ID breaks ties independently of strip order.
        tabs.sort_unstable_by_key(|t| (self.activity.iter().position(|&id| id == t.id), t.id));
        let level = monitor.latest_pressure();
        let changed = level != self.previous;
        if changed {
            self.pressure_transitions = self.pressure_transitions.saturating_add(1);
        }
        self.previous = level;
        self.actions_planned = evaluate(
            &self.policy,
            level,
            &self.recent_tabs,
            active,
            monitor,
            tabs,
        );
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::super::resource_monitor::ResourceSample;
    use super::*;
    use GovernorAction::*;
    use MemoryPressure::*;
    fn tab(id: u64) -> TabFacts {
        TabFacts {
            id,
            ..Default::default()
        }
    }
    fn monitor(bytes: u64, partial: bool) -> ResourceMonitor {
        let mut m = ResourceMonitor::default();
        m.record(ResourceSample {
            total_private_bytes: bytes,
            partial,
            ..Default::default()
        });
        m
    }
    fn run(n: u64, tabs: &[TabFacts]) -> Vec<GovernorAction> {
        let m = monitor(n, false);
        evaluate(
            &Default::default(),
            m.latest_pressure(),
            &Default::default(),
            None,
            &m,
            tabs,
        )
    }
    #[test]
    fn recent_empty() {
        let mut r = RecentTabs::new(0);
        assert_eq!(r.active_count(), 0);
        r.touch(1);
        assert!(!r.contains(1));
    }
    #[test]
    fn recent_move_and_overflow() {
        let mut r = RecentTabs::default();
        for id in [1, 2, 3, 1, 4] {
            r.touch(id)
        }
        assert_eq!(r.protected_ids(), [3, 1, 4]);
        assert_eq!(r.active_count(), 3);
    }
    #[test]
    fn normal() {
        assert!(run(1_050_000_000, &[tab(1)]).is_empty());
    }
    #[test]
    fn elevated() {
        assert_eq!(run(1_200_000_000, &[]), [StopPreload]);
    }
    #[test]
    fn high_without_estimates() {
        assert_eq!(
            run(1_600_000_000, &[tab(3), tab(2)]),
            [FreeTempCaches, DiscardCandidate(3)]
        );
    }
    #[test]
    fn critical_order_and_determinism() {
        let tabs = [tab(7), tab(2), tab(1)];
        let a = run(2_400_000_000, &tabs);
        assert_eq!(a, [DiscardBatch(vec![7, 2, 1])]);
        assert_eq!(a, run(2_400_000_000, &tabs));
    }
    #[test]
    fn empty_monitor() {
        assert!(
            evaluate(
                &Default::default(),
                Critical,
                &Default::default(),
                None,
                &Default::default(),
                &[tab(7)]
            )
            .is_empty()
        );
    }
    #[test]
    fn active_and_recent() {
        let mut g = ResourceGovernor::default();
        for id in 1..=3 {
            g.touch(id)
        }
        g.plan(
            &monitor(2_400_000_000, false),
            Some(4),
            &mut [tab(1), tab(2), tab(3), tab(4), tab(5)],
        );
        assert_eq!(g.actions_planned, [DiscardBatch(vec![5])]);
    }
    #[test]
    fn protections() {
        let tabs = [
            TabFacts {
                pinned: true,
                ..tab(1)
            },
            TabFacts {
                media: true,
                ..tab(2)
            },
            TabFacts {
                pending: true,
                ..tab(3)
            },
            TabFacts {
                downloading: true,
                ..tab(4)
            },
            tab(5),
        ];
        assert_eq!(run(2_400_000_000, &tabs), [DiscardBatch(vec![5])]);
        assert!(run(2_400_000_000, &tabs[..4]).is_empty());
        assert_eq!(run(1_600_000_000, &tabs[..4]), [FreeTempCaches]);
    }
    #[test]
    fn incomplete() {
        let mut g = ResourceGovernor::default();
        g.plan(&monitor(1_600_000_000, true), None, &mut [tab(1)]);
        assert_eq!(g.actions_planned, [FreeTempCaches]);
        g.plan(&monitor(2_400_000_000, true), None, &mut [tab(1)]);
        assert!(g.actions_planned.is_empty());
    }
    #[test]
    fn lru_not_strip_order() {
        let mut g = ResourceGovernor::default();
        for id in [4, 1, 2, 3, 5] {
            g.touch(id)
        }
        g.plan(
            &monitor(1_600_000_000, false),
            Some(5),
            &mut [tab(1), tab(2), tab(3), tab(4), tab(5)],
        );
        assert_eq!(g.actions_planned, [FreeTempCaches, DiscardCandidate(4)]);
        g.forget(5);
        assert_eq!(g.recent_tabs.protected_ids(), [1, 2, 3]);
    }
    #[test]
    fn transitions_and_reset() {
        let mut g = ResourceGovernor::default();
        for n in [0, 1_600_000_000, 1_600_000_000, 0] {
            g.plan(&monitor(n, false), None, &mut [tab(1)]);
        }
        assert_eq!(g.pressure_transitions, 2);
        assert!(g.actions_planned.is_empty());
    }
}
