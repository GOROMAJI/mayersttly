//! UI owns the cooldown. No browser handles held while evaluating policy.
use super::super::{
    diagnostics::hit,
    resource_governor::{GovernorAction, TabFacts},
    resource_monitor::MemoryPressure,
};
use super::{
    discard_guard::{DiscardError, ProtectionReason, Protections},
    manual_discard::DiscardError as LifecycleError,
};
use std::time::{Duration, Instant};

// Exhaustive mapping keeps the snapshot tied to the manual guard, including
// the scroll threshold. Adding a new reason forces review here.
pub(super) fn facts(id: u64, pinned: bool, protections: Protections) -> TabFacts {
    use ProtectionReason::*;
    let mut t = TabFacts {
        id,
        pinned,
        ..Default::default()
    };
    for (reason, _) in protections {
        match reason {
            MediaSession => t.media = true,
            MediaPending => t.pending = true,
            ActiveDownload => t.downloading = true,
            WebRtcAudio => t.webrtc_audio = true,
            WebRtcVideo => t.webrtc_video = true,
            ScreenShare => t.screen_share = true,
            UnsavedForms => t.unsaved_forms = true,
            FocusInEditable => t.focus_in_editable = true,
            PostNavigation => t.post_navigation = true,
            BackForwardHistory => t.bf_history = true,
            SpaState => t.spa_state = true,
            DeepScroll => t.deep_scroll = true,
        }
    }
    t
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AutoDiscardReport {
    pub attempted: u32,
    // Accepted by request_discard. Actual close is counted by finish_discard.
    pub completed: u32,
    pub blocked: u32,
    pub needs_confirm: u32,
    pub stale: u32,
    pub other_errors: u32,
    pub skipped_rate_limit: bool,
}
// B3 candidate. Three sampler periods allow two intermediate observations.
const INTERVAL: Duration = Duration::from_secs(15);
pub(super) fn reserve(
    last: &mut Option<Instant>,
    pressure: MemoryPressure,
    actions: &[GovernorAction],
    now: Instant,
) -> bool {
    use MemoryPressure::*;
    match pressure {
        Normal => {}
        Elevated => hit::auto_discard_ticks_at_elevated_count(),
        High => hit::auto_discard_ticks_at_high_count(),
        Critical => hit::auto_discard_ticks_at_critical_count(),
    }
    if pressure < High {
        *last = None;
        return false;
    }
    if !actions.iter().any(|a| match a {
        GovernorAction::DiscardCandidate(_) => true,
        GovernorAction::DiscardBatch(ids) => !ids.is_empty(),
        _ => false,
    }) {
        return false;
    }
    if last.is_some_and(|t| now.saturating_duration_since(t) < INTERVAL) {
        hit::auto_discard_skipped_rate_limit_count();
        return true;
    }
    // Reserve before any potentially reentrant CEF call, even on failed attempts.
    *last = Some(now);
    false
}
pub(super) fn execute_actions(
    actions: &[GovernorAction],
    mut request: impl FnMut(u64) -> Result<(), DiscardError>,
) -> AutoDiscardReport {
    use GovernorAction::*;
    let mut report = AutoDiscardReport::default();
    for action in actions {
        let ids = match action {
            // TODO Task 13+1: preload/cache optimization. Counted at planning time.
            StopPreload | FreeTempCaches => continue,
            DiscardCandidate(id) => std::slice::from_ref(id),
            DiscardBatch(ids) => &ids[..ids.len().min(4)],
        };
        for &id in ids {
            report.attempted += 1;
            hit::auto_discard_attempted_count();
            match request(id) {
                Ok(()) => {
                    report.completed += 1;
                    hit::auto_discard_completed_count();
                }
                Err(DiscardError::Blocked(_)) => {
                    report.blocked += 1;
                    hit::auto_discard_blocked_count();
                }
                Err(DiscardError::NeedsConfirmation(_)) => {
                    report.needs_confirm += 1;
                    hit::auto_discard_needs_confirm_count();
                }
                Err(DiscardError::Lifecycle(LifecycleError::Stale)) => {
                    report.stale += 1;
                    hit::auto_discard_stale_count();
                }
                Err(DiscardError::Lifecycle(_)) => {
                    report.other_errors += 1;
                    hit::auto_discard_other_errors_count();
                }
            }
        }
        if !ids.is_empty() {
            break;
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::super::super::{
        resource_governor::ResourceGovernor,
        resource_monitor::{ResourceMonitor, ResourceSample},
    };
    use super::*;
    use GovernorAction::*;
    use MemoryPressure::*;
    use ProtectionReason::*;
    fn plan(why: &[ProtectionReason], bytes: u64, count: u64, recent: bool) -> Vec<GovernorAction> {
        let mut m = ResourceMonitor::default();
        m.record(ResourceSample {
            total_private_bytes: bytes,
            ..Default::default()
        });
        let mut g = ResourceGovernor::default();
        if recent {
            g.touch(1);
            g.touch(2);
        }
        let mut tabs = (1..=count)
            .map(|id| facts(id, false, why.iter().map(|&r| (r, r.level())).collect()))
            .collect::<Vec<_>>();
        g.plan(&m, None, &mut tabs);
        g.actions_planned
    }
    const H: u64 = 1_700_000_000;
    #[test]
    fn snapshot() {
        let t = facts(
            5,
            false,
            [
                WebRtcAudio,
                WebRtcVideo,
                ScreenShare,
                UnsavedForms,
                FocusInEditable,
                PostNavigation,
                BackForwardHistory,
                SpaState,
                DeepScroll,
            ]
            .into_iter()
            .map(|r| (r, r.level()))
            .collect(),
        );
        assert!(
            t.webrtc_audio
                && t.webrtc_video
                && t.screen_share
                && t.unsaved_forms
                && t.focus_in_editable
                && t.post_navigation
                && t.bf_history
                && t.spa_state
                && t.deep_scroll
        );
    }
    macro_rules! exclude {
        ($test:ident,$r:ident) => {
            #[test]
            fn $test() {
                assert_eq!(plan(&[$r], H, 1, false), [FreeTempCaches]);
            }
        };
    }
    exclude!(mic, WebRtcAudio);
    exclude!(camera, WebRtcVideo);
    exclude!(display, ScreenShare);
    exclude!(forms, UnsavedForms);
    exclude!(post, PostNavigation);
    exclude!(scroll, DeepScroll);
    #[test]
    fn info() {
        assert_eq!(
            plan(
                &[SpaState, BackForwardHistory, FocusInEditable],
                H,
                1,
                false
            ),
            [FreeTempCaches, DiscardCandidate(1)]
        );
    }
    #[test]
    fn recent_switch() {
        assert_eq!(plan(&[], H, 3, true), [FreeTempCaches, DiscardCandidate(3)]);
    }
    #[test]
    fn critical_cap() {
        assert_eq!(
            plan(&[], 2_400_000_000, 32, false),
            [DiscardBatch(vec![1, 2, 3, 4])]
        );
    }
    #[test]
    fn single() {
        let mut ids = vec![];
        let r = execute_actions(&plan(&[], H, 32, false), |id| {
            ids.push(id);
            Ok(())
        });
        assert_eq!(ids, [1]);
        assert_eq!((r.attempted, r.completed), (1, 1));
    }
    #[test]
    fn batch_after_block() {
        let mut ids = vec![];
        let r = execute_actions(&[DiscardBatch(vec![1, 2, 3])], |id| {
            ids.push(id);
            if id == 2 {
                Err(DiscardError::Blocked(WebRtcAudio))
            } else {
                Ok(())
            }
        });
        assert_eq!(ids, [1, 2, 3]);
        assert_eq!((r.attempted, r.completed, r.blocked), (3, 2, 1));
    }
    #[test]
    fn error_categories() {
        let r = execute_actions(&[DiscardBatch(vec![1, 2, 3, 4])], |id| {
            Err(match id {
                1 => LifecycleError::Stale.into(),
                2 => DiscardError::NeedsConfirmation(vec![UnsavedForms]),
                3 => LifecycleError::NotBackground.into(),
                _ => LifecycleError::Protected.into(),
            })
        });
        assert_eq!(
            (r.attempted, r.stale, r.needs_confirm, r.other_errors),
            (4, 1, 1, 2)
        );
    }
    #[test]
    fn hints() {
        assert_eq!(
            execute_actions(&[StopPreload, FreeTempCaches], |_| panic!()),
            Default::default()
        );
    }
    #[test]
    fn sequential_high() {
        let mut last = None;
        let start = Instant::now();
        let mut calls = vec![];
        for sec in [0, 5, 10, 15, 20] {
            let actions = plan(&[], H, 32, false);
            if !reserve(&mut last, High, &actions, start + Duration::from_secs(sec)) {
                execute_actions(&actions, |_| {
                    calls.push(sec);
                    Ok(())
                });
            }
        }
        assert_eq!(calls, [0, 15]);
    }
    #[test]
    fn reset() {
        for pressure in [Normal, Elevated] {
            let now = Instant::now();
            let mut last = Some(now);
            reserve(&mut last, pressure, &[], now);
            assert_eq!(last, None);
            assert!(!reserve(&mut last, High, &[DiscardCandidate(2)], now));
        }
    }
    #[test]
    fn mixed_pressure() {
        let now = Instant::now();
        let mut last = Some(now);
        assert!(reserve(
            &mut last,
            Critical,
            &[DiscardBatch(vec![2])],
            now + Duration::from_secs(5)
        ));
    }
    #[test]
    fn no_candidate() {
        let mut last = None;
        assert!(!reserve(&mut last, High, &[FreeTempCaches], Instant::now()));
        assert!(last.is_none());
    }
    #[test]
    fn repeated_action_defensive_cap() {
        let r = execute_actions(
            &[DiscardBatch(vec![1, 2, 3, 4, 5]), DiscardCandidate(6)],
            |_| Ok(()),
        );
        assert_eq!(r.attempted, 4);
    }
}
