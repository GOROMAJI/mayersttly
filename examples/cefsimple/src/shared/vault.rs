//! Native credential UI. Private windows never read the persistent vault.
use super::*;
#[path = "vault_store.rs"]
mod store;
use std::time::{Duration, Instant};
use store::Record;
use zeroize::Zeroizing;
#[derive(Clone)]
struct Target {
    tab: u64,
    url: String,
    browser: i32,
}
struct Pending {
    token: String,
    target: Target,
    fill: bool,
    created: Instant,
}
#[derive(Default)]
pub(super) struct Vault {
    records: Option<Vec<Record>>,
    selected: usize,
    page: usize,
    status: String,
    target: Option<Target>,
    pending: Option<Pending>,
    serial: u64,
    epoch: u64,
    last_used: Option<Instant>,
    dialog: Option<Window>,
    preview: Option<Preview>,
    fields: Vec<Textfield>,
}
#[derive(Clone, Copy)]
struct ImportStats {
    duplicates: usize,
    errors: usize,
}
impl ImportStats {
    fn preview(self, n: usize) -> String {
        format!("К добавлению {n} · дубликатов {} · ошибок {}", self.duplicates, self.errors)
    }
    fn finish(self, passwords: bool, n: usize) -> String {
        let kind = if passwords { "паролей" } else { "закладок" };
        format!("Импортировано {kind} — {n} · пропущено дубликатов — {} · ошибок — {}", self.duplicates, self.errors)
    }
}
enum Preview {
    Save(Option<Target>),
    Delete(usize),
    Passwords(Vec<Record>, ImportStats),
    Bookmarks(Vec<library::Entry>, ImportStats),
}
fn path(s: &Shell) -> PathBuf {
    s.profile.join("password-vault.dat")
}
fn visible(s:&State)->bool{let d=s.borrow();d.settings_ui.section==7&&d.tabs.iter().any(|t|t.id==d.active&&t.data.url==design::SETTINGS_URL)}
fn status(s: &State, text: &str) {
    s.borrow_mut().vault.status = text.into();
    if visible(s) {
        design::settings_section(s, 7);
    }
}
fn touch(s: &State) {
    let mut d = s.borrow_mut();
    d.vault.last_used = Some(Instant::now());
}
pub(super) fn lock(s: &State) {
    close_dialog(s);
    {
        let mut d = s.borrow_mut();
        d.vault.records = None;
        d.vault.pending = None;
        d.vault.target = None;
        d.vault.epoch += 1;
        d.vault.last_used = None;
        d.vault.status = "Хранилище заблокировано".into();
    }
    if s.borrow().window.is_some() && visible(s) {
        design::settings_section(s, 7);
    }
}
fn unlock(s: &State) {
    if s.borrow().private {
        status(s, "Хранилище недоступно в приватном окне");
        return;
    }
    let result = store::load(&path(&s.borrow()));
    match result {
        Ok(records) => {
            let mut d = s.borrow_mut();
            d.vault.records = Some(records);
            d.vault.selected = 0;
            d.vault.page = 0;
            d.vault.last_used = Some(Instant::now());
            d.vault.epoch += 1;
            let epoch = d.vault.epoch;
            d.vault.status = "DPAPI: открыто в этой учётной записи Windows".into();
            drop(d);
            let mut t = AutoLock::new(Shared::downgrade(s), epoch);
            post_delayed_task(ThreadId::UI, Some(&mut t), 30000);
        }
        Err(e) => s.borrow_mut().vault.status = e,
    }
    design::settings_section(s, 7);
}
wrap_task! {struct AutoLock{state:Weak<RefCell<Shell>>,epoch:u64}impl Task{fn execute(&self){let Some(s)=self.state.upgrade()else{return};let d=s.borrow();if d.window.is_none()||d.vault.epoch!=self.epoch||d.vault.records.is_none(){return}let expired=d.vault.last_used.map(|t|t.elapsed()>=Duration::from_secs(300)).unwrap_or(true);drop(d);if expired{lock(&s)}else{let mut t=AutoLock::new(self.state.clone(),self.epoch);post_delayed_task(ThreadId::UI,Some(&mut t),30000);}}}}
fn target(s: &State) -> Option<Target> {
    let d = s.borrow();
    let tab = d.tabs.iter().find(|t| t.id == d.active)?;
    let b = tab.view.as_ref()?.browser()?;
    let f = b.main_frame()?;
    let url = CefString::from(&f.url()).to_string();
    store::origin(&url)?;
    Some(Target {
        tab: tab.id,
        url,
        browser: b.identifier(),
    })
}
fn frame(s: &State, t: &Target) -> Option<Frame> {
    let d = s.borrow();
    let b = d
        .tabs
        .iter()
        .find(|x| x.id == t.tab)?
        .view
        .as_ref()?
        .browser()?;
    if b.identifier() != t.browser {
        return None;
    }
    let f = b.main_frame()?;
    (CefString::from(&f.url()).to_string() == t.url).then_some(f)
}
fn remember(s:&State){let settings={let d=s.borrow();d.tabs.iter().any(|t|t.id==d.active&&t.data.url==design::SETTINGS_URL)};if !settings{let t=target(s);s.borrow_mut().vault.target=t;}}
fn show(s: &State) {
    remember(s);
    design::show(s);
    design::settings_section(s, 7);
}
fn ready(s: &State) -> bool {
    if s.borrow().private {
        status(s, "Хранилище недоступно в приватном окне");
        false
    } else if s.borrow().vault.records.is_none() {
        show(s);
        status(s, "Сначала разблокируйте хранилище через Windows DPAPI");
        false
    } else {
        touch(s);
        true
    }
}
pub(super) fn command(s: &State, c: i32) {
    if s.borrow().private {
        if c == 66 {
            show(s)
        }
        return;
    }
    match c {
        9552 => check_leaks(s),
        66 => show(s),
        67 => unlock(s),
        68 => lock(s),
        69 => {
            if ready(s) {
                remember(s);
                open_dialog(s, Preview::Save(None));
            }
        }
        70 => request(s, false),
        71 => request(s, true),
        72 => {
            if ready(s) {
                let i = s.borrow().vault.selected;
                if s.borrow()
                    .vault
                    .records
                    .as_ref()
                    .map(|r| i < r.len())
                    .unwrap_or(false)
                {
                    open_dialog(s, Preview::Delete(i));
                }
            }
        }
        73 | 74 => {
            if c == 74 || ready(s) {
                if let Some(p) = pick_file(s, c == 73) {
                    import(s, &p, c == 73);
                }
            }
        }
        75 | 76 => {
            let mut d = s.borrow_mut();
            let len = d.vault.records.as_ref().map(Vec::len).unwrap_or(0);
            if c == 75 {
                d.vault.page = d.vault.page.saturating_sub(1)
            } else if (d.vault.page + 1) * 6 < len {
                d.vault.page += 1
            }
            drop(d);
            design::settings_section(s, 7)
        }
        77 => commit(s),
        78 => close_dialog(s),
        6000..=6005 => {
            let page = s.borrow().vault.page;
            s.borrow_mut().vault.selected = page * 6 + (c - 6000) as usize;
            touch(s);
            design::settings_section(s, 7)
        }
        _ => {}
    }
}
pub(super) fn settings(
    s: &State,
    body: &Panel,
    controls: &mut Vec<LabelButton>,
    labels: &mut Vec<(LabelButton, bool)>,
) {
    let d = s.borrow();
    let private = d.private;
    let unlocked = d.vault.records.is_some();
    let message = d.vault.status.clone();
    let items = d
        .vault
        .records
        .as_ref()
        .map(|r| {
            r.iter()
                .enumerate()
                .skip(d.vault.page * 6)
                .take(6)
                .map(|(i, r)| {
                    (
                        i,
                        format!(
                            "{} · {}{}",
                            r.origin,
                            r.username,
                            if i == d.vault.selected {
                                " · выбрано"
                            } else {
                                ""
                            }
                        ),
                    )
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    drop(d);
    if private {
        design::settings_label(s, body, "Пароли недоступны в приватном окне", false, labels);
        return;
    }
    design::settings_label(s, body, "Импорт из Chrome / Edge · закладки HTML и пароли CSV", false, labels);
    if !unlocked {
        design::settings_label(
            s,
            body,
            "Для импорта CSV разблокируйте хранилище паролей Windows DPAPI",
            false,
            labels,
        );
        actions(
            s,
            body,
            &[(67, "Разблокировать"), (74, "Импорт закладок HTML…")],
            controls,
        );
    } else {
        actions(
            s,
            body,
            &[(68, "Заблокировать"), (69, "Добавить пароль…")],
            controls,
        );
        actions(
            s,
            body,
            &[(70, "Сохранить из формы…"), (71, "Заполнить на сайте")],
            controls,
        );
        actions(
            s,
            body,
            &[(73, "Импорт паролей CSV…"), (74, "Импорт закладок HTML…")],
            controls,
        );
        actions(s,body,&[(9552,"Проверить утечки · HIBP")],controls);
        let list = panel_create(None).unwrap();
        list.set_to_box_layout(Some(&box_settings(false)));
        for (i, text) in &items {
            let mut d = Row::new(s.clone(), 6000 + (*i % 6) as i32);
            let b =
                label_button_create(Some(&mut d), Some(&CefString::from(text.as_str()))).unwrap();
            b.set_id(6000 + (*i % 6) as i32);
            b.set_accessible_name(Some(&CefString::from(text.as_str())));
            b.set_tooltip_text(Some(&CefString::from(text.as_str())));
            list.add_child_view(Some(&mut View::from(&b)));
            if let Some(l) = list.get_layout().and_then(|l| l.as_box_layout()) {
                l.set_flex_for_view(Some(&mut View::from(&b)), 0);
            }
            controls.push(b);
        }
        let scroll = scroll_view_create(None).unwrap();
        scroll.set_content_view(Some(&mut View::from(&list)));
        let holder = make_bar(72);
        holder.set_to_fill_layout();
        holder.add_child_view(Some(&mut View::from(&scroll)));
        body.add_child_view(Some(&mut View::from(&holder)));
        actions(
            s,
            body,
            &[(75, "←"), (76, "→"), (72, "Удалить выбранный…")],
            controls,
        );
    }
    if !message.is_empty() {
        design::settings_label(s, body, &message, false, labels);
    }
}
wrap_button_delegate! {struct Row{state:State,command:i32}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:360,height:30}}}impl ButtonDelegate{fn on_button_pressed(&self,_b:Option<&mut Button>){command(&self.state,self.command);}}}
fn request(s: &State, fill: bool) {
    remember(s);
    if !ready(s) {
        return;
    }
    let target = s.borrow().vault.target.clone();
    let Some(t) = target else {
        status(s, "Откройте HTTPS-сайт или localhost с формой входа");
        return;
    };
    let Some(f) = frame(s, &t) else {
        status(s, "Страница изменилась: выберите сайт заново");
        return;
    };
    let record = if fill {
        let d = s.borrow();
        d.vault
            .records
            .as_ref()
            .and_then(|r| r.get(d.vault.selected))
            .cloned()
    } else {
        None
    };
    if fill
        && record
            .as_ref()
            .map(|r| Some(&r.origin) != store::origin(&t.url).as_ref())
            .unwrap_or(true)
    {
        status(s, "Выберите запись с точным адресом этого сайта");
        return;
    }
    activate(s, t.tab);
    let token = {
        let mut d = s.borrow_mut();
        d.vault.serial += 1;
        format!("{}-{}", d.window_id, d.vault.serial)
    };
    let Some(mut m) = process_message_create(Some(&CefString::from("mayer.vault.request"))) else {
        return;
    };
    let Some(a) = m.argument_list() else { return };
    a.set_string(0, Some(&CefString::from(token.as_str())));
    a.set_string(1, Some(&CefString::from(t.url.as_str())));
    a.set_bool(2, fill.into());
    if let Some(r) = &record {
        a.set_string(3, Some(&CefString::from(r.username.as_str())));
        a.set_string(4, Some(&CefString::from(r.password.as_str())));
    }
    let mut d = s.borrow_mut();
    d.vault.pending = Some(Pending {
        token: token.clone(),
        target: t,
        fill,
        created: Instant::now(),
    });
    drop(d);
    f.send_process_message(ProcessId::RENDERER, Some(&mut m));
    let mut timeout = RequestTimeout::new(Shared::downgrade(s), token);
    post_delayed_task(ThreadId::UI, Some(&mut timeout), 10000);
}
wrap_task! {struct RequestTimeout{state:Weak<RefCell<Shell>>,token:String}impl Task{fn execute(&self){if let Some(s)=self.state.upgrade(){let pending=s.borrow().vault.pending.as_ref().map(|p|p.token==self.token).unwrap_or(false);if pending{s.borrow_mut().vault.pending=None;status(&s,"Форма не ответила или страница изменилась");}}}}}
#[derive(Deserialize)]
struct Captured {
    username: String,
    password: String,
}
impl Drop for Captured {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.username.zeroize();
        self.password.zeroize();
    }
}
pub(super) fn reply(
    s: &State,
    id: u64,
    browser: Option<&mut Browser>,
    f: Option<&mut Frame>,
    source: ProcessId,
    message: Option<&mut ProcessMessage>,
) -> i32 {
    let (Some(b), Some(f), Some(m)) = (browser, f, message) else {
        return 0;
    };
    if source != ProcessId::RENDERER
        || f.is_main() == 0
        || CefString::from(&m.name()).to_string() != "mayer.vault.reply"
    {
        return 0;
    }
    if s.borrow().private || s.borrow().vault.records.is_none() {
        return 1;
    }
    let Some(a) = m.argument_list() else { return 1 };
    let token = CefString::from(&a.string(0)).to_string();
    let ok = s
        .borrow()
        .vault
        .pending
        .as_ref()
        .map(|p| {
            p.token == token
                && p.target.tab == id
                && p.target.browser == b.identifier()
                && p.target.url == CefString::from(&f.url()).to_string()
                && p.created.elapsed() < Duration::from_secs(10)
        })
        .unwrap_or(false);
    if !ok {
        return 1;
    }
    let pending = s.borrow_mut().vault.pending.take().unwrap();
    let value = Zeroizing::new(CefString::from(&a.string(1)).to_string());
    if value.len() > 16384 {
        status(s, "Некорректный ответ формы");
        return 1;
    }
    if pending.fill {
        status(
            s,
            if value.as_str() == "filled" {
                "Заполнено. Форма не отправлена."
            } else {
                "Не найдена однозначная безопасная форма входа"
            },
        );
    } else if let Ok(c) = serde_json::from_str::<Captured>(&value) {
        let r = Record {
            origin: store::origin(&pending.target.url).unwrap_or_default(),
            username: c.username.clone(),
            password: c.password.clone(),
        };
        if store::valid(&r) {
            open_dialog(s, Preview::Save(Some(pending.target)));
            let fields = s.borrow().vault.fields.clone();
            if fields.len() == 3 {
                diagnostics::hit::cef_set_text_count();fields[0].set_text(Some(&CefString::from(r.origin.as_str())));
                diagnostics::hit::cef_set_text_count();fields[1].set_text(Some(&CefString::from(r.username.as_str())));
                diagnostics::hit::cef_set_text_count();fields[2].set_text(Some(&CefString::from(r.password.as_str())));
            }
        }
    } else {
        status(s, "Не найдена однозначная безопасная форма с паролем");
    }
    1
}
pub(super) fn close_dialog(s: &State) {
    let (fields, w) = {
        let mut d = s.borrow_mut();
        d.vault.preview = None;
        (std::mem::take(&mut d.vault.fields), d.vault.dialog.take())
    };
    for f in fields {
        diagnostics::hit::cef_set_text_count();f.set_text(Some(&CefString::from("")));
    }
    if let Some(w) = w {
        w.close();
    }
}
fn open_dialog(s: &State, preview: Preview) {
    close_dialog(s);
    s.borrow_mut().vault.preview = Some(preview);
    let mut d = VaultDialog::new(s.clone());
    window_create_top_level(Some(&mut d));
}
wrap_window_delegate! {struct VaultDialog{state:State}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:700,height:416}}}impl PanelDelegate{}impl WindowDelegate{fn parent_window(&self,_w:Option<&mut Window>,is_menu:Option<&mut i32>,can_activate:Option<&mut i32>)->Option<Window>{if let Some(v)=is_menu{*v=0}if let Some(v)=can_activate{*v=1}self.state.borrow().window.clone()}fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}fn can_close(&self,_w:Option<&mut Window>)->i32{let fields=self.state.borrow().vault.fields.clone();for f in fields{diagnostics::hit::cef_set_text_count();f.set_text(Some(&CefString::from("")));}1}fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}fn on_window_created(&self,window:Option<&mut Window>){let Some(w)=window else{return};design::window_icon(w);design::window_frame(w,&self.state.borrow().appearance);self.state.borrow_mut().vault.dialog=Some(w.clone());design::window_icon(w);w.set_title(Some(&CefString::from("Пароли и импорт — Mayersttly")));let root=w.set_to_box_layout(Some(&box_settings(false))).unwrap();let p=make_bar(0);p.set_to_box_layout(Some(&box_settings(false)));w.add_child_view(Some(&mut View::from(&p)));root.set_flex_for_view(Some(&mut View::from(&p)),1);let mut controls=vec![];let mut labels=vec![];let d=self.state.borrow();let save=matches!(d.vault.preview,Some(Preview::Save(_)));let text=match d.vault.preview.as_ref(){Some(Preview::Save(_))=>"Сохранить / обновить пароль для этого сайта?".into(),Some(Preview::Delete(i))=>d.vault.records.as_ref().and_then(|r|r.get(*i)).map(|r|format!("Удалить запись: {} · {}?",r.origin,r.username)).unwrap_or_default(),Some(Preview::Passwords(r,n))=>n.preview(r.len()),Some(Preview::Bookmarks(r,n))=>n.preview(r.len()),_=>String::new()};drop(d);design::settings_label(&self.state,&p,&text,false,&mut labels);if save{let mut fields=vec![];for label in ["HTTPS-адрес сайта","Имя пользователя","Пароль"]{let row=make_bar(44);let f=textfield_create(None).unwrap();f.set_accessible_name(Some(&CefString::from(label)));f.set_placeholder_text(Some(&CefString::from(label)));if label=="Пароль"{f.set_password_input(1);}row.add_child_view(Some(&mut View::from(&f)));if let Some(l)=row.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&f)),1);}p.add_child_view(Some(&mut View::from(&row)));fields.push(f);}if let Some(o)=self.state.borrow().vault.target.as_ref().and_then(|t|store::origin(&t.url)){diagnostics::hit::cef_set_text_count();fields[0].set_text(Some(&CefString::from(o.as_str())));}generator(&self.state,&p,&fields[2],&mut controls);self.state.borrow_mut().vault.fields=fields;}else{if matches!(self.state.borrow().vault.preview,Some(Preview::Passwords(_, _))){
for line in ["Файл содержит пароли в открытом виде.","Пароли защищаются Windows DPAPI. Существующие записи сохраняются.","После проверки импорта удалите исходный CSV."] {
    design::settings_label(&self.state,&p,line,false,&mut labels);
}
}else{design::settings_label(&self.state,&p,"Изменения применятся только после подтверждения.",false,&mut labels);}}design::settings_actions(&self.state,&p,&[(78,"Отмена"),(77,"Подтвердить")],&mut controls);design::paint(&View::from(&p),&self.state.borrow().appearance);w.set_background_color(design::colors(&self.state.borrow().appearance).0);w.set_accelerator(78,27,0,0,0,1);w.show();if let Some(b)=controls.first(){b.request_focus();}}fn on_accelerator(&self,_w:Option<&mut Window>,id:i32)->i32{if id==78{close_dialog(&self.state);1}else{0}}fn on_window_destroyed(&self,w:Option<&mut Window>){let same=if let(Some(old),Some(w))=(self.state.borrow().vault.dialog.clone(),w){old.is_same(Some(&mut View::from(&*w)))!=0}else{false};if same{let mut d=self.state.borrow_mut();for f in std::mem::take(&mut d.vault.fields){diagnostics::hit::cef_set_text_count();f.set_text(Some(&CefString::from("")));}d.vault.preview=None;d.vault.dialog=None;}}}}
fn commit(s: &State) {
    let preview = s.borrow_mut().vault.preview.take();
    let Some(preview) = preview else { return };
    let importing = matches!(&preview, Preview::Passwords(..) | Preview::Bookmarks(..));
    let mut message = String::new();
    let result = (|| -> Result<(), String> {
        if s.borrow().private {
            return Err("Недоступно в приватном окне".into());
        }
        match preview {
            Preview::Bookmarks(entries, mut stats) => {
                let old = s.borrow().library.data.bookmarks.clone();
                let mut new = old.clone();
                for e in entries {
                    if new.lookup(&e.url).is_none() {
                        if new.len() >= 2000 {
                            return Err("Лимит 2000 закладок: импорт отменён".into());
                        }
                        new.push(e);
                    } else { stats.duplicates += 1; }
                }
                let count = new.len() - old.len();
                message = stats.finish(false, count);
                if count == 0 {
                    diagnostics::import_result(0, 0, stats.errors);
                    return Ok(());
                }
                s.borrow_mut().library.data.bookmarks = new;
                let saved = save(&s.borrow());
                if let Err(e) = saved {
                    s.borrow_mut().library.data.bookmarks = old;
                    return Err(e);
                }
                diagnostics::import_result(count, 0, stats.errors);
                dirty(s);
            }
            other => {
                let mut imported = None;
                if s.borrow().vault.records.is_none() {
                    return Err("Хранилище заблокировано".into());
                }
                let next = match other {
                    Preview::Save(t) => {
                        if let Some(t) = t {
                            if frame(s, &t).is_none() {
                                return Err("Страница изменилась: пароль не сохранён".into());
                            }
                        }
                        let fields = s.borrow().vault.fields.clone();
                        if fields.len() != 3 {
                            return Err("Нет полей записи".into());
                        }
                        let origin = store::origin(&CefString::from(&fields[0].text()).to_string())
                            .ok_or("Требуется HTTPS-адрес либо localhost")?;
                        let r = Record {
                            origin,
                            username: CefString::from(&fields[1].text()).to_string(),
                            password: CefString::from(&fields[2].text()).to_string(),
                        };
                        if !store::valid(&r) {
                            return Err("Пустой или слишком длинный пароль / логин".into());
                        }
                        store::merged(s.borrow().vault.records.as_ref().unwrap(), &[r])?
                    }
                    Preview::Delete(i) => {
                        let mut next = s.borrow().vault.records.as_ref().unwrap().clone();
                        if i >= next.len() {
                            return Err("Запись уже удалена".into());
                        }
                        next.remove(i);
                        next
                    }
                    Preview::Passwords(records, mut stats) => {
                        let d = s.borrow();
                        let base = d.vault.records.as_ref().unwrap();
                        let fresh = store::fresh_passwords(base, &records);
                        stats.duplicates += records.len() - fresh.len();
                        message = stats.finish(true, fresh.len());
                        if fresh.is_empty() {
                            diagnostics::import_result(0, 0, stats.errors);
                            return Ok(());
                        }
                        imported = Some((fresh.len(), stats.errors));
                        store::merged(base, &fresh)?
                    }
                    _ => unreachable!(),
                };
                store::save(&path(&s.borrow()), &next)?;
                if let Some((count, errors)) = imported {
                    diagnostics::import_result(0, count, errors);
                }
                let mut d = s.borrow_mut();
                d.vault.records = Some(next);
                d.vault.selected = 0;
                d.vault.page = 0;
                d.vault.last_used = Some(Instant::now());
            }
        }
        Ok(())
    })();
    close_dialog(s);
    status(
        s,
        match result {
            Ok(()) if importing => &message,
            Ok(()) => "Изменения сохранены",
            Err(ref e) => {
                if importing { diagnostics::import_result(0, 0, 1); }
                e
            },
        },
    );
    library::update(s);
}
#[cfg(windows)]
fn pick_file(s: &State, passwords: bool) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut filename = vec![0u16; 32768];
    let filter = if passwords {
        "CSV UTF-8\0*.csv\0\0"
    } else {
        "Закладки HTML\0*.html;*.htm\0\0"
    }
    .encode_utf16()
    .collect::<Vec<_>>();
    let owner = s
        .borrow()
        .window
        .as_ref()
        .map(|w| w.window_handle().0)
        .unwrap_or(std::ptr::null_mut());
    let mut args = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as *mut _,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: filename.as_mut_ptr(),
        nMaxFile: filename.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut args) } == 0 {
        return None;
    }
    let len = filename.iter().position(|v| *v == 0)?;
    Some(PathBuf::from(String::from_utf16_lossy(&filename[..len])))
}
#[cfg(not(windows))]
fn pick_file(_s: &State, _passwords: bool) -> Option<PathBuf> {
    None
}
pub(super) fn import(s: &State, path: &std::path::Path, passwords: bool) {
    if s.borrow().private {
        return;
    }
    if passwords && !ready(s) {
        return;
    }
    let result = (|| -> Result<Preview, String> {
        let input = store::read_import(path)?;
        let format = |e: String| format!("Неверный формат файла. {e}");
        let d = s.borrow();
        if passwords {
            let (rows, errors) = store::passwords(&input).map_err(format)?;
            let base = d.vault.records.as_ref().ok_or("Хранилище заблокировано")?;
            let fresh = store::fresh_passwords(base, &rows);
            let duplicates = rows.len() - fresh.len();
            Ok(Preview::Passwords(fresh, ImportStats { duplicates, errors }))
        } else {
            let (rows, errors) = store::bookmarks(&input).map_err(format)?;
            let fresh = store::fresh_bookmarks(&rows, |url| d.library.data.bookmarks.lookup(url).is_some());
            let duplicates = rows.len() - fresh.len();
            Ok(Preview::Bookmarks(fresh, ImportStats { duplicates, errors }))
        }
    })();
    match result {
        Ok(p) => {
            touch(s);
            open_dialog(s, p)
        }
        Err(e) => {
            diagnostics::import_result(0, 0, 1);
            status(s, &e);
        }
    }
}
pub(super) fn diagnostic(s: &Shell) -> serde_json::Value {
    serde_json::json!({"unlocked":s.vault.records.is_some(),"count":s.vault.records.as_ref().map(Vec::len),"selected":s.vault.selected,"status":s.vault.status,"dialog":s.vault.dialog.is_some(),"pending":s.vault.pending.is_some()})
}

fn actions(s: &State, body: &Panel, items: &[(i32, &str)], controls: &mut Vec<LabelButton>) {
    let row = make_bar(36);
    for (c, t) in items {
        let mut d = VaultAction::new(s.clone(), *c);
        let b = label_button_create(Some(&mut d), Some(&CefString::from(*t))).unwrap();
        b.set_id(*c);
        b.set_accessible_name(Some(&CefString::from(*t)));
        row.add_child_view(Some(&mut View::from(&b)));
        controls.push(b);
    }
    body.add_child_view(Some(&mut View::from(&row)));
}
wrap_button_delegate! {struct VaultAction{state:State,command:i32}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:if self.command==75||self.command==76{48}else{210},height:26}}}impl ButtonDelegate{fn on_button_pressed(&self,_b:Option<&mut Button>){command(&self.state,self.command);}}}

// Called only by the explicit isolated UI-check harness; never exposed to pages.
pub(super) fn expire_for_check(s:&State){let epoch={let mut d=s.borrow_mut();d.vault.last_used=Some(Instant::now()-Duration::from_secs(301));d.vault.epoch};let task=AutoLock::new(Shared::downgrade(s),epoch);task.execute();}
pub(super) fn fields_for_check(s:&State,username:&str,password:&str){let fields=s.borrow().vault.fields.clone();if fields.len()==3{diagnostics::hit::cef_set_text_count();fields[1].set_text(Some(&CefString::from(username)));diagnostics::hit::cef_set_text_count();fields[2].set_text(Some(&CefString::from(password)));}}

#[cfg(test)]
#[test]
fn import_summary_distinguishes_errors() {
    let stats = ImportStats { duplicates: 2, errors: 3 };
    assert_eq!(stats.finish(true, 1), "Импортировано паролей — 1 · пропущено дубликатов — 2 · ошибок — 3");
    assert!(stats.finish(false, 0).starts_with("Импортировано закладок — 0"));
}


#[path="hibp_net.rs"]mod hibp_net;
wrap_button_delegate!{struct MakeSecret{length:Textfield,output:Textfield,mode:Shared<std::cell::Cell<usize>>,toggle:bool}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:218,height:32}}}impl ButtonDelegate{
 fn on_button_pressed(&self,b:Option<&mut Button>){
 if self.toggle{let n=(self.mode.get()+1)%4;self.mode.set(n);if let Some(b)=b.and_then(|b|b.as_label_button()){label_text(&b,SETS[n])}return}
 let n=CefString::from(&self.length.text()).to_string().parse().unwrap_or(0);
 if let Some(value)=wave_data::generate(n,self.mode.get()){
 let pass=Zeroizing::new(value);self.output.set_text(Some(&CefString::from(pass.as_str())));diagnostics::hit::password_generated_count();
 }else{self.length.set_text(Some(&CefString::from("")));self.length.request_focus();}
 }
}}
const SETS:[&str;4]=["Буквы","Буквы + 0–9","Буквы + !#","Буквы + 0–9 + !#"];
fn generator(s:&State,p:&Panel,output:&Textfield,controls:&mut Vec<LabelButton>){
 let row=make_bar(42);let Some(field)=textfield_create(None)else{return};
 field.set_text(Some(&CefString::from("20")));field.set_placeholder_text(Some(&CefString::from("Длина 8–64")));field.set_accessible_name(Some(&CefString::from("Длина пароля от 8 до 64")));
 row.add_child_view(Some(&mut View::from(&field)));if let Some(layout)=row.get_layout().and_then(|l|l.as_box_layout()){layout.set_flex_for_view(Some(&mut View::from(&field)),1)}
 let mode=Shared::new(std::cell::Cell::new(3));
 for (toggle,name) in [(true,SETS[3]),(false,"Сгенерировать пароль")]{
 let mut d=MakeSecret::new(field.clone(),output.clone(),mode.clone(),toggle);
 if let Some(b)=label_button_create(Some(&mut d),Some(&CefString::from(name))){design::button(&b,&s.borrow().appearance,!toggle);row.add_child_view(Some(&mut View::from(&b)));controls.push(b)}
 }
 p.add_child_view(Some(&mut View::from(&row)));
}
type CheckRx=Shared<std::sync::mpsc::Receiver<Option<u64>>>;
wrap_task!{struct CheckResult{state:Weak<RefCell<Shell>>,epoch:u64,index:usize,rx:CheckRx}impl Task{fn execute(&self){
 let Some(s)=self.state.upgrade()else{return};
 {let d=s.borrow();if d.closing||d.vault.epoch!=self.epoch||d.vault.records.is_none()||d.vault.selected!=self.index{return}}
 match self.rx.try_recv(){
 Ok(Some(0))=>status(&s,"HIBP: пароль не найден в базе утечек"),
 Ok(Some(n))=>status(&s,&format!("HIBP: пароль встречается в базе утечек {n} раз. Смените его.")),
 Err(std::sync::mpsc::TryRecvError::Empty)=>{let mut t=CheckResult::new(self.state.clone(),self.epoch,self.index,self.rx.clone());post_delayed_task(ThreadId::UI,Some(&mut t),250);}
 _=>status(&s,"HIBP: проверка не выполнена. Проверьте соединение.")
 }
}}}
fn check_leaks(s:&State){
 if !ready(s){return}
 let (range,epoch,index)={let d=s.borrow();(d.vault.records.as_ref().and_then(|r|r.get(d.vault.selected)).and_then(|r|wave_data::range(&r.password)),d.vault.epoch,d.vault.selected)};
 let Some((path,suffix))=range else{status(s,"Выберите сохранённый пароль");return};
 status(s,"HIBP: проверка выбранной записи…");diagnostics::hit::hibp_check_count();
 let (tx,rx)=std::sync::mpsc::channel();
 std::thread::spawn(move||{let suffix=Zeroizing::new(suffix);let result=hibp_net::get(&path);let _=tx.send(wave_data::matches_hibp(&suffix,result.as_deref().ok()));});
 let mut t=CheckResult::new(Shared::downgrade(s),epoch,index,Shared::new(rx));post_delayed_task(ThreadId::UI,Some(&mut t),200);
}