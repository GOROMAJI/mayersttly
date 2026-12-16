//! Window-local assignments. No CEF handles or references to views.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

macro_rules! assets {
    ($name:ident, $($id:ident => $stem:literal),+) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum $name { $($id),+ }
        impl $name {
            pub fn stem(self) -> &'static str { match self { $(Self::$id => $stem),+ } }
            #[cfg(test)]
            const ALL: &'static [Self] = &[$(Self::$id),+];
        }
    };
}
assets!(IconId, Back=>"back", Bookmark=>"bookmark", Close=>"close", Data=>"data",
 Download=>"download", Forward=>"forward", History=>"history", Home=>"home", Info=>"info",
 Key=>"key", Menu=>"menu", Palette=>"palette", Plus=>"plus", Refresh=>"refresh",
 Search=>"search", Settings=>"settings", Shield=>"shield", Star=>"star", Tab=>"tab");
assets!(IconTone, Light=>"light", Dark=>"dark", Accent=>"accent", Muted=>"muted");

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct IconKey {
    pub icon: IconId,
    pub tone: IconTone,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Slot {
    Toolbar(usize),
    TabClose(u64),
    Nav(usize),
    Setting(usize),
    Header(usize),
    Row(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AppliedIcon {
    // Native Views chooses between these bindings at event time.
    pub normal: IconKey,
    pub hovered: IconKey,
    pub pressed: IconKey,
    pub disabled_image: IconKey,
    pub disabled: bool,
    pub generation: u64,
}
impl AppliedIcon {
    pub fn new(icon: IconId, light: bool, selected: bool, disabled: bool, generation: u64) -> Self {
        use IconTone::*;
        let key = |tone| IconKey { icon, tone };
        Self {
            normal: key(if selected {
                Accent
            } else if light {
                Light
            } else {
                Dark
            }),
            hovered: key(Accent),
            pressed: key(Accent),
            disabled_image: key(Muted),
            disabled,
            generation,
        }
    }
    pub fn needs_apply(self, desired: Self) -> bool {
        self != desired
    }
}

#[derive(Default)]
pub struct IconCache {
    pub theme_generation: Cell<u64>,
    applied: RefCell<HashMap<Slot, AppliedIcon>>,
}
impl IconCache {
    pub fn bump_theme(&self) {
        self.theme_generation
            .set(self.theme_generation.get().wrapping_add(1));
    }
    pub fn get(&self, slot: Slot) -> Option<AppliedIcon> {
        self.applied.borrow().get(&slot).copied()
    }
    pub fn commit(&self, slot: Slot, value: AppliedIcon) {
        self.applied.borrow_mut().insert(slot, value);
    }
    pub fn forget(&self, slot: Slot) {
        self.applied.borrow_mut().remove(&slot);
    }
    pub fn forget_group(&self, matches: impl Fn(Slot) -> bool) {
        self.applied.borrow_mut().retain(|slot, _| !matches(*slot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use IconId::*;
    use Slot::*;
    fn base() -> AppliedIcon {
        AppliedIcon::new(Refresh, false, false, false, 0)
    }
    #[test]
    fn all_keys() {
        let mut keys = std::collections::HashSet::new();
        for &icon in IconId::ALL {
            for &tone in IconTone::ALL {
                assert!(keys.insert(IconKey { icon, tone }));
                assert!(keys.contains(&IconKey { icon, tone }));
                assert!(!icon.stem().is_empty() && !tone.stem().is_empty());
            }
        }
        assert_eq!(keys.len(), 76);
    }
    #[test]
    fn hundred_updates() {
        let c = IconCache::default();
        let mut skipped = 0;
        for _ in 0..100 {
            if c.get(Toolbar(2))
                .is_some_and(|old| !old.needs_apply(base()))
            {
                skipped += 1;
            } else {
                c.commit(Toolbar(2), base());
            }
        }
        assert_eq!(skipped, 99);
    }
    #[test]
    fn isolated_changes() {
        let c = IconCache::default();
        let a = base();
        let alt = a.disabled_image;
        for b in [
            AppliedIcon { normal: alt, ..a },
            AppliedIcon { hovered: alt, ..a },
            AppliedIcon { pressed: alt, ..a },
            AppliedIcon {
                disabled_image: a.normal,
                ..a
            },
            AppliedIcon {
                disabled: true,
                ..a
            },
            AppliedIcon { generation: 1, ..a },
            AppliedIcon::new(Close, false, false, false, 0),
        ] {
            c.commit(Toolbar(1), a);
            c.commit(Toolbar(2), a);
            assert!(c.get(Toolbar(1)).unwrap().needs_apply(b));
            c.commit(Toolbar(1), b);
            assert!(!c.get(Toolbar(2)).unwrap().needs_apply(a));
            assert!(b.needs_apply(a));
        }
    }
    #[test]
    fn three_flips() {
        let c = IconCache::default();
        for slot in [Nav(0), TabClose(1)] {
            c.commit(slot, base());
        }
        for light in [true, false, true] {
            c.bump_theme();
            for slot in [Nav(0), TabClose(1)] {
                let b = AppliedIcon::new(
                    Refresh,
                    light,
                    slot == Nav(0),
                    false,
                    c.theme_generation.get(),
                );
                assert!(c.get(slot).unwrap().needs_apply(b));
                c.commit(slot, b);
                assert!(!c.get(slot).unwrap().needs_apply(b));
            }
        }
        assert_eq!(c.theme_generation.get(), 3);
    }
    #[test]
    fn replacement() {
        let c = IconCache::default();
        for slot in [TabClose(2), Setting(2), Row(2), Header(2)] {
            c.commit(slot, base());
        }
        c.forget(TabClose(2));
        c.forget_group(|s| matches!(s, Row(_) | Header(_)));
        assert_eq!(c.applied.borrow().len(), 1);
        assert_eq!(c.get(Setting(2)), Some(base()));
    }
}
