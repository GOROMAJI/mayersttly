//! Per-window media cache, keyed by Shell tab ID (not the CEF browser ID).
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub(crate) struct Media {
    pub(super) serial: i32,
    pub(super) pending: HashMap<u64, i32>,
    pub(super) sessions: BTreeMap<u64, serde_json::Value>,
    pub(super) last: Option<std::time::Instant>,
}

impl Media {
    pub(crate) fn tracks(&self, id: u64) -> bool {
        self.sessions.contains_key(&id) || self.pending.contains_key(&id)
    }

    // Shared by close, committed document changes and future discard.
    pub(crate) fn clear_media_for_tab(&mut self, id: u64) {
        self.sessions.remove(&id);
        self.pending.remove(&id);
    }

    pub(crate) fn document_changed(&mut self, id: u64, old: &str, new: &str) {
        // Called only for a committed main-frame document, never pushState.
        let without_fragment = |s: &str| s.find('#').unwrap_or(s.len());
        let old = &old[..without_fragment(old)];
        let new = &new[..without_fragment(new)];
        if new.is_empty() || old == new {
            return;
        }
        if let (Some((a, x)), Some((b, y))) = (old.split_once(':'), new.split_once(':')) {
            if a.eq_ignore_ascii_case(b) && x == y {
                return;
            }
        }
        self.clear_media_for_tab(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(media: &mut Media, id: u64) {
        media
            .sessions
            .insert(id, serde_json::json!({"playing": true, "id": id}));
        media.pending.insert(id, 17);
    }

    #[test]
    fn five_hundred_close_cycles_return_to_zero() {
        let mut m = Media::default();
        for id in 1..=500 {
            seed(&mut m, id);
            assert_eq!((m.sessions.len(), m.pending.len()), (1, 1));
            m.clear_media_for_tab(id);
            assert_eq!((m.sessions.len(), m.pending.len()), (0, 0));
        }
    }

    #[test]
    fn idempotent_isolated_and_partial_entries() {
        let mut m = Media::default();
        let mut other = Media::default();
        m.clear_media_for_tab(1);
        seed(&mut m, 1);
        seed(&mut m, 2);
        seed(&mut other, 1);
        m.clear_media_for_tab(1);
        m.clear_media_for_tab(1);
        assert!(!m.tracks(1));
        assert_eq!(m.pending.get(&2), Some(&17));
        assert_eq!(m.sessions[&2]["id"], 2);
        assert!(other.tracks(1));
        m.sessions.remove(&2);
        assert!(m.tracks(2));
        m.clear_media_for_tab(2);
        seed(&mut m, 3);
        m.pending.remove(&3);
        assert!(m.tracks(3));
        m.clear_media_for_tab(3);
        assert_eq!((m.sessions.len(), m.pending.len()), (0, 0));
    }

    #[test]
    fn preserves_scheme_case_and_fragment_changes() {
        let mut m = Media::default();
        seed(&mut m, 4);
        for url in [
            "https://a/p#1",
            "HTTPS://a/p#1",
            "https://a/p",
            "https://a/p#2",
            "",
        ] {
            m.document_changed(4, "https://a/p#1", url);
            assert!(m.sessions.contains_key(&4) && m.pending.contains_key(&4));
        }
    }

    #[test]
    fn committed_navigation_clears_only_the_target() {
        let mut m = Media::default();
        seed(&mut m, 1);
        for url in [
            "https://b/p",
            "http://a/p",
            "https://a/P",
            "https://a/p?q=1",
        ] {
            seed(&mut m, 2);
            m.document_changed(2, "https://a/p#old", url);
            assert!(!m.tracks(2));
            assert!(m.sessions.contains_key(&1) && m.pending.contains_key(&1));
        }
    }
}
