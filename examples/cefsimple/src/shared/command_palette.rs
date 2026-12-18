use super::palette_model::{Command, Model, Step};
use super::*;
const ROWS: usize = 10;
type Ui = Shared<RefCell<Palette>>;
type Link = Weak<RefCell<Palette>>;
struct Palette {
    model: Model,
    prefs: design::Preferences,
    rows: Vec<LabelButton>,
    footer: Option<LabelButton>,
    field: Option<Textfield>,
    game: bool,
    pending: Option<Command>,
    closing: bool,
}
fn draw(ui: &Ui) {
    let (rows, footer, prefs, game, first, selection, total, items) = {
        let p = ui.borrow();
        let m = &p.model;
        let range = m.visible(ROWS);
        let items = range
            .clone()
            .map(|pos| m.entries[m.hits[pos]].clone())
            .collect::<Vec<_>>();
        (
            p.rows.clone(),
            p.footer.clone(),
            p.prefs.clone(),
            p.game,
            range.start,
            m.selected,
            m.hits.len(),
            items,
        )
    };
    for (i, b) in rows.iter().enumerate() {
        let Some(item) = items.get(i) else {
            b.set_visible(0);
            continue;
        };
        let disabled = game && matches!(item.cmd, Command::Profile(_));
        let active = first + i == selection;
        let label = format!(
            "{}  {}{}",
            if active { "▸" } else { "  " },
            item.label,
            if disabled {
                "  ·  выключите Game / Eco"
            } else {
                ""
            }
        );
        b.set_text(Some(&CefString::from(label.as_str())));
        b.set_enabled((!disabled).into());
        design::button(b, &prefs, active);
        b.set_visible(1);
    }
    if let Some(b) = footer {
        let text = if total == 0 {
            "Ничего не найдено".into()
        } else {
            format!(
                "{}–{} из {}     ↑ ↓  Выбор      Enter  Выполнить      Esc  Закрыть",
                first + 1,
                first + items.len(),
                total
            )
        };
        b.set_text(Some(&CefString::from(text.as_str())));
        if let Some(w) = b.window() {
            w.layout();
        }
    }
}
fn handle(ui: &Ui, w: &Window, key: i32) {
    let step = {
        let mut p = ui.borrow_mut();
        if p.closing {
            return;
        }
        let step = p.model.key(key);
        match step {
            Step::Run(Command::Profile(_)) if p.game => return,
            Step::Run(c) => {
                p.pending = Some(c);
                p.closing = true;
            }
            Step::Cancel => p.closing = true,
            Step::Stay => {}
        }
        step
    };
    if step == Step::Stay {
        draw(ui)
    } else {
        w.close()
    }
}
wrap_textfield_delegate! {struct Search{ui:Link}impl ViewDelegate{
 fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:460,height:38}}
}impl TextfieldDelegate{
 fn on_key_event(&self,field:Option<&mut Textfield>,event:Option<&KeyEvent>)->i32{
 let (Some(ui),Some(field),Some(e))=(self.ui.upgrade(),field,event) else{return 0};
 if e.type_!=KeyEventType::RAWKEYDOWN||e.modifiers&(2|4|8|128)!=0||!matches!(e.windows_key_code,13|27|38|40){return 0}
 let Some(w)=field.window()else{return 0};
 handle(&ui,&w,e.windows_key_code);
 1
 }
 fn on_after_user_action(&self,field:Option<&mut Textfield>){
 let (Some(ui),Some(field))=(self.ui.upgrade(),field)else{return};
 let q=CefString::from(&field.text()).to_string();
 let changed=ui.borrow_mut().model.filter(&q);
 if changed{diagnostics::hit::command_palette_filter_count();draw(&ui);}
 }
}}
wrap_button_delegate! {struct Row{ui:Link,index:usize}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:if self.index==ROWS||self.index==ROWS+1{32}else{400},height:30}}}
impl ButtonDelegate{fn on_button_pressed(&self,_b:Option<&mut Button>){
 let Some(ui)=self.ui.upgrade()else{return};
 let field={
 let mut p=ui.borrow_mut();
 let range=p.model.visible(ROWS);
 if self.index<ROWS{
 let pos=range.start+self.index;if !range.contains(&pos){return}
 p.model.selected=pos;
 }else if self.index==ROWS{p.model.selected=range.start.saturating_sub(ROWS)}
 else if range.end<p.model.hits.len(){p.model.selected=range.end}
 p.field.clone()
 };
 draw(&ui);
 if let Some(f)=field{f.request_focus();}
}}}
fn row(ui: &Ui, i: usize) -> LabelButton {
    let mut delegate = Row::new(Shared::downgrade(ui), i);
    let b = label_button_create(Some(&mut delegate), None).unwrap();
    b.set_focusable(0);
    b
}
fn perform(s: &State, cmd: Command) {
    {
        let d = s.borrow();
        if d.window.is_none()
            || d.closing
            || matches!(cmd, Command::Profile(_)) && (d.game_mode.enabled || d.energy.mode.eco())
        {
            return;
        }
    }
    match cmd {
        Command::Exit => {
            let w = s.borrow().window.clone();
            if let Some(w) = w {
                w.close();
            }
        }
        Command::Action(7100) => {
            if s.borrow().resource_panel.is_none() {
                action(s, 7100)
            }
        }
        Command::Action(7110 | 7102) | Command::Profile(_) => {
            // 7102 applies an open draft. Start with the dashboard so it cannot
            // accidentally commit a different profile instead of releasing memory.
            if s.borrow().resource_panel.is_some() {
                action(s, 7101)
            }
            action(s, 7100);
            if s.borrow().resource_panel.is_none() {
                return;
            }
            match cmd {
                Command::Profile(id) => {
                    action(s, 7103);
                    action(s, id);
                    action(s, 7102);
                }
                Command::Action(id) => action(s, id),
                _ => unreachable!(),
            }
        }
        Command::Action(id) => action(s, id),
    }
    diagnostics::hit::command_palette_command_executed_count();
}
wrap_task! {struct Run{state:Weak<RefCell<Shell>>,cmd:Command}impl Task{fn execute(&self){
 if let Some(s)=self.state.upgrade(){perform(&s,self.cmd);}
}}}
wrap_window_delegate! {struct Dialog{state:State,ui:Ui}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:530,height:448}}}
impl PanelDelegate{}
impl WindowDelegate{
 fn parent_window(&self,_w:Option<&mut Window>,menu:Option<&mut i32>,activate:Option<&mut i32>)->Option<Window>{
 if let Some(v)=menu{*v=0}if let Some(v)=activate{*v=1}self.state.borrow().window.clone()
 }
 fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}
 fn can_close(&self,_w:Option<&mut Window>)->i32{1}
 fn can_resize(&self,_w:Option<&mut Window>)->i32{0}
 fn can_maximize(&self,_w:Option<&mut Window>)->i32{0}
 fn can_minimize(&self,_w:Option<&mut Window>)->i32{0}
 fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
 fn on_window_created(&self,window:Option<&mut Window>){
 let Some(w)=window else{return};
 self.state.borrow_mut().palette=Some(w.clone());
 let prefs=self.ui.borrow().prefs.clone();
 let (bg,_,_,_)=design::colors(&prefs);
 design::window_icon(w);
 design::window_frame(w,&prefs);
 w.set_title(Some(&CefString::from("Палитра команд")));
 w.set_background_color(bg);
 let mut layout=box_settings(false);
 layout.inside_border_insets=Insets{top:prefs.theme.density.pad(10),left:prefs.theme.density.pad(8),right:prefs.theme.density.pad(8),bottom:prefs.theme.density.pad(10)};
 layout.between_child_spacing=2;
 w.set_to_box_layout(Some(&layout));
 let mut delegate=Search::new(Shared::downgrade(&self.ui));
 let field=textfield_create(Some(&mut delegate)).unwrap();
 field.set_font_list(Some(&CefString::from(prefs.theme.font())));field.set_placeholder_text(Some(&CefString::from("Поиск команд…")));
 field.set_accessible_name(Some(&CefString::from("Поиск команд")));
 w.add_child_view(Some(&mut View::from(&field)));
 self.ui.borrow_mut().field=Some(field.clone());
 for i in 0..ROWS{
 let b=row(&self.ui,i);
 b.set_horizontal_alignment(HorizontalAlignment::LEFT);
 w.add_child_view(Some(&mut View::from(&b)));
 self.ui.borrow_mut().rows.push(b);
 }
 let bar=make_bar(42);
 bar.set_background_color(bg);
 for (i,title) in [(ROWS,"‹"),(ROWS+2,""),(ROWS+1,"›")]{
 let b=row(&self.ui,i);
 design::button(&b,&prefs,false);
 b.set_text(Some(&CefString::from(title)));
 bar.add_child_view(Some(&mut View::from(&b)));
 if title.is_empty(){
 b.set_enabled(0);
 if let Some(l)=bar.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&b)),1);}
 self.ui.borrow_mut().footer=Some(b);
 }else{
 b.set_maximum_size(Some(&Size{width:32,height:30}));
 b.set_accessible_name(Some(&CefString::from(if i==ROWS{"Предыдущая страница"}else{"Следующая страница"})));
 }
 }
 w.add_child_view(Some(&mut View::from(&bar)));
 for key in [27,13,38,40]{w.set_accelerator(key,key,0,0,0,1);}
 draw(&self.ui);
 w.center_window(Some(&Size{width:530,height:448}));
 w.show();
 field.request_focus();
 diagnostics::hit::command_palette_opened_count();
 }
 fn on_accelerator(&self,w:Option<&mut Window>,key:i32)->i32{
 let Some(w)=w else{return 0};handle(&self.ui,w,key);1
 }
 fn on_window_destroyed(&self,_w:Option<&mut Window>){
 self.state.borrow_mut().palette=None;
 let cmd=self.ui.borrow_mut().pending.take();
 if let Some(cmd)=cmd{
 let mut task=Run::new(Shared::downgrade(&self.state),cmd);
 post_task(ThreadId::UI,Some(&mut task));
 }
 }
}}
pub(super) fn open(s: &State) {
    let existing = s.borrow().palette.clone();
    if let Some(w) = existing {
        w.activate();
        return;
    }
    let ui = {
        let d = s.borrow();
        if d.closing || d.window.is_none() {
            return;
        }
        let game = d.game_mode.enabled;
        let pinned = d.tabs.iter().any(|t| t.id == d.active && t.data.pinned);
        Shared::new(RefCell::new(Palette {
            model: {
                let mut model = Model::new(game, pinned);
                if d.private {
                    model.entries.retain(|e| e.cmd != Command::Action(lite_home::TOGGLE));
                    model.hits = (0..model.entries.len()).collect();
                }
                model
            },
            prefs: d.appearance.clone(),
            rows: vec![],
            footer: None,
            field: None,
            game: game || d.energy.mode.eco(),
            pending: None,
            closing: false,
        }))
    };
    let mut dlg = Dialog::new(s.clone(), ui);
    window_create_top_level(Some(&mut dlg));
}
