use super::*;
use power_state::{Event, Mode};
pub(super) fn send(frame: &Frame, mode: Mode) {
    if frame.is_main() == 0
        || !super::super::media_renderer::trusted(&CefString::from(&frame.url()).to_string())
    {
        return;
    }
    if let Some(mut msg) = process_message_create(Some(&CefString::from("mayer.player.probe"))) {
        if let Some(a) = msg.argument_list() {
            a.set_string(0, Some(&CefString::from(&frame.url())));
            a.set_string(1, Some(&CefString::from(mode.message())));
            a.set_int(2, 0);
            frame.send_process_message(ProcessId::RENDERER, Some(&mut msg));
        }
    }
}
pub(super) fn setting(s: &State) {
    {
        let mut d = s.borrow_mut();
        if d.private || d.closing {
            return;
        }
        let mut cfg = d.profile_settings;
        cfg.auto_eco_on_battery = !cfg.auto_eco_on_battery;
        if let Err(e) = cfg.save(&d.profile) {
            d.error = Some(format!("Не удалось сохранить profiles.json: {e}"));
            return;
        }
        d.profile_settings = cfg;
    }
    update(s, Event::Setting);
    invalidate(s, |u| u.theme = true);
}
pub(super) fn update(s: &State, event: Event) {
    let (mode, ids, views) = {
        let mut d = s.borrow_mut();
        if d.closing || d.window.is_none() {
            return;
        }
        let auto = d.profile_settings.auto_eco_on_battery;
        let old = d.energy.mode;
        let changed = d.energy.update(event, auto);
        let mode = d.energy.mode;
        if !d.private {
            let power = d.energy.power;
            diagnostics::power(power.source as u64, power.percent, auto);
        }
        if !changed {
            return;
        }
        let base = d.profile_settings.active;
        let next = if old == Mode::Game || mode == Mode::Game {
            let restored = d.game_mode.switch(mode == Mode::Game, base).unwrap_or(base);
            if mode.eco() {
                mode.profile(base)
            } else {
                restored
            }
        } else {
            mode.profile(base)
        };
        if old.eco() {
            diagnostics::eco_switch(false, false)
        }
        if mode.eco() {
            diagnostics::eco_switch(true, mode == Mode::Automatic);
            resource_panel::cancel_profile_for_eco(&mut d);
        }
        let Shell {
            resources,
            governor,
            ..
        } = &mut *d;
        next.install(resources, governor);
        d.resource_profile = next;
        if !d.private {
            diagnostics::profile_active(next as u64);
        }
        report_budget(&d);
        let ids = d
            .tabs
            .iter()
            .filter(|t| {
                mode != Mode::Normal
                    && lifecycle_eligible(t, d.active, &d.governor.recent_tabs)
                    && !t.data.url.is_empty()
                    && t.close_reason.is_none()
            })
            .map(|t| t.id)
            .collect::<Vec<_>>();
        let views = d
            .tabs
            .iter()
            .filter_map(|t| t.view.clone())
            .collect::<Vec<_>>();
        (mode, ids, views)
    };
    for id in ids {
        let ready = {
            let mut d = s.borrow_mut();
            if d.closing || d.energy.mode != mode {
                break;
            }
            let check = can_discard(&d, id, false, None).map(|_| ());
            if mode == Mode::Game {
                d.game_mode.prepare(id, check)
            } else {
                check.is_ok()
            }
        };
        if ready {
            let result = request_discard(s, id, false);
            if mode == Mode::Game {
                s.borrow_mut().game_mode.result(id, result);
            }
        }
    }
    for v in views {
        if let Some(f) = v.browser().and_then(|b| b.main_frame()) {
            send(&f, mode)
        }
    }
    resource_panel::refresh(s);
}
