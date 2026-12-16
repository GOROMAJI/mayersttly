//! Window-local CEF Views dock. All callbacks run on the UI thread.
use super::super::resource_monitor::MemoryPressure;
use super::resource_panel_data as data;
use super::*;
use std::cell::Cell;

#[derive(Clone)]
struct Row {
    bar: Panel,
    title: LabelButton,
    memory: LabelButton,
    action: LabelButton,
    id: Shared<Cell<u64>>,
}
#[derive(Clone)]
pub(super) struct Dock {
    pub panel: Panel,
    body: Panel,
    height: Shared<Cell<i32>>,
    labels: Shared<Vec<LabelButton>>,
    rows: Shared<Vec<Row>>,
    budget: Textfield,
    budget_title: LabelButton,
    budget_apply: LabelButton,
    budget_status: LabelButton,
    release: LabelButton,
    eco: LabelButton,
    game: LabelButton,
    profiles: LabelButton,
    dashboard: ScrollView,
    picker: ScrollView,
    choices: Shared<Vec<LabelButton>>,
    draft: Option<Profile>,
    message: Option<String>,
    close: LabelButton,
    pending: Vec<u64>,
    done: usize,
    protected: usize,
    failed: usize,
    batch: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Event {
    time: u64,
    pressure: MemoryPressure,
    accepted: u32,
    skipped: bool,
    refused: u32,
    preload: bool,
}
impl Event {
    fn text(self) -> String {
        let action = if self.skipped {
            "пауза 15 с".into()
        } else if self.accepted > 0 {
            format!("принято: {}", self.accepted)
        } else if self.refused > 0 {
            format!("отказов: {}", self.refused)
        } else if self.preload {
            "StopPreload · план".into()
        } else {
            "очистка кеша · план".into()
        };
        format!(
            "{}   {:?}   ·   {action}",
            data::clock(self.time),
            self.pressure
        )
    }
}

pub(super) fn sampled(s: &State) {
    {
        let mut d = s.borrow_mut();
        let r = d.auto_discard_report;
        let actions = &d.governor.actions_planned;
        if !actions.is_empty() {
            let event = Event {
                time: d.resources.latest().map_or(0, |x| x.timestamp_ms),
                pressure: d.resources.latest_pressure(),
                accepted: r.completed,
                skipped: r.skipped_rate_limit,
                refused: r.attempted.saturating_sub(r.completed),
                preload: actions.contains(&GovernorAction::StopPreload),
            };
            d.resource_events.rotate_right(1);
            d.resource_events[0] = Some(event);
        }
    }
    refresh(s);
}

wrap_panel_delegate! {struct DockSize{} impl ViewDelegate{
    fn preferred_size(&self,_view:Option<&mut View>)->Size{Size{width:410,height:560}}
    fn minimum_size(&self,_view:Option<&mut View>)->Size{Size{width:410,height:1}}
    fn maximum_size(&self,_view:Option<&mut View>)->Size{Size{width:410,height:0}}
}impl PanelDelegate{}}
wrap_panel_delegate! {struct ListSize{height:Shared<Cell<i32>>} impl ViewDelegate{
    fn preferred_size(&self,_view:Option<&mut View>)->Size{Size{width:364,height:self.height.get()}}
}impl PanelDelegate{}}

// Capture the stable ID now, not a row number after a deferred reorder.
wrap_task! {struct ReleaseOne{state:Weak<RefCell<Shell>>,id:u64}impl Task{fn execute(&self){
    if let Some(s)=self.state.upgrade(){
        if s.borrow().resource_panel.is_some(){discard_dialog::request(&s,self.id);refresh(&s);}
    }
}}}
wrap_button_delegate! {struct RowAction{state:Weak<RefCell<Shell>>,id:Shared<Cell<u64>>}
impl ViewDelegate{fn preferred_size(&self,_view:Option<&mut View>)->Size{Size{width:109,height:30}}}
impl ButtonDelegate{fn on_button_pressed(&self,_view:Option<&mut Button>){
    let mut task=ReleaseOne::new(self.state.clone(),self.id.get());
    post_task(ThreadId::UI,Some(&mut task));
}}}

fn add(bar: &Panel, b: &LabelButton, flex: bool) {
    bar.add_child_view(Some(&mut View::from(b)));
    if flex {
        if let Some(l) = bar.get_layout().and_then(|l| l.as_box_layout()) {
            l.set_flex_for_view(Some(&mut View::from(b)), 1);
        }
    }
}
fn button(s: &State, bar: &Panel, c: i32, text: &str, flex: bool) -> LabelButton {
    let mut delegate = Control::new(s.clone(), c);
    let b = label_button_create(Some(&mut delegate), Some(&CefString::from(text))).unwrap();
    if c == 0 {
        b.set_enabled(0);
        b.set_horizontal_alignment(HorizontalAlignment::LEFT);
    }
    add(bar, &b, flex);
    b
}
fn line(host: &Panel, h: i32) -> Panel {
    let bar = make_bar(h);
    host.add_child_view(Some(&mut View::from(&bar)));
    bar
}

pub(super) fn show(s: &State) {
    if s.borrow().resource_panel.is_some() {
        close(s);
        return;
    }
    if s.borrow().library.panel.is_some() {
        library::close(s)
    }
    let Some(host) = s.borrow().workspace.clone() else {
        return;
    };
    let mut delegate = DockSize::new();
    let panel = panel_create(Some(&mut delegate)).unwrap();
    let mut settings = box_settings(false);
    settings.inside_border_insets = Insets {
        top: 8,
        left: 9,
        bottom: 8,
        right: 9,
    };
    let root = panel.set_to_box_layout(Some(&settings)).unwrap();
    let head = line(&panel, 46);
    let mut labels = vec![button(s, &head, 0, "MayerSttly · Ресурсы", true)];
    let close = button(s, &head, 7101, "×", false);
    close.set_maximum_size(Some(&Size {
        width: 34,
        height: 32,
    }));
    close.set_accessible_name(Some(&CefString::from("Закрыть ресурсы")));
    let editor = line(&panel, 46);
    let budget_title = button(s, &editor, 0, "Лимит, МБ", false);
    budget_title.set_minimum_size(Some(&Size { width: 90, height: 30 }));
    let budget = textfield_create(None).unwrap();
    budget.set_accessible_name(Some(&CefString::from("Бюджет памяти в МБ, 0 выключает лимит")));
    let mb = s.borrow().profile_settings.memory_budget_mb.mb();
    budget.set_text(Some(&CefString::from(mb.to_string().as_str())));
    editor.add_child_view(Some(&mut View::from(&budget)));
    if let Some(layout) = editor.get_layout().and_then(|l| l.as_box_layout()) {
        layout.set_flex_for_view(Some(&mut View::from(&budget)), 1);
    }
    let budget_apply = button(s, &editor, memory_budget::APPLY, "Применить", false);
    budget_apply.set_minimum_size(Some(&Size { width: 106, height: 30 }));
    let budget_status = button(s, &line(&panel, 34), 0, "", true);
    let height = Shared::new(Cell::new(1));
    let mut size = ListSize::new(height.clone());
    let body = panel_create(Some(&mut size)).unwrap();
    body.set_to_box_layout(Some(&box_settings(false)));
    let summary = line(&body, 44);
    labels.push(button(s, &summary, 0, "", true));
    labels.push(button(s, &summary, 0, "", true));
    for _ in 0..7 {
        labels.push(button(s, &line(&body, 36), 0, "", true));
    }
    let mut rows = Vec::new();
    for _ in 0..32 {
        let bar = line(&body, 42);
        let title = button(s, &bar, 0, "", true);
        let memory = button(s, &bar, 0, "", false);
        memory.set_minimum_size(Some(&Size {
            width: 94,
            height: 30,
        }));
        let id = Shared::new(Cell::new(0));
        let mut handler = RowAction::new(Shared::downgrade(s), id.clone());
        let action = label_button_create(Some(&mut handler), None).unwrap();
        add(&bar, &action, false);
        rows.push(Row {
            bar,
            title,
            memory,
            action,
            id,
        });
    }
    let scroll = scroll_view_create(None).unwrap();
    scroll.set_content_view(Some(&mut View::from(&body)));
    panel.add_child_view(Some(&mut View::from(&scroll)));
    root.set_flex_for_view(Some(&mut View::from(&scroll)), 1);
    labels.push(button(s, &line(&panel, 38), 0, "", true));
    let mut list_size = ListSize::new(Shared::new(Cell::new(376)));
    let list = panel_create(Some(&mut list_size)).unwrap();
    list.set_to_box_layout(Some(&box_settings(false)));
    let mut choices = Vec::new();
    for (i, profile) in Profile::ALL.into_iter().enumerate() {
        let option = button(s, &line(&list, 38), 7104 + i as i32, profile.name(), true);
        option.set_tooltip_text(Some(&CefString::from(profile.description())));
        choices.push(option);
        choices.push(button(s, &line(&list, 26), 0, profile.description(), true));
        choices.push(button(s, &line(&list, 30), 0, &profile.details(), true));
    }
    let picker = scroll_view_create(None).unwrap();
    picker.set_content_view(Some(&mut View::from(&list)));
    picker.set_visible(0);
    panel.add_child_view(Some(&mut View::from(&picker)));
    root.set_flex_for_view(Some(&mut View::from(&picker)), 1);
    let game = button(s, &line(&panel, 38), 7110, "Game Mode OFF", true);
    let eco = button(s, &line(&panel, 38), power_state::TOGGLE, "Eco Mode OFF", true);
    let footer = line(&panel, 48);
    let release = button(s, &footer, 7102, "Освободить память", true);
    let profiles = button(s, &footer, 7103, "Профили ресурсов", true);
    s.borrow_mut().resource_panel = Some(Dock {
        panel: panel.clone(),
        body,
        height,
        labels: Shared::new(labels),
        rows: Shared::new(rows),
        budget,
        budget_title,
        budget_apply,
        budget_status,
        release,
        profiles,
        eco,
        game,
        dashboard: scroll,
        picker,
        choices: Shared::new(choices),
        draft: None,
        message: None,
        close,
        pending: vec![],
        done: 0,
        protected: 0,
        failed: 0,
        batch: false,
    });
    host.add_child_view(Some(&mut View::from(&panel)));
    diagnostics::hit::resource_panel_opened_count();
    refresh(s);
    layout(s);
}

pub(super) fn close(s: &State) {
    if s.borrow().resource_panel.is_none() {
        return;
    }
    let (host, dock) = {
        let mut d = s.borrow_mut();
        (d.workspace.clone(), d.resource_panel.take())
    };
    if let (Some(host), Some(dock)) = (host, dock) {
        host.remove_child_view(Some(&mut View::from(&dock.panel)));
        layout(s);
        focus_current(s);
    }
}

fn candidates(d: &Shell) -> data::Selection {
    let mut out = data::Selection::default();
    for t in &d.tabs {
        if t.lifecycle != TabLifecycle::Background {
            continue;
        }
        let eligible = lifecycle_eligible(t, d.active, &d.governor.recent_tabs)
            && !t.data.url.is_empty()
            && t.close_reason.is_none();
        out.consider(t.id, eligible, &protection::protections_for(d, t));
    }
    out
}

pub(super) fn focus_budget(s: &State) {
    if s.borrow().resource_panel.is_none() { show(s); }
    let field = s.borrow().resource_panel.as_ref().map(|p| p.budget.clone());
    if let Some(field) = field {
        field.request_focus();
        field.select_all(0);
    }
}
pub(super) fn apply_budget(s: &State) {
    let Some(field) = s.borrow().resource_panel.as_ref().map(|p| p.budget.clone()) else { return };
    let input = CefString::from(&field.text()).to_string();
    {
        let mut d = s.borrow_mut();
        if d.closing || d.resource_panel.is_none() { return; }
        let message = if let Some(budget) = memory_budget::Budget::parse(&input) {
            // The persisted B3 profile stays independent of temporary Game Mode.
            let mut cfg = d.profile_settings;
            cfg.memory_budget_mb = budget;
            if !d.private && cfg.save(&d.profile).is_err() {
                "Ошибка записи profiles.json".to_string()
            } else {
                if cfg != d.profile_settings { d.budget_exceeded = false; }
                d.profile_settings = cfg;
                d.resources.set_budget_policy(budget.policy());
                report_budget(&d);
                if d.private { "Применено только для этого окна".into() }
                else if budget.mb() == 0 { "Действуют пороги профиля".into() }
                else { format!("Применён бюджет {} МБ", budget.mb()) }
            }
        } else { "Введите целое число МБ, 0 = выключить".into() };
        d.resource_panel.as_mut().unwrap().message = Some(message);
    }
    refresh(s);
}

pub(super) fn cancel_profile_for_eco(d: &mut Shell) {
    if let Some(p) = d.resource_panel.as_mut() {
        if p.draft.take().is_some() { p.message = Some("Eco Mode · выбор профиля отменён".into()); }
    }
}
pub(super) fn choose(s: &State, cmd: i32) {
    {
        let mut d = s.borrow_mut();
        if d.game_mode.enabled || d.energy.mode.eco() {
            return;
        }
        let current = d.resource_profile;
        let Some(p) = d.resource_panel.as_mut() else {
            return;
        };
        p.message = None;
        match cmd {
            7103 => {
                p.draft = if p.draft.is_some() {
                    None
                } else {
                    Some(current)
                }
            }
            7104..=7107 if p.draft.is_some() => p.draft = Some(Profile::ALL[(cmd - 7104) as usize]),
            7108 => {
                let Some(next) = p.draft else { return };
                let mut cfg = d.profile_settings;
                cfg.active = next;
                if !d.private && cfg.save(&d.profile).is_err() {
                    d.resource_panel.as_mut().unwrap().message =
                        Some("Ошибка записи profiles.json".into());
                } else {
                    if !d.private {
                        diagnostics::profile_active(next as u64);
                        if current != next {
                            diagnostics::hit::resource_profile_change_count();
                        }
                    }
                    let Shell {
                        resources,
                        governor,
                        ..
                    } = &mut *d;
                    next.install(resources, governor);
                    d.resource_profile = next;
                    d.profile_settings = cfg;
                    report_budget(&d);
                    let p = d.resource_panel.as_mut().unwrap();
                    p.draft = None;
                    p.message = Some(format!("Применён профиль {}", next.name()));
                }
            }
            _ => return,
        }
    }
    refresh(s);
}

pub(super) fn release(s: &State) {
    if s.borrow()
        .resource_panel
        .as_ref()
        .is_some_and(|p| p.draft.is_some())
    {
        choose(s, 7108);
        return;
    }
    if let Some(p) = s.borrow_mut().resource_panel.as_mut() {
        p.message = None;
    }
    {
        let mut d = s.borrow_mut();
        if d.closing
            || d.resource_panel
                .as_ref()
                .is_none_or(|p| !p.pending.is_empty())
        {
            return;
        }
        let list = candidates(&d);
        let panel = d.resource_panel.as_mut().unwrap();
        panel.batch = true;
        panel.done = 0;
        panel.failed = 0;
        panel.protected = list.strong + list.blocking;
        panel.pending = list.ids;
    }
    diagnostics::hit::resource_panel_manual_release_count();
    let ids = s.borrow().resource_panel.as_ref().unwrap().pending.clone();
    for id in ids {
        let allowed = {
            let d = s.borrow();
            d.resource_panel.is_some()
                && !d.governor.recent_tabs.contains(id)
                && can_discard(&d, id, true, None).is_ok()
        };
        if allowed && request_discard(s, id, true).is_ok() {
            diagnostics::hit::resource_panel_manual_release_success();
        } else if let Some(panel) = s.borrow_mut().resource_panel.as_mut() {
            panel.pending.retain(|v| *v != id);
            panel.failed += 1;
        }
    }
    refresh(s);
}

pub(super) fn finished(s: &State, id: u64) {
    if let Some(p) = s.borrow_mut().resource_panel.as_mut() {
        if let Some(i) = p.pending.iter().position(|v| *v == id) {
            p.pending.swap_remove(i);
            p.done += 1;
        }
    }
}

fn text(b: &LabelButton, t: &str) {
    let v = CefString::from(t);
    b.set_text(Some(&v));
    b.set_accessible_name(Some(&v));
}

pub(super) fn refresh(s: &State) {
    use TabLifecycle::*;
    let (dock, prefs, lines, color, items, budget_info, exceeded) = {
        let d = s.borrow();
        let Some(p) = &d.resource_panel else { return };
        if d.closing || d.window.is_none() || d.manual_fullscreen || d.page_fullscreen.is_some() {
            return;
        }
        let sample = d.resources.latest();
        let valid = sample.filter(|x| !x.partial);
        let prefs = d.appearance.clone();
        let (badge, color) = if valid.is_some() {
            data::pressure(d.resources.latest_pressure(), prefs.light)
        } else {
            ("● н/д", design::colors(&prefs).1)
        };
        let (total, loaded, gone) = data::counts(d.tabs.iter().map(|t| t.lifecycle));
        let mem = valid
            .map(|x| data::bytes(x.total_private_bytes))
            .unwrap_or_else(|| "н/д".into());
        let selected = candidates(&d);
        let mut lines = vec![
            "MayerSttly · Ресурсы".to_string(),
            format!("Память   {mem}"),
            badge.into(),
            format!("Загружено  {loaded} / {total}     Выгружено  {gone}     CPU  н/д"),
            "Действия Governor   ·   UTC".into(),
        ];
        for (i, event) in d.resource_events.iter().enumerate() {
            lines.push(event.map(Event::text).unwrap_or_else(|| {
                if i == 0 {
                    "Действий пока нет".into()
                } else {
                    String::new()
                }
            }));
        }
        lines.push("Вкладки    ·    ≈ оценка памяти".into());
        lines.push(format!(
            "Доступно  {}     Защищено  {}",
            selected.ids.len(),
            selected.strong + selected.blocking
        ));
        lines.push(if p.batch {
            format!(
                "Выгружено {} · В работе {} · Защита {} · Отказ {}",
                p.done,
                p.pending.len(),
                p.protected,
                p.failed
            )
        } else if selected.ids.is_empty() {
            "Нет подходящих фоновых вкладок".into()
        } else {
            "Недавние и закреплённые будут пропущены".into()
        });
        let items = d
            .tabs
            .iter()
            .map(|t| {
                let (label, enabled) = match t.lifecycle {
                    Active => ("Активна", false),
                    Dormant => ("Не открыта", false),
                    Discarded => ("Выгружена", false),
                    Discarding => ("Выгрузка…", false),
                    NativeSettings => ("Настройки", false),
                    Closing | Detached => ("Закрытие", false),
                    Background => match can_discard(&d, t.id, true, None) {
                        Ok(_) => ("Выгрузить", true),
                        Err(DiscardError::NeedsConfirmation(_)) => ("Выгрузить…", true),
                        _ => ("Защищена", false),
                    },
                };
                let name = if t.data.title.is_empty() {
                    format!("Вкладка #{}", t.id)
                } else {
                    t.data.title.clone()
                };
                let mem = data::estimate(
                    t.lifecycle,
                    sample.and_then(|m| m.per_tab_estimate.get(&t.id).copied()),
                );
                let indicator = tabs::indicator(&d, t);
                let tip = indicator.tip(&name);
                let mem = if t.lifecycle == Discarded {
                    indicator.panel_age()
                } else { mem };
                (t.id, name, mem, label, enabled, tip)
            })
            .collect::<Vec<_>>();
        if p.draft.is_some() {
            lines[0] = format!("Профили ресурсов · {}", d.resource_profile.name());
            *lines.last_mut().unwrap() = if d.private {
                "Интервал 15 с · только для этого окна"
            } else {
                "Elevated / High / Critical · интервал 15 с"
            }
            .into();
        }
        if let Some(msg) = &p.message {
            *lines.last_mut().unwrap() = msg.clone();
        }
        let budget = d.profile_settings.memory_budget_mb;
        let exceeded = valid.is_some_and(|x| budget.exceeded(x.total_private_bytes));
        let info = budget.summary(valid.map(|x| x.total_private_bytes),
            valid.and_then(|x| x.per_tab_estimate.get(&d.active).copied()), selected.ids.len());
        if p.draft.is_some() && budget.mb() > 0 && p.message.is_none() {
            *lines.last_mut().unwrap() = "Пороги заменены бюджетом · интервал 15 с".into();
        }
        (p.clone(), prefs, lines, color, items, info, exceeded)
    };
    diagnostics::hit::resource_panel_refresh_count();
    let (bg, fg, _, accent) = design::colors(&prefs);
    dock.panel.set_background_color(bg);
    dock.body.set_background_color(bg);
    design::button(&dock.budget_title, &prefs, false);
    design::button(&dock.budget_apply, &prefs, true);
    design::button(&dock.budget_status, &prefs, false);
    let status_color = if exceeded {
        if prefs.light { 0xffaa2032 } else { 0xffff8890 }
    } else { fg };
    dock.budget_status.set_text_color(ButtonState::DISABLED, status_color);
    text(&dock.budget_status, &budget_info.0);
    let hint = CefString::from(budget_info.1.as_str());
    dock.budget_status.set_tooltip_text(Some(&hint));
    dock.budget_apply.set_tooltip_text(Some(&hint));
    for (i, (b, line)) in dock.labels.iter().zip(lines).enumerate() {
        design::button(b, &prefs, false);
        text(b, &line);
        if i == 2 {
            b.set_text_color(ButtonState::DISABLED, color);
        }
        if matches!(i, 0 | 1 | 4 | 8) {
            b.set_text_color(ButtonState::DISABLED, if i == 0 { accent } else { fg });
            b.set_font_list(Some(&CefString::from(if i == 0 {
                "Segoe UI Semibold, 18px"
            } else {
                "Segoe UI Semibold, 14px"
            })));
        }
    }
    let editing = dock.draft.is_some();
    let (on, label) = {
        let d = s.borrow();
        let g = &d.game_mode;
        (
            g.enabled,
            if g.enabled {
                format!(
                    "● Game Mode ON · Game · принято {} · защита {}",
                    g.accepted, g.protected
                )
            } else {
                "○ Game Mode OFF".to_string()
            },
        )
    };
    text(&dock.game, &label);
    design::button(&dock.game, &prefs, on);
    dock.game
        .set_enabled((!editing && dock.pending.is_empty()).into());
    let (eco, state, supply) = {
        let d = s.borrow();
        let mode = d.energy.mode;
        let state = match mode {
            power_state::Mode::Manual => "ON",
            power_state::Mode::Automatic => "ON · авто",
            _ => "OFF",
        };
        (mode.eco(), state, d.energy.power.label())
    };
    text(&dock.eco, &format!("Eco Mode {state} · {supply}"));
    design::button(&dock.eco, &prefs, eco);
    dock.eco.set_enabled((!editing && dock.pending.is_empty()).into());
    dock.profiles.set_enabled((!on && !eco).into());
    dock.profiles.set_tooltip_text(Some(&CefString::from(if on {
        "Для выбора профиля выключите Game Mode"
    } else if eco {
        "Для выбора профиля выключите Eco Mode"
    } else {
        "Профили ресурсов"
    })));
    dock.dashboard.set_visible((!editing).into());
    dock.picker.set_visible(editing.into());
    if let Some(draft) = dock.draft {
        for (group, profile) in dock.choices.chunks_exact(3).zip(Profile::ALL) {
            let selected = draft == profile;
            for (i, b) in group.iter().enumerate() {
                design::button(b, &prefs, selected && i == 0);
                if i > 0 {
                    b.set_text_color(ButtonState::DISABLED, fg);
                }
            }
            text(
                &group[0],
                &format!("{}  {}", if selected { "●" } else { "○" }, profile.name()),
            );
        }
    }
    text(
        &dock.release,
        if editing {
            "Применить"
        } else {
            "Освободить память"
        },
    );
    text(
        &dock.profiles,
        if editing {
            "Отмена"
        } else {
            "Профили ресурсов"
        },
    );
    design::button(&dock.release, &prefs, true);
    dock.release.set_enabled(dock.pending.is_empty().into());
    dock.release
        .set_tooltip_text(Some(&CefString::from(if editing {
            "Применить выбранный профиль"
        } else {
            "Только фоновые вкладки без защиты, кроме недавних и закреплённых"
        })));
    design::button(&dock.profiles, &prefs, false);
    design::button(&dock.close, &prefs, false);
    dock.height.set(44 + 7 * 36 + 42 * items.len() as i32);
    for (i, row) in dock.rows.iter().enumerate() {
        row.bar.set_visible((i < items.len()).into());
        let Some((id, name, mem, label, enabled, tip)) = items.get(i) else {
            continue;
        };
        row.id.set(*id);
        design::button(&row.title, &prefs, false);
        row.title.set_text_color(ButtonState::DISABLED, fg);
        text(&row.title, name);
        row.title
            .set_tooltip_text(Some(&CefString::from(tip.as_str())));
        row.action.set_tooltip_text(Some(&CefString::from(tip.as_str())));
        row.memory.set_tooltip_text(Some(&CefString::from(tip.as_str())));
        design::button(&row.memory, &prefs, false);
        text(&row.memory, mem);
        design::button(&row.action, &prefs, *enabled);
        text(&row.action, label);
        row.action.set_enabled((*enabled).into());
    }
    dock.body.invalidate_layout();
    dock.panel.layout();
}
