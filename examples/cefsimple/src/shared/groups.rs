use super::*;
use group_data::Key;
pub(super) fn sleep(s: &State, key: Key) {
    diagnostics::hit::tab_group_switch_count();
    let ids = {
        let d = s.borrow();
        d.tabs
            .iter()
            .filter(|t| t.data.group_id == key && t.lifecycle == TabLifecycle::Background)
            .map(|t| t.id)
            .collect::<Vec<_>>()
    };
    for id in ids {
        let eligible = {
            let d = s.borrow();
            d.groups.active != key
                && d.tabs.iter().any(|t| t.id == id && t.data.group_id == key)
                && can_discard(&d, id, false, None).is_ok()
        };
        if !eligible {
            continue;
        }
        s.borrow_mut().groups.pending.insert(id);
        if request_discard(s, id, false).is_err() {
            s.borrow_mut().groups.pending.remove(&id);
        }
    }
}
pub(super) fn completed(s: &State, id: u64) {
    let mut d = s.borrow_mut();
    if d.groups.pending.remove(&id)
        && d.tabs
            .iter()
            .any(|t| t.id == id && t.lifecycle == TabLifecycle::Discarded)
    {
        diagnostics::hit::tab_group_discarded_on_switch_count();
    }
}
pub(super) fn switch(s: &State, key: Key) {
    let (target, home) = {
        let d = s.borrow();
        if d.closing || !d.groups.exists(&key) || d.groups.active == key {
            return;
        }
        let members = || d.tabs.iter().filter(|t| t.data.group_id == key);
        let target = d.groups.target(
            &key,
            members()
                .filter(|t| manual_discard::selectable(t.lifecycle))
                .map(|t| t.id),
        );
        if target.is_none() && members().next().is_some() {
            return;
        }
        (target, d.home.clone())
    };
    if let Some(id) = target {
        activate(s, id)
    } else {
        new_tab_in(s, group_data::home_tab(key, home), true)
    }
}
pub(super) fn transfer(s: &State, id: u64, key: Key) {
    let (previous, active) = {
        let mut d = s.borrow_mut();
        if d.closing {
            return;
        }
        let Shell {
            tabs,
            active,
            groups,
            ..
        } = &mut *d;
        let Some(t) = tabs
            .iter_mut()
            .find(|t| t.id == id && manual_discard::selectable(t.lifecycle))
        else {
            return;
        };
        let previous = groups.active.clone();
        if !groups.assign(&mut t.data, id, key, *active == id) {
            return;
        }
        (previous, *active == id)
    };
    invalidate(s, |u| u.layout = true);
    dirty(s);
    if active {
        sleep(s, previous)
    }
}
pub(super) fn delete(s: &State, id: &str) {
    {
        let mut d = s.borrow_mut();
        let Shell {
            groups,
            tabs,
            closed,
            ..
        } = &mut *d;
        if !groups.remove(
            id,
            tabs.iter_mut()
                .map(|t| &mut t.data)
                .chain(closed.iter_mut()),
        ) {
            return;
        }
    }
    diagnostics::hit::tab_group_delete_count();
    invalidate(s, |u| u.layout = true);
    dirty(s);
}
