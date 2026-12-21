use super::*;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use updates::{CURRENT, Release};

enum Event {
    Checked(Result<Release, &'static str>),
    Download(Result<updates::Ready, &'static str>),
}
#[derive(Default)]
pub(super) struct Updater {
    button: Option<LabelButton>,
    offer: Option<Release>,
    rx: Option<Receiver<Event>>,
    setup: Option<std::process::Child>,
    count: u64,
    downloaded: bool,
    installed: bool,
    message: &'static str,
    retry_after: u64,
    timer: u64,
}
impl Updater {
    fn busy(&self) -> bool {
        self.rx.is_some() || self.setup.is_some()
    }
    pub(super) fn publish(&self, out: &mut serde_json::Value, p: &lite_home::Preferences) {
        diagnostics::update_status(
            out,
            self.count,
            self.offer.as_ref().map(|r| r.version.as_str()),
            self.downloaded,
            self.installed,
            p.update_last_check,
            &p.update_skipped_version,
        );
    }
    fn start(&mut self, job: impl FnOnce() -> Event + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let _ = std::thread::Builder::new()
            .name("release-check".into())
            .spawn(move || {
                let _ = tx.send(job());
            });
    }
    fn error(&mut self, profile: &std::path::Path, msg: &'static str) {
        self.message = msg;
        updates::log(profile, msg);
    }
    fn apply(&mut self, event: Event, profile: &std::path::Path, p: &lite_home::Preferences) {
        match event {
            Event::Checked(Ok(r)) => {
                self.offer = r.available(CURRENT, &p.update_skipped_version).then_some(r);
                self.downloaded = false;
                self.message = "";
                let file = profile.join("release-cache.json");
                if let Some(r) = &self.offer {
                    if let Ok(data) = serde_json::to_vec(r) {
                        let _ = fs::write(file, data);
                    }
                } else {
                    let _ = fs::remove_file(file);
                }
            }
            Event::Checked(Err(msg)) | Event::Download(Err(msg)) => self.error(profile, msg),
            Event::Download(Ok(ready)) => {
                self.downloaded = true;
                let Some(r) = &self.offer else { return };
                let Ok(()) = fs::write(profile.join("update-target"), &r.version) else {
                    self.error(profile, "Не удалось сохранить статус установки");
                    return;
                };

                // The installer handles files in use and offers a normal browser restart.
                // Keep the verified file locked against writes/deletion through CreateProcess.
                let mut cmd = std::process::Command::new(&ready.file);
                cmd.current_dir(&ready.dir);
                if let Some(app) = ready
                    .dir
                    .parent()
                    .filter(|d| d.join("unins000.exe").is_file())
                {
                    cmd.arg(format!("/DIR={}", app.display()));
                }
                let launched = cmd.spawn();
                drop(ready.guard);
                match launched {
                    Ok(child) => {
                        self.setup = Some(child);
                        self.message = "Закройте браузер и завершите установку в мастере.";
                    }
                    Err(_) => {
                        let _ = fs::remove_file(profile.join("update-target"));
                        self.error(profile, "Не удалось запустить мастер установки");
                    }
                }
            }
        }
    }
}

fn save(d: &mut Shell, next: lite_home::Preferences) -> bool {
    if d.private
        || serde_json::to_vec_pretty(&next).map_or(true, |v| v.len() >= 4096)
        || lite_home::save(&d.profile, &next).is_err()
    {
        d.updates
            .error(&d.profile, "Не удалось сохранить настройки обновления");
        return false;
    }
    d.appearance = next;
    true
}
fn schedule(s: &State, delay: i64) {
    let id = {
        let mut d = s.borrow_mut();
        d.updates.timer += 1;
        d.updates.timer
    };
    let mut task = UpdateTick::new(Shared::downgrade(s), id);
    post_delayed_task(ThreadId::UI, Some(&mut task), delay);
}
pub(super) fn install(s: &State, bar: &Panel) {
    if s.borrow().private {
        return;
    }
    let mut delegate = Control::new(s.clone(), 7920);
    let Some(b) = label_button_create(Some(&mut delegate), Some(&CefString::from("↓ Новая")))
    else {
        return;
    };
    b.set_id(7920);
    b.set_visible(0);
    b.set_accessible_name(Some(&CefString::from("Обновление MayerSttly")));
    bar.add_child_view(Some(&mut View::from(&b)));
    {
        let mut d = s.borrow_mut();
        design::button(&b, &d.appearance, false);
        d.updates.button = Some(b);
        let cache = d.profile.join("release-cache.json");
        if fs::metadata(&cache).is_ok_and(|m| m.len() < 16384) {
            d.updates.offer = fs::read(cache)
                .ok()
                .and_then(|v| serde_json::from_slice::<Release>(&v).ok())
                .filter(|r| {
                    r.available(CURRENT, &d.appearance.update_skipped_version)
                        && r.notes.len() <= 4
                        && r.notes.iter().all(|n| n.chars().count() <= 72)
                });
        }
        let marker = d.profile.join("update-target");
        d.updates.installed = fs::read_to_string(&marker).is_ok_and(|v| v == CURRENT);
        if d.updates.installed {
            let _ = fs::remove_file(marker);
        }
    }
    schedule(s, 1200);
}
fn refresh_button(s: &State) {
    let (b, show, text, tip) = {
        let d = s.borrow();
        let u = &d.updates;
        let Some(b) = u.button.clone() else { return };
        (
            b,
            u.offer.is_some(),
            if u.setup.is_some() {
                "Мастер"
            } else if u.rx.is_some() {
                "↓ …"
            } else if !u.message.is_empty() {
                "↓ Статус"
            } else {
                "↓ Новая"
            },
            if u.message.is_empty() {
                "Доступно обновление MayerSttly"
            } else {
                u.message
            },
        )
    };
    label_text(&b, text);
    b.set_tooltip_text(Some(&CefString::from(tip)));
    b.set_visible(show.into());
    layout(s);
}
wrap_task! {struct UpdateTick{state:Weak<RefCell<Shell>>,id:u64}impl Task{
 fn execute(&self){
  let Some(s)=self.state.upgrade() else{return};
  let (busy,changed)={
   let mut d=s.borrow_mut();
   if d.closing||d.private||d.window.is_none()||d.updates.timer!=self.id{return}
   let mut changed=false;
   let profile=d.profile.clone();
   let done=d.updates.rx.as_ref().map(|r|r.try_recv());
   if let Some(result)=done{
    if !matches!(result,Err(TryRecvError::Empty)){
        d.updates.rx=None;
        let prefs=d.appearance.clone();
        let event=result.unwrap_or(Event::Checked(Err("Поток обновления остановлен")));
        d.updates.apply(event,&profile,&prefs);
        changed=true;
    }
   }
   if let Some(proc)=d.updates.setup.as_mut(){
    let result=proc.try_wait();
    if !matches!(result,Ok(None)){
        d.updates.setup=None;
        if matches!(result,Ok(Some(status)) if status.success()){
            d.updates.message="Мастер завершён. Перезапустите браузер.";
        }else{
            let _=fs::remove_file(profile.join("update-target"));
            d.updates.error(&profile,"Установка отменена или завершилась ошибкой");
        }
        changed=true;
    }
   }
   let now=updates::now();
   if !d.updates.busy()&&now>=d.updates.retry_after&&updates::due(now,d.appearance.update_last_check){
    let mut next=d.appearance.clone();
    next.update_last_check=now;
    if save(&mut d,next){
        d.updates.count+=1;
        d.updates.start(||Event::Checked(updates::check()));
    }else{d.updates.retry_after=now+updates::DAY;}
    changed=true;
   }
   (d.updates.busy(),changed||d.updates.button.as_ref().is_some_and(|b|(b.is_visible()!=0)!=d.updates.offer.is_some()))
  };
  if changed{refresh_button(&s);}
  schedule(&s,if busy{500}else{60000});
 }
}}
pub(super) fn open(s: &State) {
    let d = s.borrow();
    let Some(r) = d.updates.offer.clone() else {
        return;
    };
    let busy = d.updates.busy();
    let status = d.updates.message.to_owned();
    drop(d);
    let mut delegate = UpdateWindow::new(s.clone(), r, busy, status);
    window_create_top_level(Some(&mut delegate));
}
wrap_button_delegate! {struct UpdateChoice{state:Weak<RefCell<Shell>>,version:String,id:i32}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:218,height:42}}}
impl ButtonDelegate{
 fn on_button_pressed(&self,b:Option<&mut Button>){
  let Some(w)=b.and_then(|b|b.window()) else{return};
  w.close();
  let Some(s)=self.state.upgrade() else{return};
  if updates::later(self.id){return}
  {
    let mut d=s.borrow_mut();
    if d.private||d.closing||d.updates.busy(){return}
    let Some(r)=d.updates.offer.clone().filter(|r|r.version==self.version) else{return};
    if self.id==2{
        let mut p=d.appearance.clone();p.update_skipped_version=r.version;
        if save(&mut d,p){d.updates.offer=None;let _=fs::remove_file(d.profile.join("release-cache.json"));}
    }else{
        d.updates.message="Скачивание и проверка SHA-256…";
        d.updates.downloaded=false;
        d.updates.start(move||Event::Download(updates::download(&r)));
    }
  }
  refresh_button(&s);
  schedule(&s,250);
 }
}}
wrap_window_delegate! {struct UpdateWindow{state:State,release:Release,busy:bool,status:String}
impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:780,height:560}}}
impl PanelDelegate{}
impl WindowDelegate{
 fn parent_window(&self,_w:Option<&mut Window>,menu:Option<&mut i32>,activate:Option<&mut i32>)->Option<Window>{
  if let Some(v)=menu{*v=0}if let Some(v)=activate{*v=1}self.state.borrow().window.clone()
 }
 fn is_window_modal_dialog(&self,_w:Option<&mut Window>)->i32{1}
 fn can_close(&self,_w:Option<&mut Window>)->i32{1}
 fn window_runtime_style(&self)->RuntimeStyle{RuntimeStyle::ALLOY}
 fn on_window_created(&self,window:Option<&mut Window>){
  let Some(w)=window else{return};
  let p=self.state.borrow().appearance.clone();
  design::window_icon(w);design::window_frame(w,&p);
  w.set_title(Some(&CefString::from("Доступно обновление")));
  w.set_background_color(design::colors(&p).0);
  w.set_to_box_layout(Some(&box_settings(false)));
  let panel=make_bar(0);
  panel.set_background_color(design::colors(&p).0);
  panel.set_to_box_layout(Some(&box_settings(false)));
  w.add_child_view(Some(&mut View::from(&panel)));
  if let Some(l)=w.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&panel)),1);}
  let mut labels=vec![];
  let mut line=|t:&str,h|design::settings_label(&self.state,&panel,t,h,&mut labels);
  line(&format!("Доступно обновление · MayerSttly {}",self.release.version),true);
  line(&format!("Текущая версия {}   /   Что нового",CURRENT),false);
  for n in &self.release.notes{line(n,false);}
  line("Обновление не подписано цифровой подписью.",false);
  line("Устанавливайте, только если доверяете источнику (GitHub Releases).",false);
  line("Откроется мастер установки. Portable останется отдельной копией.",false);
  if !self.status.is_empty(){line(&self.status,false);}
  let row=make_bar(54);row.set_background_color(design::colors(&p).0);
  let mut later=None;
  for (id,text) in [(1,"Установить"),(0,"Позже"),(2,"Пропустить версию")]{
   let mut delegate=UpdateChoice::new(Shared::downgrade(&self.state),self.release.version.clone(),id);
   if let Some(b)=label_button_create(Some(&mut delegate),Some(&CefString::from(text))){
    design::button(&b,&p,id==1);
    b.set_enabled((!self.busy||id==0).into());
    row.add_child_view(Some(&mut View::from(&b)));
    if id==0{later=Some(b);}
   }
  }
  panel.add_child_view(Some(&mut View::from(&row)));
  w.set_accelerator(1,27,0,0,0,1);w.show();if let Some(b)=later{b.request_focus();}
 }
 fn on_accelerator(&self,w:Option<&mut Window>,id:i32)->i32{if id==1{if let Some(w)=w{w.close();}1}else{0}}
}}
