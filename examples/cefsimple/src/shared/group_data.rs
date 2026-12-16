use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub(super) const OPEN: i32 = 7300;
pub(super) const MOVE: i32 = 7301;
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct SavedTab {
    #[serde(default)]
    pub pinned: bool,
    pub url: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub(super) struct TabGroup {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub order: u32,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Session {
    pub version: u32,
    pub engine: String,
    pub active: usize,
    pub tabs: Vec<SavedTab>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<TabGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_group: Option<String>,
}
pub(super) type Key = Option<String>;
#[derive(Default)]
pub(super) struct Book {
    pub groups: Vec<TabGroup>,
    pub active: Key,
    pub last: BTreeMap<Key, u64>,
    pub pending: BTreeSet<u64>,
}
impl Book {
    pub fn restore(
        mut groups: Vec<TabGroup>,
        tabs: &mut [SavedTab],
        selected: usize,
        requested: Key,
    ) -> (Self, usize) {
        let mut ids = BTreeSet::new();
        groups.retain(|g| !g.id.trim().is_empty() && g.id != "default" && ids.insert(g.id.clone()));
        groups.sort_by_key(|g| g.order);
        for t in tabs.iter_mut() {
            if t.group_id.as_ref().is_some_and(|id| !ids.contains(id)) {
                t.group_id = None
            }
        }
        let mut index = if selected < tabs.len() { selected } else { 0 };
        if requested.is_some() && tabs.get(index).is_none_or(|t| t.group_id != requested) {
            if let Some(i) = tabs.iter().position(|t| t.group_id == requested) {
                index = i
            }
        }
        let active = tabs.get(index).and_then(|t| t.group_id.clone());
        (
            Self {
                groups,
                active,
                ..Default::default()
            },
            index,
        )
    }
    pub fn exists(&self, key: &Key) -> bool {
        key.as_ref()
            .is_none_or(|k| self.groups.iter().any(|g| &g.id == k))
    }
    fn validate(&self, name: &str, except: Option<&str>) -> Result<String, &'static str> {
        let n = name.trim();
        if n.is_empty() || n.chars().count() > 48 || n.chars().any(char::is_control) {
            return Err("Введите название от 1 до 48 знаков");
        }
        if n.eq_ignore_ascii_case("Default")
            || self
                .groups
                .iter()
                .any(|g| Some(g.id.as_str()) != except && g.name.to_lowercase() == n.to_lowercase())
        {
            return Err("Такое название уже есть");
        }
        Ok(n.into())
    }
    pub fn create(&mut self, name: &str) -> Result<String, &'static str> {
        let name = self.validate(name, None)?;
        let mut n = self.groups.len() + 1;
        while self.groups.iter().any(|g| g.id == format!("group-{n}")) {
            n += 1;
        }
        let id = format!("group-{n}");
        let order = self.groups.last().map_or(1, |g| g.order.saturating_add(1));
        self.groups.push(TabGroup {
            id: id.clone(),
            name,
            order,
        });
        Ok(id)
    }
    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), &'static str> {
        let name = self.validate(name, Some(id))?;
        let g = self
            .groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or("Группа не найдена")?;
        g.name = name;
        Ok(())
    }
    pub fn remove<'a>(&mut self, id: &str, tabs: impl Iterator<Item = &'a mut SavedTab>) -> bool {
        let Some(i) = self.groups.iter().position(|g| g.id == id) else {
            return false;
        };
        self.groups.remove(i);
        for t in tabs {
            if t.group_id.as_deref() == Some(id) {
                t.group_id = None
            }
        }
        if self.active.as_deref() == Some(id) {
            self.active = None
        }
        self.last.remove(&Some(id.into()));
        true
    }
    pub fn assign(&mut self, tab: &mut SavedTab, id: u64, key: Key, active: bool) -> bool {
        if !self.exists(&key) || tab.group_id == key {
            return false;
        }
        self.last.retain(|_, v| *v != id);
        tab.group_id = key.clone();
        if active {
            self.remember(key, id);
        }
        true
    }
    pub fn remember(&mut self, key: Key, id: u64) -> bool {
        self.last.insert(key.clone(), id);
        let changed = self.active != key;
        self.active = key;
        changed
    }
    pub fn target(&self, key: &Key, ids: impl Iterator<Item = u64>) -> Option<u64> {
        let mut ids = ids;
        let first = ids.next()?;
        self.last
            .get(key)
            .copied()
            .filter(|&id| id == first || ids.any(|x| x == id))
            .or(Some(first))
    }
}
pub(super) fn counts(states: impl Iterator<Item = super::TabLifecycle>) -> (usize, usize, usize) {
    use super::TabLifecycle::*;
    states.fold((0, 0, 0), |(n, l, s), state| {
        (
            n + 1,
            l + usize::from(matches!(state, Active | Background)),
            s + usize::from(matches!(state, Dormant | Discarded)),
        )
    })
}

pub(super) fn home_tab(group_id: Key, url: String) -> SavedTab {
    SavedTab {
        group_id,
        pinned: false,
        url,
        title: "Новая вкладка".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{RecentTabs, TabLifecycle::*, discard_guard, manual_discard};
    use super::*;
    use serde_json::{from_slice, to_vec_pretty as encode};
    fn tab(group_id: Key) -> SavedTab {
        SavedTab {
            group_id,
            url: "https://a.test/".into(),
            pinned: false,
            title: "A".into(),
        }
    }
    fn session() -> Session {
        Session {
            version: 1,
            engine: "google".into(),
            active: 0,
            tabs: vec![tab(None)],
            groups: vec![],
            active_group: None,
        }
    }
    #[test]
    fn implicit() {
        assert!(
            serde_json::to_value(tab(None))
                .unwrap()
                .get("group_id")
                .is_none()
        )
    }
    #[test]
    fn explicit() {
        assert_eq!(
            serde_json::to_value(tab(Some("work".into()))).unwrap()["group_id"],
            "work"
        )
    }
    #[test]
    fn empty() {
        let v = serde_json::to_value(session()).unwrap();
        assert!(v.get("groups").is_none() && v.get("active_group").is_none())
    }
    #[test]
    fn two_groups() {
        let mut b = Book::default();
        let id = b.create("Работа").unwrap();
        b.create("Дом").unwrap();
        let mut s = session();
        s.groups = b.groups;
        s.active_group = Some(id.clone());
        s.tabs[0].group_id = Some(id);
        let data = encode(&s).unwrap();
        let restored: Session = from_slice(&data).unwrap();
        assert_eq!(restored.groups.len(), 2);
        assert_eq!(encode(&restored).unwrap(), data);
    }
    #[test]
    fn legacy() {
        let s:Session=from_slice(br#"{"version":1,"engine":"google","active":0,"tabs":[{"title":"Test","url":"https://a.test/"}]}"#).unwrap();
        assert!(
            s.tabs[0].group_id.is_none()
                && !s.tabs[0].pinned
                && s.groups.is_empty()
                && s.active_group.is_none()
        )
    }
    #[test]
    fn create() {
        let mut b = Book::default();
        b.create("A").unwrap();
        assert_eq!(b.groups.len(), 1);
        assert!(b.create(" a ").is_err() && b.create("Default").is_err())
    }
    #[test]
    fn rename() {
        let mut b = Book::default();
        let id = b.create("A").unwrap();
        b.rename(&id, "B").unwrap();
        assert_eq!(b.groups[0].name, "B");
        assert_eq!(b.groups[0].id, id)
    }
    #[test]
    fn delete() {
        let mut b = Book::default();
        let id = b.create("A").unwrap();
        b.remember(Some(id.clone()), 1);
        let mut tabs = [tab(Some(id.clone())), tab(None)];
        assert!(b.remove(&id, tabs.iter_mut()));
        assert!(
            b.groups.is_empty() && b.active.is_none() && tabs.iter().all(|t| t.group_id.is_none())
        )
    }
    #[test]
    fn move_in() {
        let mut b = Book::default();
        let k = Some(b.create("A").unwrap());
        let mut t = tab(None);
        assert!(b.assign(&mut t, 2, k.clone(), false));
        assert_eq!(t.group_id, k);
        assert_eq!(b.active, None)
    }
    #[test]
    fn move_out() {
        let mut b = Book::default();
        let k = Some(b.create("A").unwrap());
        let mut t = tab(k.clone());
        b.remember(k, 1);
        assert!(b.assign(&mut t, 1, None, true));
        assert_eq!(t.group_id, None);
        assert_eq!(b.active, None)
    }
    #[test]
    fn selected() {
        let mut b = Book::default();
        let k = Some(b.create("A").unwrap());
        b.remember(k.clone(), 3);
        b.remember(None, 1);
        assert_eq!(b.target(&k, [2, 3].into_iter()), Some(3));
        assert_eq!(b.target(&k, [2].into_iter()), Some(2))
    }
    #[test]
    fn home() {
        let k = Some("work".into());
        let t = home_tab(k.clone(), "velocity:newtab".into());
        assert_eq!(t.group_id, k);
        assert_eq!(t.url, "velocity:newtab");
        assert!(!t.pinned)
    }
    #[test]
    fn orphan() {
        let mut tabs = [tab(Some("missing".into())), tab(Some("default".into()))];
        let (b, i) = Book::restore(vec![], &mut tabs, 99, None);
        assert_eq!(i, 0);
        assert!(b.active.is_none() && tabs.iter().all(|t| t.group_id.is_none()))
    }
    #[test]
    fn restore() {
        let mut b = Book::default();
        let k = Some(b.create("A").unwrap());
        let mut tabs = [tab(None), tab(k.clone())];
        let (b, i) = Book::restore(b.groups, &mut tabs, 0, k.clone());
        assert_eq!(i, 1);
        assert_eq!(b.active, k)
    }
    #[test]
    fn loaded() {
        assert_eq!(
            counts([Active, Background, Discarded, Dormant, Discarding].into_iter()),
            (5, 2, 2)
        )
    }
    #[test]
    fn switch() {
        let mut b = Book::default();
        let k = Some(b.create("B").unwrap());
        b.remember(None, 1);
        let mut old = Active;
        let mut next = Discarded;
        let now = std::time::Instant::now();
        let mut last = now;
        assert!(manual_discard::activate(
            &mut next, true, false, &mut 1, &mut last, now
        ));
        old.deactivate();
        assert!(b.remember(k, 2));
        assert_eq!(next, Active);
        let eligible = old.discardable(true, 1, 2, false, &RecentTabs::new(0));
        assert!(manual_discard::check(old, eligible, false).is_ok());
        let mut cap = None;
        manual_discard::begin(&mut old, &mut None, &mut cap, 1, 1).unwrap();
        manual_discard::finish(&mut old, 1, &mut cap, &mut Some(())).unwrap();
        assert_eq!(old, Discarded)
    }
    #[test]
    fn protected() {
        use discard_guard::ProtectionReason::*;
        for reason in [MediaSession, UnsavedForms, ActiveDownload, WebRtcVideo] {
            assert!(discard_guard::authorize(&vec![(reason, reason.level())], false, &[]).is_err())
        }
    }
    #[test]
    fn recency() {
        let mut r = RecentTabs::new(3);
        r.touch(1);
        r.touch(2);
        assert!(!Background.discardable(true, 1, 2, false, &r));
        assert!(!Background.discardable(true, 3, 2, true, &r))
    }
}
