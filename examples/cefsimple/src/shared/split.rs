use super::*;
fn live(d: &Shell) -> Vec<u64> {
    if d.manual_fullscreen || d.page_fullscreen.is_some() {
        return vec![];
    }
    d.tabs
        .iter()
        .filter(|t| {
            t.data.group_id == d.groups.active
                && t.view.is_some()
                && manual_discard::selectable(t.lifecycle)
                && t.data.url != design::SETTINGS_URL
        })
        .map(|t| t.id)
        .collect()
}
pub(super) fn validate(s: &State) {
    let expired = {
        let d = s.borrow();
        d.split.is_some_and(|p| {
            let ids = live(&d);
            !p.contains(&d.active) || !p.iter().all(|i| ids.contains(i))
        })
    };
    if expired {
        apply(s, None)
    }
}
pub(super) fn toggle(s: &State) {
    if s.borrow().split.is_some() {
        apply(s, None);
        return;
    }
    let pair = {
        let d = s.borrow();
        wave_data::pair(d.active, d.last_tab, &live(&d))
    };
    if pair.is_none() {
        wave::notify(
            s,
            "Откройте две страницы в одной группе и выйдите из полноэкранного режима.",
        );
        return;
    }
    apply(s, pair);
    diagnostics::hit::split_view_count();
}
fn apply(s: &State, pair: Option<[u64; 2]>) {
    let (panel, active, views) = {
        let mut d = s.borrow_mut();
        let Some(panel) = d.content.clone() else {
            return;
        };
        d.split = pair;
        (
            panel,
            d.active,
            d.tabs
                .iter()
                .filter_map(|t| Some((t.id, t.view.clone()?)))
                .collect::<Vec<_>>(),
        )
    };
    let layout = if pair.is_some() {
        panel.set_to_box_layout(Some(&box_settings(true)))
    } else {
        panel.set_to_fill_layout();
        None
    };
    for (id, b) in views {
        let mut v = View::from(&b);
        let show = id == active || pair.is_some_and(|p| p.contains(&id));
        visible(&v, show);
        if show && let Some(l) = &layout {
            l.set_flex_for_view(Some(&mut v), 1);
        }
    }
    panel.layout();
}
type Link = Weak<RefCell<Shell>>;
wrap_task! {struct Select{link:Link,id:u64}impl Task{fn execute(&self){
 if let Some(s)=self.link.upgrade(){
 let ok={let d=s.borrow();!d.closing&&d.active!=self.id&&d.split.is_some_and(|p|p.contains(&self.id))&&d.tabs.iter().any(|t|t.id==self.id&&t.view.as_ref().is_some_and(|v|v.has_focus()!=0))};
 if ok{activate(&s,self.id)}
 }
}}}
pub(super) fn focus(s: &State, v: Option<&mut View>) {
    let Ok(d) = s.try_borrow() else { return };
    let Some(pair) = d.split else { return };
    let Some(b) = v
        .and_then(|v| v.as_browser_view())
        .and_then(|v| v.browser())
    else {
        return;
    };
    if let Some(&id) = d.site.browsers.get(&b.identifier())
        && id != d.active
        && pair.contains(&id)
    {
        let mut task = Select::new(Shared::downgrade(s), id);
        post_task(ThreadId::UI, Some(&mut task));
    }
}
