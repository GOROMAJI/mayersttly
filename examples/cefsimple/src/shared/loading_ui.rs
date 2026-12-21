use super::*;
#[derive(Default)]
pub(super) struct Progress {
    pub loads: loading_model::Loads,
    overlay: Option<(OverlayController, Panel)>,
    start: Option<Instant>,
    posted: bool,
    spinner: usize,
}
wrap_task! {struct Tick{state:Weak<RefCell<Shell>>}impl Task{fn execute(&self){
 if let Some(s)=self.state.upgrade(){s.borrow_mut().progress.posted=false;sync(&s);}
}}}
pub(super) fn change(s: &State, id: u64, loading: bool) {
    let mut d = s.borrow_mut();
    if d.closing || !d.tabs.iter().any(|t| t.id == id) || !d.progress.loads.change(id, loading) {
        return;
    }
    let active = d.active == id;
    drop(d);
    invalidate(s, |u| {
        u.mark_tab_changed(id);
        if active {
            u.navigation = true;
        }
    });
}
pub(super) fn cancel(s: &State, id: u64) {
    let mut d = s.borrow_mut();
    d.progress.loads.abort(id);
    let changed = d.progress.loads.change(id, false);
    let active = d.active == id;
    drop(d);
    if changed {
        invalidate(s, |u| {
            u.mark_tab_changed(id);
            if active {
                u.navigation = true;
            }
        })
    }
}
pub(super) fn sync(s: &State) {
    let (window, address, overlay, visible, color) = {
        let d = s.borrow();
        (
            d.window.clone(),
            d.address.clone(),
            d.progress.overlay.clone(),
            !d.closing
                && !d.manual_fullscreen
                && d.page_fullscreen.is_none()
                && d.progress.loads.visible(d.active),
            d.appearance.theme.colors().3,
        )
    };
    let (Some(w), Some(a)) = (window, address) else {
        return;
    };
    if !visible {
        s.borrow_mut().progress.start = None;
        if let Some((o, _)) = overlay {
            if o.is_valid() != 0 {
                o.set_visible(0)
            }
        }
        return;
    }
    let (o, p) = if let Some(pair) = overlay {
        pair
    } else {
        let mut bar = Bar::new(3);
        let Some(p) = panel_create(Some(&mut bar)) else {
            return;
        };
        let Some(o) = w.add_overlay_view(Some(&mut View::from(&p)), DockingMode::CUSTOM, 0) else {
            return;
        };
        s.borrow_mut().progress.overlay = Some((o.clone(), p.clone()));
        (o, p)
    };
    if o.is_valid() == 0 {
        return;
    }
    let ms = s
        .borrow_mut()
        .progress
        .start
        .get_or_insert_with(Instant::now)
        .elapsed()
        .as_millis();
    let b = a.bounds();
    // Textfield is a direct child of the navigation bar. The generated
    // conversion binding copies Point and discards the CEF output.
    let Some(bar) = s.borrow().bars.get(1).cloned() else {
        return;
    };
    let pt = bar.bounds();
    let frame = ((ms / 150) % 4) as usize;
    let spin = {
        let mut d = s.borrow_mut();
        if frame != d.progress.spinner {
            d.progress.spinner = frame;
            d.tabs
                .iter()
                .find(|t| t.id == d.active)
                .map(|t| t.button.clone())
        } else {
            None
        }
    };
    if let Some(b) = spin {
        let text = CefString::from(&b.text()).to_string();
        if text.starts_with(['⟳', '◐', '◓', '◑', '◒']) {
            let mut chars = text.chars();
            chars.next();
            label_text(
                &b,
                &format!("{}{}", ['◐', '◓', '◑', '◒'][frame], chars.as_str()),
            );
        }
    }
    if b.width > 2 && a.is_drawn() != 0 {
        let (x, width) = loading_model::segment(b.width, ms);
        if p.background_color() != color {
            p.set_background_color(color)
        }
        o.set_bounds(Some(&Rect {
            x: pt.x + b.x + x,
            y: pt.y + b.y + b.height,
            width,
            height: 3,
        }));
        o.set_visible(1);
    } else {
        o.set_visible(0)
    }
    if !s.borrow().progress.posted {
        let mut t = Tick::new(Shared::downgrade(s));
        let ok = post_delayed_task(ThreadId::UI, Some(&mut t), 33);
        s.borrow_mut().progress.posted = ok != 0;
    }
}
