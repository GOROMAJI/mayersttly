//! Main-window subclass dedicated to the visible resource list.
use super::*;
use row_drag::Drag;
use std::ffi::c_void;
type H = *mut c_void;
type Proc = unsafe extern "system" fn(H, u32, usize, isize, usize, usize) -> isize;
#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(w: H, p: Option<Proc>, id: usize, data: usize) -> i32;
    fn DefSubclassProc(w: H, m: u32, a: usize, b: isize) -> isize;
    fn RemoveWindowSubclass(w: H, p: Option<Proc>, id: usize) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn SetCapture(w: H) -> H;
    fn GetCapture() -> H;
    fn ReleaseCapture() -> i32;
    fn GetDpiForWindow(w: H) -> u32;
}
struct Hook {
    state: Weak<RefCell<Shell>>,
    drag: Cell<Option<Drag>>,
}
fn hit(s: &State, x: i32, y: i32) -> Option<u64> {
    let d = s.try_borrow().ok()?;
    let dock = d.resource_panel.as_ref()?;
    if dock.draft.is_some() || dock.dashboard.is_drawn() == 0 {
        return None;
    }
    // CEF 158 Rust bindings clone the Point input without copying it back.
    // Compare screen DIP rectangles, including the scroll viewport clip.
    let origin = d.window.as_ref()?.client_area_bounds_in_screen();
    let (x, y) = (x + origin.x, y + origin.y);
    let inside = |v: View| {
        let r = v.bounds_in_screen();
        x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
    };
    if !inside(View::from(&dock.dashboard)) {
        return None;
    }
    dock.rows
        .iter()
        .find(|r| {
            r.bar.is_drawn() != 0 && inside(View::from(&r.bar)) && !inside(View::from(&r.action))
        })
        .map(|r| r.id.get())
}
fn mark(s: &State, value: Option<(u64, Option<u64>)>) {
    let changed = s
        .try_borrow()
        .ok()
        .and_then(|d| {
            d.resource_panel
                .as_ref()
                .map(|p| p.highlight.replace(value) != value)
        })
        .unwrap_or(false);
    if changed {
        invalidate(s, |u| u.layout = true);
    }
}
wrap_task! {struct DropRow{state:Weak<RefCell<Shell>>,source:u64,target:u64}impl Task{fn execute(&self){
 let Some(s)=self.state.upgrade()else{return};
 let index=||s.borrow().tabs.iter().position(|t|t.id==self.source);
 let old=index();
 if s.borrow().resource_panel.is_some(){tabs::move_to(&s,self.source,self.target);}
 if old!=index(){diagnostics::hit::resource_panel_drag_complete_count();}
 else{diagnostics::hit::resource_panel_drag_cancel_count();}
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
            drop(Box::from_raw(data as *mut Hook));
            return DefSubclassProc(w, m, a, b);
        }
        if !matches!(m, 0x201 | 0x202 | 0x200 | 0x215 | 0x1f | 0x100) {
            return DefSubclassProc(w, m, a, b);
        }
        let hook = &*(data as *const Hook);
        if (m == 0x201 || hook.drag.get().is_some())
            && let Some(s) = hook.state.upgrade()
        {
            let dpi = GetDpiForWindow(w).max(1) as i32;
            let x = (b as i16 as i32) * 96 / dpi;
            let y = ((b >> 16) as i16 as i32) * 96 / dpi;
            if m == 0x201
                && let Some(source) = hit(&s, x, y)
            {
                hook.drag.set(Some(Drag::new(source, x, y)));
                SetCapture(w);
                return 0;
            }
            if let Some(mut drag) = hook.drag.get() {
                if m == 0x200 && a & 1 != 0 {
                    if drag.advance(x, y) {
                        diagnostics::hit::resource_panel_drag_start_count();
                    }
                    hook.drag.set(Some(drag));
                    if drag.active {
                        let target = allowed(&s, drag, x, y);
                        mark(&s, Some((drag.source, target)));
                    }
                    return 0;
                }
                // Windows may synthesize a move during layout. Capture loss,
                // CancelMode and Escape explicitly terminate the gesture.
                if m == 0x200 && GetCapture() == w {
                    return 0;
                }
                if matches!(m, 0x202 | 0x215 | 0x1f | 0x200) || (m == 0x100 && a == 27) {
                    hook.drag.set(None);
                    if drag.active {
                        mark(&s, None);
                        if m == 0x202
                            && let Some(target) = allowed(&s, drag, x, y)
                        {
                            let mut task = DropRow::new(Shared::downgrade(&s), drag.source, target);
                            post_task(ThreadId::UI, Some(&mut task));
                        } else {
                            diagnostics::hit::resource_panel_drag_cancel_count();
                        }
                    }
                    if m != 0x215 && GetCapture() == w {
                        ReleaseCapture();
                    }
                    if m != 0x215 && m != 0x1f {
                        return 0;
                    }
                }
            }
        }
        DefSubclassProc(w, m, a, b)
    }
}
fn allowed(s: &State, drag: Drag, x: i32, y: i32) -> Option<u64> {
    let target = hit(s, x, y);
    let d = s.try_borrow().ok()?;
    drag.target(target, d.tabs.iter().map(|t| (t.id, t.data.pinned)))
}
pub(super) fn install(s: &State, w: &Window) {
    unsafe {
        let hook = Box::into_raw(Box::new(Hook {
            state: Shared::downgrade(s),
            drag: Cell::new(None),
        }));
        if SetWindowSubclass(
            w.window_handle().0.cast(),
            Some(callback),
            0x4d5250,
            hook as usize,
        ) == 0
        {
            drop(Box::from_raw(hook));
        }
    }
}
