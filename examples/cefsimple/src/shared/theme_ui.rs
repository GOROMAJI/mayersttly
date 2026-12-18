use super::*;
use theme::{NAMES, Theme, hex};

pub(super) fn apply(s: &State, mut t: Theme) {
    t.resolve();
    {
        let mut d = s.borrow_mut();
        if d.appearance.theme == t {
            return;
        }
        let mut p = d.appearance.clone();
        p.theme = t;
        if !d.private {
            if let Err(e) = lite_home::save(&d.profile, &p) {
                d.error = Some(format!("Не удалось сохранить тему: {e}"));
                return;
            }
        }
        d.appearance = p;
        diagnostics::hit::theme_change_count();
    }
    invalidate(s, |u| {
        u.theme = true;
        u.layout = true;
    });
    library::update(s);
}

struct Editor {
    draft: Theme,
    fields: Vec<Textfield>,
    buttons: Vec<LabelButton>,
}
type Ui = Shared<RefCell<Editor>>;
impl Editor {
    fn draw(&self, reset: bool) {
        let t = &self.draft;
        if reset {
            for (f, value) in self.fields.iter().zip([
                t.accent.as_str(),
                t.custom_fill.as_str(),
                t.tab_border_color.as_deref().unwrap_or(""),
                t.panel_border_color.as_deref().unwrap_or(""),
            ]) {
                f.set_text(Some(&CefString::from(value)));
            }
        }
        let labels = [
            format!("Тема · {}", NAMES[t.index()]),
            format!(
                "Основа · {}",
                ["Тёмная", "Светлая", "Система"][t.base as usize]
            ),
            format!(
                "Вкладки · {}",
                ["Скругление", "Прямые", "Капсула"][t.tab_shape as usize]
            ),
            format!(
                "Заливка · {}",
                ["Панель", "Акцент", "Своя"][t.tab_active_fill as usize]
            ),
            format!("Контур вкладок · {}", t.tab_border_width),
            format!("Контур панелей · {}", t.panel_border_width),
            format!("Радиус окна · {}", t.panel_radius),
            format!(
                "Плотность · {}",
                ["Обычная", "Плотная", "Свободная"][t.density as usize]
            ),
            format!(
                "Стиль · {}",
                ["Плавный", "Пиксельный"][t.render_style as usize]
            ),
            format!(
                "Контраст · {}",
                if t.high_contrast {
                    "высокий"
                } else {
                    "обычный"
                }
            ),
            "Сбросить".into(),
            "Применить".into(),
            "Отмена".into(),
        ];
        for (b, label) in self.buttons.iter().zip(labels) {
            label_text(b, &label);
            b.set_accessible_name(Some(&CefString::from(label.as_str())));
        }
    }
    fn edit(&mut self, i: usize) -> Option<Theme> {
        let t = &mut self.draft;
        match i {
            0 => *t = Theme::preset((t.index() + 1) % 6),
            1 => t.base = t.base.next(),
            2 => t.tab_shape = t.tab_shape.next(),
            3 => t.tab_active_fill = t.tab_active_fill.next(),
            4 => t.tab_border_width = (t.tab_border_width + 1) % 3,
            5 => t.panel_border_width = (t.panel_border_width + 1) % 3,
            6 => t.panel_radius = (t.panel_radius + 4) % 16,
            7 => t.density = t.density.next(),
            8 => t.render_style = t.render_style.next(),
            9 => t.high_contrast = !t.high_contrast,
            10 => *t = Theme::default(),
            11 => {
                let mut values = vec![];
                for (j, f) in self.fields.iter().enumerate() {
                    let v = CefString::from(&f.text())
                        .to_string()
                        .trim()
                        .to_ascii_uppercase();
                    if !(j >= 2 && v.is_empty()) && hex(&v).is_none() {
                        label_text(&self.buttons[11], "Нужен #RRGGBB");
                        f.request_focus();
                        return None;
                    }
                    values.push(v);
                }
                t.accent = values[0].clone();
                t.custom_fill = values[1].clone();
                t.tab_border_color = Some(values[2].clone()).filter(|v| !v.is_empty());
                t.panel_border_color = Some(values[3].clone()).filter(|v| !v.is_empty());
                return Some(t.clone());
            }
            _ => return None,
        }
        self.draw(i == 0 || i == 10);
        None
    }
}
wrap_button_delegate! {struct Choice{state:Weak<RefCell<Shell>>,ui:Weak<RefCell<Editor>>,i:usize}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:if self.i>=10{170}else{260},height:32}}}
impl ButtonDelegate{fn on_button_pressed(&self,b:Option<&mut Button>){
 let Some(ui)=self.ui.upgrade()else{return};
 let result=ui.borrow_mut().edit(self.i);
 if result.is_some()||self.i==12{
 if let Some(w)=b.and_then(|b|b.window()){w.close();}
 if let (Some(s),Some(t))=(self.state.upgrade(),result){apply(&s,t);}
 }
}}}
wrap_window_delegate! {struct Dialog{state:State,ui:Ui}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:604,height:472}}}
impl PanelDelegate{}
impl WindowDelegate{
 fn parent_window(&self,_w:Option<&mut Window>,menu:Option<&mut i32>,activate:Option<&mut i32>)->Option<Window>{
 if let Some(v)=menu{*v=0}if let Some(v)=activate{*v=1}self.state.borrow().window.clone()
 }
 fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}
 fn can_close(&self,_w:Option<&mut Window>)->i32{1}
 fn can_resize(&self,_w:Option<&mut Window>)->i32{0}
 fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
 fn on_accelerator(&self,w:Option<&mut Window>,id:i32)->i32{if id==12{if let Some(w)=w{w.close();}return 1}0}
 fn on_window_created(&self,w:Option<&mut Window>){
 let Some(w)=w else{return};
 let p=self.state.borrow().appearance.clone();
 design::window_icon(w);design::window_frame(w,&p);
 w.set_title(Some(&CefString::from("Тема · нажмите на параметр для смены")));
 w.set_background_color(design::colors(&p).0);
 w.set_to_box_layout(Some(&box_settings(false)));
 for row in 0..10{
 let bar=make_bar(46);
 bar.set_background_color(design::colors(&p).0);
 w.add_child_view(Some(&mut View::from(&bar)));
 if (5..9).contains(&row){
 let name=["Акцент","Своя заливка","Контур вкладок","Контур панелей"][row-5];
 let mut d=Choice::new(Shared::downgrade(&self.state),Shared::downgrade(&self.ui),13);
 let b=label_button_create(Some(&mut d),Some(&CefString::from(name))).unwrap();
 design::button(&b,&p,false);b.set_enabled(0);
 bar.add_child_view(Some(&mut View::from(&b)));
 let f=textfield_create(None).unwrap();
 f.set_accessible_name(Some(&CefString::from(name)));
 f.set_placeholder_text(Some(&CefString::from("#RRGGBB · авто")));
 f.set_font_list(Some(&CefString::from(p.theme.font())));
 f.set_background_color(design::colors(&p).2);f.apply_text_color(design::colors(&p).1,None);
 bar.add_child_view(Some(&mut View::from(&f)));
 bar.get_layout().unwrap().as_box_layout().unwrap().set_flex_for_view(Some(&mut View::from(&f)),1);
 self.ui.borrow_mut().fields.push(f);
 }else{
 for _ in 0..if row==9{3}else{2}{
 let i=self.ui.borrow().buttons.len();
 let mut d=Choice::new(Shared::downgrade(&self.state),Shared::downgrade(&self.ui),i);
 let b=label_button_create(Some(&mut d),Some(&CefString::from(" "))).unwrap();
 design::button(&b,&p,i==11);
 bar.add_child_view(Some(&mut View::from(&b)));
 self.ui.borrow_mut().buttons.push(b);
 }
 }
 }
 self.ui.borrow().draw(true);
 w.set_accelerator(12,27,0,0,0,1);w.show();
 }
}}
pub(super) fn open(s: &State) {
    let ui = Shared::new(RefCell::new(Editor {
        draft: s.borrow().appearance.theme.clone(),
        fields: vec![],
        buttons: vec![],
    }));
    let mut d = Dialog::new(s.clone(), ui);
    window_create_top_level(Some(&mut d));
}
