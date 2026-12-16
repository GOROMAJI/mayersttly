use super::*;
use group_data::Key;
const PAGE: usize = 7;
type Ui = Shared<RefCell<PanelState>>;
type Link = Weak<RefCell<PanelState>>;
struct PanelState {
    state: State,
    moving: Option<u64>,
    editing: Key,
    offset: usize,
    rows: Vec<LabelButton>,
    field: Option<Textfield>,
    submit: Option<LabelButton>,
    status: Option<LabelButton>,
    pending: Option<Key>,
}
fn entries(s: &State) -> Vec<(Key, String)> {
    let d = s.borrow();
    std::iter::once((None, "Default".to_string()))
        .chain(
            d.groups
                .groups
                .iter()
                .map(|g| (Some(g.id.clone()), g.name.clone())),
        )
        .collect()
}
fn status(ui: &Ui, text: &str) {
    let b = ui.borrow().status.clone();
    if let Some(b) = b {
        b.set_text(Some(&CefString::from(text)))
    }
}
fn draw(ui: &Ui) {
    let (s, rows, offset) = {
        let p = ui.borrow();
        (p.state.clone(), p.rows.clone(), p.offset)
    };
    let list = entries(&s);
    let offset = offset.min((list.len() - 1) / PAGE * PAGE);
    ui.borrow_mut().offset = offset;
    for (i, b) in rows.iter().enumerate() {
        let Some((key, name)) = list.get(offset + i) else {
            b.set_enabled(0);
            b.set_text(None);
            b.set_tooltip_text(None);
            continue;
        };
        let (active, prefs, (n, l, r)) = {
            let d = s.borrow();
            (
                d.groups.active == *key,
                d.appearance.clone(),
                group_data::counts(
                    d.tabs
                        .iter()
                        .filter(|t| t.data.group_id == *key)
                        .map(|t| t.lifecycle),
                ),
            )
        };
        design::button(b, &prefs, active);
        b.set_enabled(1);
        let label = format!(
            "{} {}   ·   всего {n}   ·   загр. {l}   ·   спит {r}",
            if active { "●" } else { "○" },
            name.chars().take(26).collect::<String>()
        );
        b.set_text(Some(&CefString::from(label.as_str())));
        b.set_tooltip_text(Some(&CefString::from(name.as_str())));
    }
    status(
        ui,
        &format!(
            "{}–{} из {}",
            offset + 1,
            (offset + PAGE).min(list.len()),
            list.len()
        ),
    );
}
fn edit(ui: &Ui, key: Key, name: &str) {
    let (field, b) = {
        let mut p = ui.borrow_mut();
        p.editing = key.clone();
        (p.field.clone(), p.submit.clone())
    };
    if let Some(b) = b {
        b.set_text(Some(&CefString::from(if key.is_some() {
            "Сохранить"
        } else {
            "+ Новая группа"
        })))
    }
    if let Some(f) = field {
        f.set_text(Some(&CefString::from(name)));
        f.request_focus();
    }
}
fn choose(ui: &Ui, w: &Window, key: Key) {
    let (s, moving) = {
        let p = ui.borrow();
        (p.state.clone(), p.moving)
    };
    if moving.is_none() {
        let d = s.borrow();
        let mut members = d.tabs.iter().filter(|t| t.data.group_id == key);
        let err = if members.clone().next().is_none() {
            (d.tabs.len() >= 32).then_some("Лимит 32 вкладок")
        } else {
            (!members.any(|t| manual_discard::selectable(t.lifecycle)))
                .then_some("Дождитесь выгрузки")
        };
        drop(d);
        if let Some(msg) = err {
            status(ui, msg);
            return;
        }
    }
    ui.borrow_mut().pending = Some(key);
    w.close();
}
fn submit(ui: &Ui, w: &Window) {
    let (s, key, field) = {
        let p = ui.borrow();
        (p.state.clone(), p.editing.clone(), p.field.clone())
    };
    let Some(field) = field else { return };
    let name = CefString::from(&field.text()).to_string();
    if let Some(id) = key {
        let result = s.borrow_mut().groups.rename(&id, &name);
        if let Err(msg) = result {
            status(ui, msg);
            return;
        }
        dirty(&s);
        edit(ui, None, "");
        draw(ui);
    } else {
        if s.borrow().tabs.len() >= 32 {
            status(ui, "Лимит 32 вкладок");
            return;
        }
        let result = s.borrow_mut().groups.create(&name);
        match result {
            Ok(id) => {
                diagnostics::hit::tab_group_create_count();
                dirty(&s);
                choose(ui, w, Some(id))
            }
            Err(msg) => status(ui, msg),
        }
    }
}
wrap_menu_model_delegate! {struct Actions{ui:Link,key:Key}impl MenuModelDelegate{
 fn execute_command(&self,_m:Option<&mut MenuModel>,cmd:i32,_flags:EventFlags){
 let Some(ui)=self.ui.upgrade()else{return};
 let s=ui.borrow().state.clone();
 let Some((key,name))=entries(&s).into_iter().find(|(k,_)|*k==self.key)else{return};
 if cmd==1{
 let b=ui.borrow().rows.first().cloned();
 if let Some(w)=b.and_then(|b|b.window()){choose(&ui,&w,key)}
 }else if let Some(id)=key{
 if cmd==2{edit(&ui,Some(id),&name)}
 else if cmd==3{groups::delete(&s,&id);edit(&ui,None,"");draw(&ui)}
 }
 }
}}
fn menu(ui: &Ui, index: usize) {
    let (s, offset, row) = {
        let p = ui.borrow();
        if p.moving.is_some() {
            return;
        }
        (p.state.clone(), p.offset, p.rows.get(index).cloned())
    };
    let Some((key, _)) = entries(&s).get(offset + index).cloned() else {
        return;
    };
    let Some(row) = row else { return };
    let Some(w) = row.window() else { return };
    let mut delegate = Actions::new(Shared::downgrade(ui), key.clone());
    if let Some(mut model) = menu_model_create(Some(&mut delegate)) {
        for (i, text) in [
            (1, "Сделать активной"),
            (2, "Переименовать"),
            (3, "Удалить · вкладки в Default"),
        ] {
            if i == 1 || key.is_some() {
                model.add_item(i, Some(&CefString::from(text)));
            }
        }
        let r = row.bounds_in_screen();
        w.show_menu(
            Some(&mut model),
            Some(&Point {
                x: r.x + r.width,
                y: r.y + r.height,
            }),
            MenuAnchorPosition::TOPRIGHT,
        );
    }
}
wrap_button_delegate! {struct Click{ui:Link,i:usize,width:i32}impl ViewDelegate{
 fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:self.width,height:32}}
}impl ButtonDelegate{
 fn on_button_pressed(&self,b:Option<&mut Button>){
 let (Some(ui),Some(w))=(self.ui.upgrade(),b.and_then(|b|b.window()))else{return};
 let (s,offset)={let p=ui.borrow();(p.state.clone(),p.offset)};
 match self.i{
 20=>submit(&ui,&w),
 21=>{ui.borrow_mut().offset=offset.saturating_sub(PAGE);draw(&ui)},
 22=>{ui.borrow_mut().offset=offset+PAGE;draw(&ui)},
 23=>w.close(),
 24=>{edit(&ui,None,"");draw(&ui)},
 i if i<PAGE=>if let Some((key,_))=entries(&s).get(offset+i){choose(&ui,&w,key.clone())},
 i if i<2*PAGE=>menu(&ui,i-PAGE),
 _=>{}
 }
 }
}}
fn button(ui: &Ui, bar: &Panel, i: usize, width: i32, text: &str) -> LabelButton {
    let mut cb = Click::new(Shared::downgrade(ui), i, width);
    let b = label_button_create(Some(&mut cb), Some(&CefString::from(text))).unwrap();
    let prefs = ui.borrow().state.borrow().appearance.clone();
    design::button(&b, &prefs, false);
    bar.add_child_view(Some(&mut View::from(&b)));
    b
}
wrap_textfield_delegate! {struct Name{}impl ViewDelegate{
 fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:372,height:32}}
}impl TextfieldDelegate{}}
wrap_task! {struct Apply{state:Weak<RefCell<Shell>>,moving:Option<u64>,key:Key}impl Task{fn execute(&self){
 if let Some(s)=self.state.upgrade(){
 if let Some(id)=self.moving{groups::transfer(&s,id,self.key.clone())}else{groups::switch(&s,self.key.clone())}
 }
}}}
wrap_window_delegate! {struct Dialog{ui:Ui}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:660,height:472}}}
impl PanelDelegate{}
impl WindowDelegate{
 fn parent_window(&self,_w:Option<&mut Window>,menu:Option<&mut i32>,activate:Option<&mut i32>)->Option<Window>{
 if let Some(v)=menu{*v=0}if let Some(v)=activate{*v=1}self.ui.borrow().state.borrow().window.clone()
 }
 fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}
 fn can_close(&self,_w:Option<&mut Window>)->i32{1}
 fn can_resize(&self,_w:Option<&mut Window>)->i32{0}
 fn can_maximize(&self,_w:Option<&mut Window>)->i32{0}
 fn can_minimize(&self,_w:Option<&mut Window>)->i32{0}
 fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
 fn on_window_created(&self,window:Option<&mut Window>){
 let Some(w)=window else{return};
 let ui=&self.ui;
 let moving=ui.borrow().moving.is_some();
 let prefs=ui.borrow().state.borrow().appearance.clone();
 let bg=design::colors(&prefs).0;
 design::window_icon(w);design::window_frame(w,&prefs);
 w.set_title(Some(&CefString::from(if moving{"Переместить вкладку в группу"}else{"Группы вкладок"})));
 w.set_background_color(bg);
 let mut layout=box_settings(false);
 layout.between_child_spacing=2;
 w.set_to_box_layout(Some(&layout));
 let line=||{let bar=make_bar(43);bar.set_background_color(bg);w.add_child_view(Some(&mut View::from(&bar)));bar};
 if !moving{
 let bar=line();
 let mut cb=Name::new();
 let field=textfield_create(Some(&mut cb)).unwrap();
 field.set_placeholder_text(Some(&CefString::from("Название группы")));
 bar.add_child_view(Some(&mut View::from(&field)));
 let b=button(ui,&bar,20,146,"+ Новая группа");
 button(ui,&bar,24,80,"Сброс");
 let mut p=ui.borrow_mut();p.field=Some(field);p.submit=Some(b);
 }
 for i in 0..PAGE{
 let bar=line();
 let b=button(ui,&bar,i,555,"");
 b.set_horizontal_alignment(HorizontalAlignment::LEFT);
 ui.borrow_mut().rows.push(b);
 if !moving{button(ui,&bar,PAGE+i,44,"⋯");}
 }
 let bar=line();
 button(ui,&bar,21,40,"‹");
 let footer=button(ui,&bar,25,400,"");
 footer.set_enabled(0);ui.borrow_mut().status=Some(footer);
 button(ui,&bar,22,40,"›");
 button(ui,&bar,23,104,"Закрыть");
 w.set_accelerator(27,27,0,0,0,1);
 draw(ui);
 w.center_window(Some(&Size{width:660,height:if moving{425}else{472}}));
 w.show();
 #[cfg(windows)]if !moving{native::install(ui,w);}
 }
 fn on_accelerator(&self,w:Option<&mut Window>,key:i32)->i32{if key==27{if let Some(w)=w{w.close()}return 1}0}
 fn on_window_destroyed(&self,_w:Option<&mut Window>){
 let mut p=self.ui.borrow_mut();
 p.rows.clear();p.field=None;p.submit=None;p.status=None;
 if let Some(key)=p.pending.take(){
 let mut task=Apply::new(Shared::downgrade(&p.state),p.moving,key);
 post_task(ThreadId::UI,Some(&mut task));
 }
 }
}}
pub(super) fn open(s: &State, moving: Option<u64>) {
    if s.borrow().closing {
        return;
    }
    let ui = Shared::new(RefCell::new(PanelState {
        state: s.clone(),
        moving,
        editing: None,
        offset: 0,
        rows: vec![],
        field: None,
        submit: None,
        status: None,
        pending: None,
    }));
    let mut dlg = Dialog::new(ui);
    window_create_top_level(Some(&mut dlg));
}
#[cfg(windows)]
mod native {
    use super::*;
    type H = *mut std::ffi::c_void;
    type Proc = unsafe extern "system" fn(H, u32, usize, isize, usize, usize) -> isize;
    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn SetWindowSubclass(w: H, p: Option<Proc>, id: usize, data: usize) -> i32;
        fn DefSubclassProc(w: H, m: u32, a: usize, b: isize) -> isize;
        fn RemoveWindowSubclass(w: H, p: Option<Proc>, id: usize) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDpiForWindow(w: H) -> u32;
    }
    wrap_task! {struct Context{ui:Link,x:i32,y:i32} impl Task{fn execute(&self){
    let Some(ui)=self.ui.upgrade()else{return};
    let rows=ui.borrow().rows.clone();
    for (i,b) in rows.iter().enumerate(){
    let Some(w)=b.window()else{return};
    let r=b.bounds_in_screen();let c=w.client_area_bounds_in_screen();
    let (x,y)=(self.x+c.x,self.y+c.y);
    if x>=r.x&&x<r.x+r.width&&y>=r.y&&y<r.y+r.height{menu(&ui,i);return}
    }
    }}}
    unsafe extern "system" fn callback(
        w: H,
        m: u32,
        a: usize,
        b: isize,
        id: usize,
        data: usize,
    ) -> isize {
        unsafe {
            if m == 0x82 {
                RemoveWindowSubclass(w, Some(callback), id);
                drop(Box::from_raw(data as *mut Link));
            }
            if m == 0x205 {
                let dpi = GetDpiForWindow(w).max(1) as i32;
                let mut task = Context::new(
                    (*(data as *const Link)).clone(),
                    (b as i16 as i32) * 96 / dpi,
                    ((b >> 16) as i16 as i32) * 96 / dpi,
                );
                post_task(ThreadId::UI, Some(&mut task));
                return 0;
            }
            DefSubclassProc(w, m, a, b)
        }
    }
    pub(super) fn install(ui: &Ui, w: &Window) {
        unsafe {
            let data = Box::into_raw(Box::new(Shared::downgrade(ui)));
            if SetWindowSubclass(
                w.window_handle().0.cast(),
                Some(callback),
                0x475250,
                data as usize,
            ) == 0
            {
                drop(Box::from_raw(data));
            }
        }
    }
}
