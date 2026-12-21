use super::*;
use std::cell::Cell;
type Link = Weak<RefCell<Shell>>;
type Key = Shared<Cell<u64>>;
#[derive(Clone)]
struct Row {
    panel: Panel,
    key: Key,
    button: LabelButton,
    close: LabelButton,
}
#[derive(Clone)]
pub(super) struct Dock {
    panel: Panel,
    body: Panel,
    height: Shared<Cell<i32>>,
    rows: Vec<Row>,
}
wrap_panel_delegate! {struct Column{}impl ViewDelegate{
 fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:212,height:500}}
 fn minimum_size(&self,_v:Option<&mut View>)->Size{Size{width:212,height:1}}
}impl PanelDelegate{}}
wrap_panel_delegate! {struct Sheet{height:Shared<Cell<i32>>}impl ViewDelegate{
 fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:190,height:self.height.get()}}
}impl PanelDelegate{}}
wrap_task! {struct Run{link:Link,id:u64,which:i32}impl Task{fn execute(&self){
 if let Some(s)=self.link.upgrade(){match self.which{
 0=>action(&s,6),1=>toggle(&s),2=>activate(&s,self.id),_=>close_tab(&s,self.id)
 }}
}}}
wrap_button_delegate! {struct Click{link:Link,key:Key,which:i32,w:i32}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:self.w,height:34}}}impl ButtonDelegate{
 fn on_button_pressed(&self,_b:Option<&mut Button>){let mut run=Run::new(self.link.clone(),self.key.get(),self.which);post_task(ThreadId::UI,Some(&mut run));}
}}
fn button(s: &State, row: &Panel, key: Key, which: i32, text: &str, w: i32) -> LabelButton {
    let mut d = Click::new(Shared::downgrade(s), key, which, w);
    let b = label_button_create(Some(&mut d), Some(&CefString::from(text))).unwrap();
    row.add_child_view(Some(&mut View::from(&b)));
    design::button(&b, &s.borrow().appearance, false);
    b
}
fn mount(s: &State, host: &Panel) -> Dock {
    let mut d = Column::new();
    let panel = panel_create(Some(&mut d)).unwrap();
    let root = panel.set_to_box_layout(Some(&box_settings(false))).unwrap();
    let header = make_bar(42);
    button(s, &header, Default::default(), 0, "＋ Вкладка", 134);
    button(s, &header, Default::default(), 1, "↑", 44)
        .set_tooltip_text(Some(&CefString::from("Вкладки сверху")));
    panel.add_child_view(Some(&mut View::from(&header)));
    let height = Shared::new(Cell::new(1));
    let mut delegate = Sheet::new(height.clone());
    let body = panel_create(Some(&mut delegate)).unwrap();
    body.set_to_box_layout(Some(&box_settings(false)));
    let scroll = scroll_view_create(None).unwrap();
    scroll.set_content_view(Some(&mut View::from(&body)));
    panel.add_child_view(Some(&mut View::from(&scroll)));
    root.set_flex_for_view(Some(&mut View::from(&scroll)), 1);
    host.add_child_view_at(Some(&mut View::from(&panel)), 1);
    Dock {
        panel,
        body,
        height,
        rows: vec![],
    }
}
pub(super) fn toggle(s: &State) {
    let mut next = s.borrow().appearance.clone();
    next.vertical_tabs = !next.vertical_tabs;
    let failed = {
        let d = s.borrow();
        !d.private && lite_home::save(&d.profile, &next).is_err()
    };
    if failed {
        wave::notify(s, "Не удалось записать вид вкладок");
        return;
    }
    if next.vertical_tabs {
        diagnostics::hit::vertical_tabs_count()
    }
    s.borrow_mut().appearance = next;
    invalidate(s, |u| u.layout = true)
}
pub(super) fn sync(s: &State, full: bool) -> bool {
    let (host, dock, enabled) = {
        let d = s.borrow();
        (
            d.workspace.clone(),
            d.vertical.clone(),
            wave_data::column(d.appearance.vertical_tabs, full) > 0,
        )
    };
    let Some(host) = host else { return false };
    if !enabled {
        if let Some(dock) = dock {
            visible(&View::from(&dock.panel), false)
        }
        return false;
    }
    if let Some(dock) = dock {
        visible(&View::from(&dock.panel), true)
    } else {
        let dock = mount(s, &host);
        s.borrow_mut().vertical = Some(dock)
    }
    update(s);
    true
}
pub(super) fn update(s: &State) {
    let (mut dock, items, prefs) = {
        let d = s.borrow();
        let Some(dock) = d.vertical.clone() else {
            return;
        };
        if !d.appearance.vertical_tabs {
            return;
        }
        let items = d
            .tabs
            .iter()
            .filter(|t| t.data.group_id == d.groups.active)
            .map(|t| {
                (
                    t.id,
                    t.id == d.active,
                    t.data.title.clone(),
                    wave_data::rail_label(
                        &t.data.title,
                        t.data.pinned,
                        t.lifecycle == TabLifecycle::Discarded,
                    ),
                )
            })
            .collect::<Vec<_>>();
        (dock, items, d.appearance.clone())
    };
    let bg = prefs.theme.colors().0;
    dock.panel.set_background_color(bg);
    dock.body.set_background_color(bg);
    let old = dock.rows.len();
    while dock.rows.len() < items.len() {
        let panel = make_bar(38);
        let key = Key::default();
        let button = button(s, &panel, key.clone(), 2, "", 150);
        let close = self::button(s, &panel, key.clone(), 3, "×", 30);
        dock.body.add_child_view(Some(&mut View::from(&panel)));
        dock.rows.push(Row {
            panel,
            key,
            button,
            close,
        })
    }
    for (i, r) in dock.rows.iter().enumerate() {
        let Some((id, active, title, name)) = items.get(i) else {
            visible(&View::from(&r.panel), false);
            continue;
        };
        r.key.set(*id);
        visible(&View::from(&r.panel), true);
        label_text(&r.button, name);
        r.button
            .set_tooltip_text(Some(&CefString::from(title.as_str())));
        r.close
            .set_accessible_name(Some(&CefString::from(format!("Закрыть {title}").as_str())));
        design::button(&r.button, &prefs, *active);
        design::button(&r.close, &prefs, *active)
    }
    if dock.height.replace((items.len() * 38).max(1) as i32) != (items.len() * 38).max(1) as i32 {
        dock.body.invalidate_layout()
    }
    if old != dock.rows.len() {
        s.borrow_mut().vertical = Some(dock)
    }
}
