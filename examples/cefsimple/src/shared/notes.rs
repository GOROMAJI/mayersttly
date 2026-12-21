use super::*;
type Link = Weak<RefCell<Shell>>;
pub(super) struct Dock {
    panel: Panel,
    data: wave_data::Notes,
    edit: Textfield,
    search: Textfield,
    rows: Vec<LabelButton>,
    status: LabelButton,
    offset: usize,
    dirty: bool,
}
wrap_panel_delegate! {struct Width{}impl ViewDelegate{
 fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:334,height:500}}
 fn minimum_size(&self,_v:Option<&mut View>)->Size{Size{width:334,height:1}}
}impl PanelDelegate{}}
wrap_button_delegate! {struct ButtonAction{link:Link,id:i32,width:i32}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:self.width,height:32}}}impl ButtonDelegate{
 fn on_button_pressed(&self,_b:Option<&mut Button>){let mut t=NoteAction::new(self.link.clone(),self.id);post_task(ThreadId::UI,Some(&mut t));}
}}
wrap_textfield_delegate! {struct Input{link:Link,search:bool}impl ViewDelegate{}impl TextfieldDelegate{
 fn on_after_user_action(&self,f:Option<&mut Textfield>){
 let(Some(s),Some(f))=(self.link.upgrade(),f)else{return};
 let text=CefString::from(&f.text()).to_string();
 {let mut d=s.borrow_mut();let Some(n)=&mut d.notes else{return};
 if self.search{n.offset=0}else{
 let rev=n.data.update(text);n.dirty=true;
 let mut t=Delayed::new(self.link.clone(),rev);post_delayed_task(ThreadId::UI,Some(&mut t),500);
 }}
 refresh(&s,false)
 }
}}
wrap_task! {struct Delayed{link:Link,rev:u64}impl Task{fn execute(&self){
 if let Some(s)=self.link.upgrade()&&s.borrow().notes.as_ref().is_some_and(|n|n.data.revision==self.rev){flush(&s);}
}}}
fn flush(s: &State) -> bool {
    let mut d = s.borrow_mut();
    let file = d.profile.join("notes.json");
    let Some(n) = &mut d.notes else { return true };
    if !n.dirty {
        return true;
    }
    let ok = n.data.save(&file).is_ok();
    n.dirty = !ok;
    label_text(
        &n.status,
        if ok {
            "Сохранено на устройстве"
        } else {
            "Не удалось сохранить заметки"
        },
    );
    ok
}
fn refresh(s: &State, select: bool) {
    let mut d = s.borrow_mut();
    let prefs = d.appearance.clone();
    let Some(n) = &mut d.notes else { return };
    let hits = n.data.hits(&CefString::from(&n.search.text()).to_string());
    n.offset = n.offset.min(hits.len().saturating_sub(1) / 6 * 6);
    for (i, b) in n.rows.iter().enumerate() {
        let Some(&j) = hits.get(i + n.offset) else {
            label_text(b, "");
            b.set_enabled(0);
            continue;
        };
        b.set_enabled(1);
        design::button(b, &prefs, j == n.data.selected);
        let text = &n.data.items[j];
        let short = text.chars().take(34).collect::<String>();
        label_text(
            b,
            if short.is_empty() {
                "Новая заметка"
            } else {
                &short
            },
        );
    }
    if select {
        let text = n
            .data
            .items
            .get(n.data.selected)
            .map(String::as_str)
            .unwrap_or("");
        n.edit.set_text(Some(&CefString::from(text)));
        n.edit.request_focus();
    }
    label_text(
        &n.status,
        if n.dirty {
            "Сохранение…"
        } else if hits.is_empty() {
            "Нет заметок"
        } else {
            "Заметки · только на этом устройстве"
        },
    );
}
wrap_task!{struct NoteAction{link:Link,id:i32}impl Task{fn execute(&self){if let Some(s)=self.link.upgrade(){act(&s,self.id)}}}}
fn act(s: &State, id: i32) {
    if id == 0 {
        close(s);
        return;
    }
    let mut d = s.borrow_mut();
    let Some(n) = &mut d.notes else { return };
    let hits = n.data.hits(&CefString::from(&n.search.text()).to_string());
    match id {
        1 => {
            n.data.create();
            n.search.set_text(Some(&CefString::from("")));
            n.offset = 0;
            n.dirty = true
        }
        2 => {
            if !hits.contains(&n.data.selected) {
                return;
            }
            n.data.delete();
            n.dirty = true
        }
        3 => n.offset = n.offset.saturating_sub(6),
        4 => n.offset += 6,
        _ => {
            if let Some(&index) = hits.get((id - 10) as usize + n.offset) {
                n.data.selected = index
            }
        }
    }
    drop(d);
    refresh(s, id != 3 && id != 4);
    flush(s);
}
fn button(s: &State, row: &Panel, id: i32, name: &str, width: i32) -> LabelButton {
    let mut d = ButtonAction::new(Shared::downgrade(s), id, width);
    let b = label_button_create(Some(&mut d), Some(&CefString::from(name))).unwrap();
    design::button(&b, &s.borrow().appearance, false);
    row.add_child_view(Some(&mut View::from(&b)));
    b
}
fn line(panel: &Panel) -> Panel {
    let row = make_bar(39);
    panel.add_child_view(Some(&mut View::from(&row)));
    row
}
fn field(s: &State, panel: &Panel, search: bool) -> Textfield {
    let row = line(panel);
    let mut d = Input::new(Shared::downgrade(s), search);
    let f = textfield_create(Some(&mut d)).unwrap();
    let name = CefString::from(if search {
        "Поиск по заметкам"
    } else {
        "Текст заметки"
    });
    f.set_accessible_name(Some(&name));
    f.set_placeholder_text(Some(&name));
    row.add_child_view(Some(&mut View::from(&f)));
    row.get_layout()
        .unwrap()
        .as_box_layout()
        .unwrap()
        .set_flex_for_view(Some(&mut View::from(&f)), 1);
    f
}
pub(super) fn toggle(s: &State) {
    if s.borrow().notes.is_some() {
        close(s);
        return;
    }
    let (host, path, private) = {
        let d = s.borrow();
        (d.workspace.clone(), d.profile.join("notes.json"), d.private)
    };
    if private {
        wave::notify(s, "Заметки доступны в обычном окне");
        return;
    }
    let Some(host) = host else { return };
    let Ok(data) = wave_data::Notes::load(&path) else {
        wave::notify(s, "Не удалось прочитать notes.json");
        return;
    };
    resource_panel::close(s);
    library::close(s);
    let mut delegate = Width::new();
    let panel = panel_create(Some(&mut delegate)).unwrap();
    panel.set_to_box_layout(Some(&box_settings(false)));
    panel.set_background_color(s.borrow().appearance.theme.colors().0);
    let row = line(&panel);
    button(s, &row, 1, "＋ Новая", 110);
    button(s, &row, 2, "Удалить", 96);
    button(s, &row, 0, "Закрыть", 92);
    let search = field(s, &panel, true);
    let edit = field(s, &panel, false);
    let status = button(s, &line(&panel), -1, "Заметки", 302);
    status.set_enabled(0);
    let rows = (0..6)
        .map(|i| button(s, &line(&panel), 10 + i, "", 302))
        .collect();
    let row = line(&panel);
    button(s, &row, 3, "← Назад", 150);
    button(s, &row, 4, "Вперёд →", 150);
    s.borrow_mut().notes = Some(Dock {
        panel: panel.clone(),
        data,
        edit,
        search,
        rows,
        status,
        offset: 0,
        dirty: false,
    });
    host.add_child_view(Some(&mut View::from(&panel)));
    layout(s);
    refresh(s, true);
}
pub(super) fn close(s: &State) {
    if !flush(s) {
        return;
    }
    let (host, n) = {
        let mut d = s.borrow_mut();
        (d.workspace.clone(), d.notes.take())
    };
    if let (Some(h), Some(n)) = (host, n) {
        h.remove_child_view(Some(&mut View::from(&n.panel)));
        layout(s);
    }
}
