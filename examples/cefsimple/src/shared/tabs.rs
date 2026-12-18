//! Native tab order, pinning and mouse drag. No page bridge.
use super::*;
pub(super) fn indicator(d: &Shell, t: &Tab) -> sleeping_tabs::Indicator {
    use sleeping_tabs::Indicator;
    let (minutes, protections) = match t.lifecycle {
        TabLifecycle::Discarded => (
            Indicator::elapsed(t.discarded_at.unwrap_or(t.last_active), Instant::now()),
            Vec::new(),
        ),
        TabLifecycle::Active | TabLifecycle::Background => (0, protection::protections_for(d, t)),
        _ => (0, Vec::new()),
    };
    Indicator { state: t.lifecycle, pinned: t.data.pinned, minutes, protections }
}

// Reuse the sampler cadence for elapsed time and asynchronous protection changes.
pub(super) fn update_indicators(s: &State) {
    let ids = {
        let d = s.borrow();
        d.tabs.iter().filter(|t| t.indicator.as_ref() != Some(&indicator(&d, t)))
            .map(|t| t.id).collect::<Vec<_>>()
    };
    if !ids.is_empty() {
        invalidate(s, |u| {
            for id in ids { u.mark_tab_changed(id); }
        });
    }
}
pub(super) fn normalize(s: &State) {
    let (bar, items, plus) = {
        let mut d = s.borrow_mut();
        tab_order::pinned_first(&mut d.tabs, |t| t.data.pinned);
        let items = d.tabs.iter().map(|t| (t.button.clone(), t.close.clone())).collect::<Vec<_>>();
        (d.bars.first().cloned(), items, d.controls.get(5).cloned())
    };
    let Some(bar) = bar else { return };
    tab_order::place(&items, |button, index| {
        diagnostics::hit::reorder_child_view_count();
        let mut v=View::from(button);if index%2==0{if let Some(frame)=v.parent_view(){v=frame;}}bar.reorder_child_view(Some(&mut v), index);
    });
    // Mount + once, after the optional private badge. Later pair moves
    // push it back to the end without an extra reorder call.
    if let Some(plus) = plus {
        let mut view = View::from(&plus);
        if view.parent_view().is_none() {
            bar.add_child_view(Some(&mut view));
        }
    }
}
pub(super) fn move_to(s:&State,id:u64,target:u64){if id==target{return}let changed={let mut d=s.borrow_mut();let a=d.tabs.iter().position(|t|t.id==id);let b=d.tabs.iter().position(|t|t.id==target);if let(Some(a),Some(b))=(a,b){if d.tabs[a].data.pinned!=d.tabs[b].data.pinned{return}let tab=d.tabs.remove(a);d.tabs.insert(b,tab);true}else{false}};if changed{normalize(s);invalidate(s,|u|u.layout=true);dirty(s);}}
pub(super) fn command(s:&State,c:i32){let id=s.borrow().active;if c==80{{let mut d=s.borrow_mut();if let Some(t)=d.tabs.iter_mut().find(|t|t.id==id){t.data.pinned=!t.data.pinned;}}normalize(s);invalidate(s,|u|{u.layout=true;u.mark_tab_changed(id)});dirty(s);}else{let target={let d=s.borrow();let ids=d.tabs.iter().filter(|t|t.data.group_id==d.groups.active).map(|t|t.id).collect::<Vec<_>>();ids.iter().position(|&x|x==id).and_then(|i|if c==81{i.checked_sub(1)}else{Some(i+1)}).and_then(|i|ids.get(i).copied())};if let Some(target)=target{move_to(s,id,target)}}}
wrap_task!{struct DragTask{state:Weak<RefCell<Shell>>,source:u64,target:u64}impl Task{fn execute(&self){if let Some(s)=self.state.upgrade(){move_to(&s,self.source,self.target);activate(&s,self.source);}}}}
wrap_task!{struct PinTask{state:Weak<RefCell<Shell>>,id:u64}impl Task{fn execute(&self){if let Some(s)=self.state.upgrade(){activate(&s,self.id);command(&s,80);}}}}

const DISCARD:i32=83;
wrap_task!{struct TabAction{state:Weak<RefCell<Shell>>,id:u64,command:i32}impl Task{fn execute(&self){
    let Some(s)=self.state.upgrade() else{return};
    if self.command==group_data::MOVE {groups_ui::open(&s,Some(self.id));return}
    if self.command==DISCARD {
        discard_dialog::request(&s,self.id);
        return
    }
    if self.command==8 {close_tab(&s,self.id);return}
    activate(&s,self.id);
    if s.borrow().active==self.id {action(&s,self.command);}
}}}
wrap_menu_model_delegate!{struct TabMenu{state:State,id:u64}impl MenuModelDelegate{fn execute_command(&self,_model:Option<&mut MenuModel>,command:i32,_flags:EventFlags){let mut task=TabAction::new(Shared::downgrade(&self.state),self.id,command);post_task(ThreadId::UI,Some(&mut task));}}}
wrap_task!{struct ShowTabMenu{state:Weak<RefCell<Shell>>,id:u64,x:i32,y:i32}impl Task{fn execute(&self){let Some(s)=self.state.upgrade()else{return};let(w,pinned,unload)={let d=s.borrow();let Some(t)=d.tabs.iter().find(|t|t.id==self.id)else{return};(d.window.clone(),t.data.pinned,match can_discard(&d,self.id,true,None){Ok(_)|Err(DiscardError::NeedsConfirmation(_))=>Some(1),Err(DiscardError::Blocked(_))=>Some(0),_=>None})};let Some(w)=w else{return};let mut delegate=TabMenu::new(s.clone(),self.id);if let Some(mut menu)=menu_model_create(Some(&mut delegate)){for(c,label)in [(80,if pinned{"Открепить вкладку"}else{"Закрепить вкладку"}),(81,"Переместить влево"),(82,"Переместить вправо"),(group_data::MOVE,"Переместить в группу…"),(8,"Закрыть вкладку")]{menu.add_item(c,Some(&CefString::from(label)));}if let Some(enabled)=unload{menu.add_item(DISCARD,Some(&CefString::from("Выгрузить")));menu.set_enabled(DISCARD,enabled);}
let prefs=s.borrow().appearance.clone();
let (bg,fg,surface,_accent)=design::colors(&prefs);
for id in [80,81,82,group_data::MOVE,8,DISCARD] {
    if id==DISCARD && unload.is_none(){continue}
    menu.set_color(id,MenuColorType::BACKGROUND,bg);
    menu.set_color(id,MenuColorType::TEXT,fg);
    menu.set_color(id,MenuColorType::BACKGROUND_HOVERED,surface);
    menu.set_color(id,MenuColorType::TEXT_HOVERED,prefs.theme.ink());
    menu.set_font_list(id,Some(&CefString::from(prefs.theme.font())));
}
let r=w.client_area_bounds_in_screen();w.show_menu(Some(&mut menu),Some(&Point{x:r.x+self.x,y:r.y+self.y}),MenuAnchorPosition::TOPLEFT);}}}}
#[cfg(target_os="windows")]
mod native{
 use super::*;use std::ffi::c_void;
 type H=*mut c_void;type Proc=unsafe extern "system" fn(H,u32,usize,isize,usize,usize)->isize;
 #[link(name="comctl32")]unsafe extern "system"{fn SetWindowSubclass(w:H,p:Option<Proc>,id:usize,data:usize)->i32;fn DefSubclassProc(w:H,m:u32,a:usize,b:isize)->isize;fn RemoveWindowSubclass(w:H,p:Option<Proc>,id:usize)->i32;}
 #[link(name="user32")]unsafe extern "system"{fn SetCapture(w:H)->H;fn ReleaseCapture()->i32;}
 struct Hook{state:Weak<RefCell<Shell>>,down:Option<(u64,i32,i32)>,dragging:bool,last_target:Option<u64>}
 fn hit(s:&State,x:i32,y:i32)->Option<u64>{let d=s.try_borrow().ok()?;for t in &d.tabs{let r=t.button.parent_view()?.bounds();if t.button.is_drawn()!=0&&x>=r.x&&x<r.x+r.width&&y>=r.y&&y<r.y+r.height{return Some(t.id)}}None}
 unsafe extern "system" fn callback(w:H,m:u32,a:usize,b:isize,id:usize,data:usize)->isize{unsafe{
  let hook=&mut*(data as *mut Hook);
  if m==0x82{RemoveWindowSubclass(w,Some(callback),id);let result=DefSubclassProc(w,m,a,b);drop(Box::from_raw(data as *mut Hook));return result}
  if let Some(s)=hook.state.upgrade(){let x=(b as i16)as i32;let y=((b>>16)as i16)as i32;
   if m==0x201{hook.down=hit(&s,x,y).map(|id|(id,x,y));hook.dragging=false;hook.last_target=None;}
   if m==0x215{hook.down=None;hook.dragging=false;hook.last_target=None;}
   if m==0x200&&a&1!=0{if let Some((source,sx,sy))=hook.down{if hook.dragging||(x-sx).abs()+(y-sy).abs()>8{if !hook.dragging{hook.dragging=true;SetCapture(w);}if let Some(target)=hit(&s,x,y){if hook.last_target!=Some(target){hook.last_target=Some(target);let mut task=DragTask::new(hook.state.clone(),source,target);post_task(ThreadId::UI,Some(&mut task));}}}}}
   if m==0x202{let captured=hook.dragging;hook.dragging=false;hook.last_target=None;if let Some((source,sx,sy))=hook.down.take(){if (x-sx).abs()+(y-sy).abs()>8{if let Some(target)=hit(&s,x,y){let mut task=DragTask::new(hook.state.clone(),source,target);post_task(ThreadId::UI,Some(&mut task));}}}if captured{ReleaseCapture();}}
   // Context menu belongs to the hit tab and is created after the input callback.
   if m==0x205{if let Some(id)=hit(&s,x,y){let mut task=ShowTabMenu::new(hook.state.clone(),id,x,y);post_task(ThreadId::UI,Some(&mut task));return 0}}
  }DefSubclassProc(w,m,a,b)
 }}
 pub(super) fn install(s:&State,w:&Window){unsafe{let hook=Box::into_raw(Box::new(Hook{state:Shared::downgrade(s),down:None,dragging:false,last_target:None}));if SetWindowSubclass(w.window_handle().0.cast(),Some(callback),0x4d4159,hook as usize)==0{drop(Box::from_raw(hook));}}}
}
pub(super) fn install(s:&State,w:&Window){#[cfg(target_os="windows")]native::install(s,w);}
