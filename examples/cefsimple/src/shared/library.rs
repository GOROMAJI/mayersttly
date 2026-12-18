//! Local browser library and native download callbacks. Web pages get no bridge.
use super::*;
use std::collections::HashMap;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Entry {
    pub url: String,
    pub title: String,
    pub visited: u64,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Transfer {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub received: i64,
    pub total: i64,
    pub status: String,
    #[serde(skip)]
    live: bool,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct LibraryData {
    pub history: Vec<Entry>,
    pub bookmarks: Vec<Entry>,
    pub downloads: Vec<Transfer>,
}
#[derive(Default)]
pub(super) struct Library {
    pub data: RuntimeData,
    pub(super) panel: Option<Panel>,
    empty:Option<LabelButton>,
    heading:Option<LabelButton>,
    caption:Option<LabelButton>,
    details:Vec<LabelButton>,
    scroll:Option<ScrollView>,
    pub(super) overlay:Option<OverlayController>,
    adapting:bool,
    pub(super) filter:String,
    query:Option<Textfield>,
    controls: Vec<LabelButton>,
    rows: Vec<(LabelButton, LabelButton)>,
    mode: i32,
    last_download_click: Option<(String, Instant)>,
    page: usize,
    download_tabs: HashMap<u32,u64>,
    callbacks: HashMap<u32, DownloadItemCallback>,
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub(super) fn read(profile: &std::path::Path) -> Library {
    let start = Instant::now();
    let mut data = load_data(&profile.join("library.json")).unwrap_or_default();
    for entries in [&mut data.history, &mut data.bookmarks] {
        entries.retain(|e| safe_url(&e.url, "").is_some());
    }
    let data = RuntimeData::from_data(data);
    diagnostics::library_loaded(start.elapsed(), data.history.len(), data.bookmarks.len(), data.downloads.len());
    Library { data, ..Library::default() }
}
pub(super) fn visit(s: &State, url: String, title: String) {
    if s.borrow().private{return}
    if safe_url(&url, "").is_none() {
        return;
    }
    {
        let mut d = s.borrow_mut();
        d.library.data.history.append(Entry { url, title, visited: now() });
    }
    mark(s, |f| f.history = true);
    update(s);
}
#[allow(dead_code)] // Compatibility for callers working with a persistence snapshot.
pub(super) fn title(data: &mut LibraryData, url: &str, title: &str) -> bool {
    update_latest(data.history.iter_mut().rev(), url, title)
}
fn selected(s: &Shell) -> Option<Entry> {
    let t = s.tabs.iter().find(|t| t.id == s.active)?;
    safe_url(&t.data.url, "")?;
    Some(Entry {
        url: t.data.url.clone(),
        title: t.data.title.clone(),
        visited: now(),
    })
}
pub(super) fn toggle_close(s: &State, id: i32) -> bool {
    let should_close = {
        let d = s.borrow();
        let l = &d.library;
        library_actions::close_on_click(l.panel.is_some(), l.mode, id)
    };
    if should_close { close(s); }
    should_close
}

fn open_download(s: &State, row: usize) {
    let (path, caption, second) = {
        let mut d = s.borrow_mut();
        let l = &mut d.library;
        let Some(v) = indices(l).get(row).and_then(|i| l.data.downloads.get(*i)) else { return };
        if v.status != "Готово" { return; }
        let path = v.path.clone();
        let second = l.last_download_click.take().is_some_and(|(prev,t)|
            prev == path && t.elapsed().as_millis() <= 650);
        if !second { l.last_download_click = Some((path.clone(), Instant::now())); }
        (path, l.caption.clone(), second)
    };
    let msg = if second { library_actions::open(&path, library_actions::launch) }
              else { "Двойной щелчок по имени откроет файл" };
    if let Some(b) = caption { label_text(&b, msg); }
}

pub(super) fn command(s: &State, c: i32) {
    match c {
        20..=22 => {
            s.borrow_mut().library.last_download_click = None;
            s.borrow_mut().library.mode = c;
            s.borrow_mut().library.filter.clear();
            if let Some(q)=s.borrow().library.query.clone(){diagnostics::hit::cef_set_text_count();q.set_text(Some(&CefString::from("")));}
            s.borrow_mut().library.page = 0;
            show(s);
        }
        23 => {
            let mut d = s.borrow_mut();
            let mut changed = false;
            if let Some(e) = selected(&d) {
                let list = &mut d.library.data.bookmarks;
                if let Some(i) = list.iter().position(|v| v.url == e.url) {
                    list.remove(i);
                    changed = true;
                } else if list.len() < 2000 {
                    list.push(e);
                    changed = true;
                }
            }
            drop(d);
            if changed { mark(s, |f| f.bookmarks = true); }
            invalidate(s,|u|u.address=true);
            update(s);
        }
        24 => {if s.borrow().library.mode==20 {design::confirm_history(s);}}
        25 => {
            let mut d = s.borrow_mut();
            d.library.page = d.library.page.saturating_sub(1);
            drop(d);
            update(s);
        }
        26 => {
            let mut d = s.borrow_mut();
            let n = count(&d.library);
            if (d.library.page + 1) * 20 < n {
                d.library.page += 1;
            }
            drop(d);
            update(s);
        }
        3000..=3019 => {
            let d = s.borrow();
            let l = &d.library;
            let i = l.page * 20 + (c - 3000) as usize;
            if l.mode == 22 {
                drop(d);
                return open_download(s, i);
            }
            let e=indices(l).get(i).and_then(|n|match l.mode{20=>l.data.history.get(*n),21=>l.data.bookmarks.get(*n),_=>None}).cloned();
            drop(d);
            if let Some(e) = e {
                new_tab(
                    s,
                    SavedTab { group_id:None, pinned:false,
                        url: e.url,
                        title: e.title,
                    },
                    true,
                );
            }
        }
        4000..=4019 => {
            let mut d = s.borrow_mut();
            let l = &mut d.library;
            let i = l.page * 20 + (c - 4000) as usize;
            let index=indices(l).get(i).copied();
            let removed = l.mode == 21 && index.is_some();
            if l.mode==21 {if let Some(index)=index{l.data.bookmarks.remove(index);}}
            else if l.mode==22 {let cb=index.and_then(|n|l.data.downloads.get(n)).and_then(|v|l.callbacks.get(&v.id)).cloned();drop(d);if let Some(cb)=cb{cb.cancel();}return;}
            drop(d);
            if removed { mark(s, |f| f.bookmarks = true); }
            invalidate(s,|u|u.address=true);
            update(s);
        }
        _ => {}
    }
}
fn count(l:&Library)->usize{indices(l).len()}
pub(super) fn update(s: &State) {
    let d = s.borrow();
    let l = &d.library;
    let Some(w)=&l.panel else{return};
    let matched=indices(l);let match_count=matched.len();
    design::paint(&View::from(w),&d.appearance);design::panel(&View::from(w),&d.appearance);
    for (i,b) in l.controls.iter().enumerate(){design::button(b,&d.appearance,i<3&&l.mode==20+i as i32);if i<3{design::library_icon(&d,icon_state::Slot::Header(i),b,[icon_state::IconId::History,icon_state::IconId::Bookmark,icon_state::IconId::Download][i],l.mode==20+i as i32);}}
    if let Some(h)=&l.heading{h.set_font_list(Some(&CefString::from(if d.appearance.theme.pixel(){d.appearance.theme.font()}else{"Segoe UI, 22px"})));h.set_enabled_text_colors(design::colors(&d.appearance).1);label_text(h,match l.mode{21=>"Сохранённое",22=>"Твои загрузки",_=>"Твоя история"});}
    if let Some(c)=&l.caption{c.set_font_list(Some(&CefString::from(if d.appearance.theme.pixel(){d.appearance.theme.font()}else{"Segoe UI, 12px"})));c.set_enabled_text_colors(d.appearance.theme.muted());label_text(c,&format!("{} записей  ·  Страница {} / {}",match_count,l.page+1,match_count.div_ceil(20).max(1)));}
    for (b,r) in &l.rows{design::button(b,&d.appearance,false);design::button(r,&d.appearance,false);}
    if let Some(empty)=&l.empty{empty.set_visible((match_count==0).into());design::button(empty,&d.appearance,false);label_text(empty,if !l.filter.is_empty(){"Ничего не найдено"}else{match l.mode{21=>"Закладок пока нет",22=>"Загрузок пока нет",_=>"История пока пуста"}});}
    if l.controls.len() >= 6 {
        l.controls[3].set_visible((l.mode==20).into());l.controls[3].set_enabled((l.mode == 20 && !l.data.history.is_empty()).into());
        l.controls[4].set_enabled((l.page > 0).into());
        l.controls[5].set_enabled(((l.page + 1) * 20 < match_count).into());
    }
    for (row, (button, remove)) in l.rows.iter().enumerate() {
        button.set_horizontal_alignment(HorizontalAlignment::LEFT);
        button.set_font_list(Some(&CefString::from(if d.appearance.theme.pixel(){d.appearance.theme.font()}else{"Segoe UI, 14px"})));
        button.set_background_color(design::colors(&d.appearance).2);
        design::library_icon(&d,icon_state::Slot::Row(row),button,if l.mode==22{icon_state::IconId::Download}else{icon_state::IconId::Tab},false);
        button.set_background_color(design::colors(&d.appearance).2);
        let i = l.page * 20 + row;
        let index=matched.get(i).copied();
        let text = if l.mode == 22 {
            index.and_then(|n|l.data.downloads.get(n)).map(|v| {
                format!(
                    "{} · {} · {:.1} / {} МБ · {}",
                    v.name,
                    v.status,
                    v.received as f64 / 1048576.0,
                    if v.total > 0 {
                        format!("{:.1}", v.total as f64 / 1048576.0)
                    } else {
                        "?".into()
                    },
                    v.path
                )
            })
        } else {
            let e = if l.mode == 21 {
                index.and_then(|n|l.data.bookmarks.get(n))
            } else {
                index.and_then(|n|l.data.history.get(n))
            };
            e.map(|e| format!("{} — {}", e.title, e.url))
        };
        if let Some(row)=button.parent_view().and_then(|p|p.parent_view()){row.set_visible(text.is_some().into());}button.set_visible(text.is_some().into());if let Some(detail)=l.details.get(row){detail.set_visible(text.is_some().into());}
        button.set_enabled((l.mode != 22 || index.and_then(|n| l.data.downloads.get(n))
            .is_some_and(|v| v.status == "Готово")).into());
        if let Some(t) = text {
            let title=if l.mode==22{index.and_then(|n|l.data.downloads.get(n)).map(|v|v.name.as_str()).unwrap_or("")}else{index.and_then(|n|if l.mode==21{l.data.bookmarks.get(n)}else{l.data.history.get(n)}).map(|v|v.title.as_str()).unwrap_or("")};
            diagnostics::hit::cef_set_text_count();button.set_text(Some(&CefString::from(title)));
            if let Some(detail)=l.details.get(row){let subtitle=if l.mode==22{index.and_then(|n|l.data.downloads.get(n)).map(|v|format!("{} · {:.1} МБ",if v.status=="Готово"{"Двойной клик · открыть"}else{&v.status},v.received as f64/1048576.)).unwrap_or_default()}else{index.and_then(|n|if l.mode==21{l.data.bookmarks.get(n)}else{l.data.history.get(n)}).map(|v|url::Url::parse(&v.url).ok().and_then(|u|u.host_str().map(str::to_owned)).unwrap_or_default()).unwrap_or_default()};label_text(detail,&subtitle);detail.set_horizontal_alignment(HorizontalAlignment::LEFT);detail.set_font_list(Some(&CefString::from(if d.appearance.theme.pixel(){d.appearance.theme.font()}else{"Segoe UI, 11px"})));detail.set_enabled_text_colors(d.appearance.theme.muted());detail.set_background_color(design::colors(&d.appearance).2);}

            button.set_tooltip_text(Some(&CefString::from(t.as_str())));
        }
        let cancellable = l.mode == 22
            && index.and_then(|n|l.data.downloads.get(n))
                .map(|v| l.callbacks.contains_key(&v.id))
                .unwrap_or(false);
        remove.set_visible((i < match_count && (l.mode == 21 || cancellable)).into());
        diagnostics::hit::cef_set_text_count();remove.set_text(Some(&CefString::from(if l.mode == 21 {
            "Удалить"
        } else {
            "Отмена"
        })));
    }
}
wrap_panel_delegate!{struct LibraryBody{state:State}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{let d=self.state.borrow();let fill=d.library.scroll.as_ref().map(|v|v.bounds().height).unwrap_or(0);Size{width:368,height:(count(&d.library).min(20) as i32*68).max(64).max(fill)}}}impl PanelDelegate{}}
wrap_panel_delegate!{struct DockPanel{state:State}impl ViewDelegate{fn preferred_size(&self,_v:Option<&mut View>)->Size{Size{width:392,height:self.state.borrow().workspace.as_ref().map(|p|p.bounds().height).unwrap_or(600).max(1)}}fn minimum_size(&self,_v:Option<&mut View>)->Size{Size{width:392,height:1}}fn maximum_size(&self,_v:Option<&mut View>)->Size{Size{width:392,height:0}}}impl PanelDelegate{}}
pub(super) fn show(s:&State){resource_panel::close(s);if s.borrow().library.panel.is_some(){update(s);if let Some(q)=s.borrow().library.query.clone(){q.request_focus();}return}let Some(host)=s.borrow().workspace.clone()else{return};let mut delegate=DockPanel::new(s.clone());let frame=panel_create(Some(&mut delegate)).unwrap();let panel=design::inner(&frame);let mut config=box_settings(false);config.inside_border_insets=Insets{top:12,left:12,right:12,bottom:12};config.between_child_spacing=8;let root=panel.set_to_box_layout(Some(&config)).unwrap();
let hero=make_bar(42);let mut delegate=Control::new(s.clone(),0);let heading=label_button_create(Some(&mut delegate),Some(&CefString::from("Твоя история"))).unwrap();heading.set_enabled(0);heading.set_horizontal_alignment(HorizontalAlignment::LEFT);hero.add_child_view(Some(&mut View::from(&heading)));if let Some(l)=hero.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&heading)),1);}panel.add_child_view(Some(&mut View::from(&hero)));s.borrow_mut().library.heading=Some(heading);
let mut delegate=Control::new(s.clone(),0);let caption=label_button_create(Some(&mut delegate),None).unwrap();caption.set_enabled(0);caption.set_horizontal_alignment(HorizontalAlignment::LEFT);let subtitle=make_bar(26);subtitle.add_child_view(Some(&mut View::from(&caption)));if let Some(l)=subtitle.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&caption)),1);}panel.add_child_view(Some(&mut View::from(&subtitle)));s.borrow_mut().library.caption=Some(caption);
let header=make_bar(42);for(c,t)in [(20,"История"),(21,"Закладки"),(22,"Загрузки")]{let mut d=Control::new(s.clone(),c);let b=label_button_create(Some(&mut d),Some(&CefString::from(t))).unwrap();b.set_minimum_size(Some(&Size{width:104,height:36}));b.set_tooltip_text(Some(&CefString::from(t)));header.add_child_view(Some(&mut View::from(&b)));s.borrow_mut().library.controls.push(b);}let mut d=Control::new(s.clone(),36);let close=label_button_create(Some(&mut d),Some(&CefString::from("×"))).unwrap();close.set_maximum_size(Some(&Size{width:24,height:30}));close.set_tooltip_text(Some(&CefString::from("Закрыть панель")));close.set_accessible_name(Some(&CefString::from("Закрыть панель")));header.add_child_view(Some(&mut View::from(&close)));panel.add_child_view(Some(&mut View::from(&header)));
let actions=make_bar(42);for(c,t)in [(24,"Очистить историю"),(25,"←"),(26,"→")]{let mut d=Control::new(s.clone(),c);let b=label_button_create(Some(&mut d),Some(&CefString::from(t))).unwrap();b.set_accessible_name(Some(&CefString::from(match c{25=>"Предыдущая страница",26=>"Следующая страница",_=>"Очистить историю"})));actions.add_child_view(Some(&mut View::from(&b)));s.borrow_mut().library.controls.push(b);}panel.add_child_view(Some(&mut View::from(&actions)));
let mut filter_delegate=Filter::new(s.clone());let query=textfield_create(Some(&mut filter_delegate)).unwrap();query.set_id(900);query.set_accessible_name(Some(&CefString::from("Поиск в боковой панели")));query.set_placeholder_text(Some(&CefString::from("Поиск в списке")));let search=make_bar(42);search.add_child_view(Some(&mut View::from(&query)));if let Some(l)=search.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&query)),1);}panel.add_child_view(Some(&mut View::from(&search)));s.borrow_mut().library.query=Some(query.clone());
let mut body_delegate=LibraryBody::new(s.clone());let body=panel_create(Some(&mut body_delegate)).unwrap();body.set_to_box_layout(Some(&box_settings(false)));body.set_background_color(design::colors(&s.borrow().appearance).0);let mut empty_delegate=Control::new(s.clone(),0);let empty=label_button_create(Some(&mut empty_delegate),Some(&CefString::from("История пока пуста"))).unwrap();empty.set_enabled(0);body.add_child_view(Some(&mut View::from(&empty)));s.borrow_mut().library.empty=Some(empty);for i in 0..20{let row=make_bar(68);let card=make_bar(60);card.set_to_box_layout(Some(&box_settings(false)));let mut d=Control::new(s.clone(),3000+i);let b=label_button_create(Some(&mut d),None).unwrap();let mut d=Control::new(s.clone(),4000+i);let remove=label_button_create(Some(&mut d),None).unwrap();card.add_child_view(Some(&mut View::from(&b)));let mut delegate=Control::new(s.clone(),0);let detail=label_button_create(Some(&mut delegate),None).unwrap();detail.set_enabled(0);card.add_child_view(Some(&mut View::from(&detail)));s.borrow_mut().library.details.push(detail);row.add_child_view(Some(&mut View::from(&card)));row.add_child_view(Some(&mut View::from(&remove)));if let Some(l)=row.get_layout().and_then(|l|l.as_box_layout()){l.set_flex_for_view(Some(&mut View::from(&card)),1);}body.add_child_view(Some(&mut View::from(&row)));s.borrow_mut().library.rows.push((b,remove));}let scroll=scroll_view_create(None).unwrap();s.borrow_mut().library.scroll=Some(scroll.clone());scroll.set_content_view(Some(&mut View::from(&body)));panel.add_child_view(Some(&mut View::from(&scroll)));root.set_flex_for_view(Some(&mut View::from(&scroll)),1);s.borrow_mut().library.controls.push(close);s.borrow_mut().library.panel=Some(frame.clone());host.add_child_view(Some(&mut View::from(&frame)));update(s);layout(s);adapt(s);query.request_focus();}
pub(super) fn close(s:&State){let(host,panel,overlay)={let mut d=s.borrow_mut();d.library.last_download_click=None;let p=d.library.panel.take();let o=d.library.overlay.take();d.icon_cache.forget_group(|k|matches!(k,icon_state::Slot::Header(_)|icon_state::Slot::Row(_)));d.library.controls.clear();d.library.rows.clear();d.library.empty=None;d.library.heading=None;d.library.caption=None;d.library.details.clear();d.library.scroll=None;d.library.query=None;d.library.filter.clear();(d.workspace.clone(),p,o)};if let Some(o)=overlay{o.destroy();}else if let(Some(host),Some(panel))=(host,panel){host.remove_child_view(Some(&mut View::from(&panel)));}layout(s);focus_current(s);}
pub(super) fn bookmarked(s: &Shell) -> bool {
    selected(s)
        .map(|e| s.library.data.bookmarks.lookup(&e.url).is_some())
        .unwrap_or(false)
}
impl Library {
    pub(super) fn downloading(&self,tab:u64)->bool{
        self.download_tabs.values().any(|id|*id==tab)
    }
}
wrap_download_handler! {pub struct Downloads{state:State,tab:u64}impl DownloadHandler{
    fn can_download(&self,_browser:Option<&mut Browser>,_url:Option<&CefString>,_request_method:Option<&CefString>)->i32{1}
    fn on_before_download(&self,_browser:Option<&mut Browser>,_item:Option<&mut DownloadItem>,suggested:Option<&CefString>,callback:Option<&mut BeforeDownloadCallback>)->i32{
        if let Some(cb)=callback{
            let check=global_switch("velocity-library-check");
            if check.is_empty(){cb.cont(suggested,1);}else{
                // Explicit isolated integration-test destination; normal browsing always asks.
                let name=suggested.map(|s|s.to_string()).unwrap_or_else(||"download.bin".into());
                let filename=std::path::Path::new(&name).file_name().unwrap_or_else(||std::ffi::OsStr::new("download.bin"));
                let path=PathBuf::from(check).join(filename);cb.cont(Some(&CefString::from(path.to_string_lossy().as_ref())),0);
            }
            self.state.borrow_mut().library.mode=22;show(&self.state);return 1}0
    }
    fn on_download_updated(&self,_browser:Option<&mut Browser>,item:Option<&mut DownloadItem>,callback:Option<&mut DownloadItemCallback>){let Some(v)=item else{return};
        let id=v.id();let path=CefString::from(&v.full_path()).to_string();let mut name=CefString::from(&v.suggested_file_name()).to_string();if name.is_empty(){name=PathBuf::from(&path).file_name().map(|n|n.to_string_lossy().into_owned()).unwrap_or_default();}let active=v.is_in_progress()!=0;let mut row=Transfer{id,name,path,live:true,received:v.received_bytes(),total:v.total_bytes(),status:if v.is_complete()!=0{"Готово"}else if v.is_canceled()!=0{"Отменено"}else if v.is_interrupted()!=0{"Ошибка"}else{"Загрузка"}.into()};
        let mut changed = true;
        {let mut d=self.state.borrow_mut();let l=&mut d.library;if let Some(r)=l.data.downloads.iter_mut().find(|r|r.id==id && r.live){if row.name.is_empty(){row.name=r.name.clone();}if row.path.is_empty(){row.path=r.path.clone();}row.received=row.received.max(r.received);changed = *r != row;*r=row}else{l.data.downloads.push(row);if l.data.downloads.len()>100{if let Some(i)=l.data.downloads.iter().position(|r|r.status!="Загрузка"){l.data.downloads.remove(i);}}}
        if active {l.download_tabs.insert(id,self.tab);} else {l.download_tabs.remove(&id);}
        if active{if let Some(cb)=callback{l.callbacks.insert(id,cb.clone());}}else{l.callbacks.remove(&id);}}
        if changed { mark(&self.state, |f| f.downloads = true); }
        update(&self.state);
    }
}}

// Bounded native integration scenario, enabled only by an explicit developer flag.
pub(super) fn check(s: &State) {
    if !global_switch("velocity-library-check").is_empty() {
        let mut task = LibraryCheck::new(s.clone(), 0);
        post_delayed_task(ThreadId::UI, Some(&mut task), 2000);
    }
}
wrap_task! {struct LibraryCheck{state:State,step:i32}impl Task{fn execute(&self){
    let dir=PathBuf::from(global_switch("velocity-library-check"));
    let _=fs::create_dir_all(&dir);
    if self.step==0 {
        {let d=self.state.borrow();let initial=serde_json::json!({"data":d.library.data.snapshot(),"controls":d.controls.len()});let _=fs::write(dir.join("initial.json"),serde_json::to_vec_pretty(&initial).unwrap());}
        if global_switch("velocity-library-read-only")=="1"{let w=self.state.borrow().window.clone();if let Some(w)=w{w.close();}return;}
        if !bookmarked(&self.state.borrow()){command(&self.state,23);}
        command(&self.state,23);let removed_by_star=self.state.borrow().library.data.bookmarks.is_empty();
        command(&self.state,23);command(&self.state,21);command(&self.state,4000);let removed_by_list=self.state.borrow().library.data.bookmarks.is_empty();
        command(&self.state,23);command(&self.state,3000);command(&self.state,20);command(&self.state,3000);command(&self.state,22);
        let checks=serde_json::json!({"removed_by_star":removed_by_star,"removed_by_list":removed_by_list,"tabs_after_opening":self.state.borrow().tabs.len()});let _=fs::write(dir.join("actions.json"),serde_json::to_vec_pretty(&checks).unwrap());
        let origin=global_switch("velocity-test-origin");
        if origin.starts_with("http://127.0.0.1:"){if let Some(b)=current(&self.state){if let Some(h)=b.host(){for name in ["small","slow"]{h.start_download(Some(&CefString::from(format!("{origin}/{name}").as_str())));}}}}
    }else{
        let (cancel,finished)={let d=self.state.borrow();let l=&d.library;let slow=l.data.downloads.iter().find(|r|r.name=="slow.bin");let cancel=slow.filter(|r|r.received>0 && r.status=="Загрузка").and_then(|r|l.callbacks.get(&r.id)).cloned();
        let finished=l.data.downloads.iter().any(|r|r.name=="small.bin"&&r.status=="Готово")&&slow.map(|r|r.status=="Отменено").unwrap_or(false);
        let report=serde_json::json!({"data":l.data.snapshot(),"finished":finished,"step":self.step,"error":d.error});let _=fs::write(dir.join("result.json"),serde_json::to_vec_pretty(&report).unwrap());(cancel,finished)};
        if let Some(cb)=cancel{cb.cancel();}
        if finished || self.step>=40 {
            command(&self.state,20);command(&self.state,24);action(&self.state,34);
            let w=self.state.borrow().window.clone();if let Some(w)=w{w.close();}return;
        }
    }
    let mut next=LibraryCheck::new(self.state.clone(),self.step+1);post_delayed_task(ThreadId::UI,Some(&mut next),500);
}}}

pub(super) fn adapt(s:&State){
    // DWM/theme changes can synchronously re-enter the bounds callback while refresh holds a borrow.
    // The active refresh/layout owns this pass; do not recursively adapt it.
    let (_panel,window)={let Ok(mut d)=s.try_borrow_mut() else{return};if d.library.adapting{return}let(Some(p),Some(w))=(d.library.panel.clone(),d.window.clone())else{return};d.library.adapting=true;(p,w)};
    update(s);window.layout();s.borrow_mut().library.adapting=false;
}
fn indices(l:&Library)->Vec<usize>{let q=l.filter.to_lowercase();if q.is_empty(){let len=match l.mode{21=>l.data.bookmarks.len(),22=>l.data.downloads.len(),_=>l.data.history.len()};return (0..len).rev().collect()}match l.mode{21=>l.data.bookmarks.iter().enumerate().rev().filter(|(_,e)|format!("{} {}",e.title,e.url).to_lowercase().contains(&q)).map(|(i,_)|i).collect(),22=>l.data.downloads.iter().enumerate().rev().filter(|(_,e)|format!("{} {} {}",e.name,e.path,e.status).to_lowercase().contains(&q)).map(|(i,_)|i).collect(),_=>l.data.history.iter().enumerate().rev().filter(|(_,e)|format!("{} {}",e.title,e.url).to_lowercase().contains(&q)).map(|(i,_)|i).collect()}}
wrap_textfield_delegate!{struct Filter{state:State}impl ViewDelegate{}impl TextfieldDelegate{fn on_after_user_action(&self,field:Option<&mut Textfield>){if let Some(field)=field{let value=CefString::from(&field.text()).to_string();{let mut d=self.state.borrow_mut();d.library.filter=value;d.library.page=0;}update(&self.state);}}}}

pub(super) fn diagnostic(l:&Library)->serde_json::Value{serde_json::json!({"open":l.panel.is_some(),"shown":l.panel.as_ref().map(|p|p.is_drawn()!=0),"overlay":l.overlay.is_some(),"filter":l.filter,"matches":count(l),"rows":l.rows.iter().filter(|(b,_)|b.is_drawn()!=0).map(|(b,_)|CefString::from(&b.text()).to_string()).collect::<Vec<_>>(),"rect":l.panel.as_ref().map(|o|{let r=o.bounds();vec![r.x,r.y,r.width,r.height]}),"color":l.panel.as_ref().map(|p|p.background_color())})}

#[cfg(test)]mod filter_tests{use super::*;#[test]fn filter_keeps_original_indices_and_unicode(){let mut l=Library::default();l.mode=21;for title in ["Ёж","Music","Руст"]{l.data.bookmarks.push(Entry{url:"https://example.com/".into(),title:title.into(),visited:0});}assert_eq!(indices(&l),vec![2,1,0]);l.filter="ёж".into();assert_eq!(indices(&l),vec![0]);l.filter="РУСТ".into();assert_eq!(indices(&l),vec![2]);l.filter="missing".into();assert!(indices(&l).is_empty());}}

use std::collections::VecDeque;
const HISTORY_LIMIT: usize = 2000;
const FILE_LIMIT: u64 = 8 * 1024 * 1024;

// Unloaded is an empty shell (private windows and transient UI snapshots).
// A normal profile is loaded synchronously, with no pending writes to merge.
#[derive(Default)]
pub(super) enum HistoryState {
    #[default]
    Unloaded,
    Loaded(VecDeque<Entry>),
}
impl std::ops::Deref for HistoryState {
    type Target = VecDeque<Entry>;
    fn deref(&self) -> &Self::Target {
        static EMPTY: VecDeque<Entry> = VecDeque::new();
        match self {
            Self::Unloaded => &EMPTY,
            Self::Loaded(q) => q,
        }
    }
}
impl HistoryState {
    fn append(&mut self, entry: Entry) {
        if matches!(self, Self::Unloaded) {
            *self = Self::Loaded(VecDeque::new());
        }
        let Self::Loaded(q) = self else { return };
        if q.back().is_some_and(|last| last.url == entry.url) {
            q.pop_back();
        }
        // Evict first to avoid doubling a full allocation on entry 2001.
        if q.len() >= HISTORY_LIMIT {
            q.pop_front();
        }
        q.push_back(entry);
    }
    pub(super) fn clear(&mut self) {
        if let Self::Loaded(q) = self {
            q.clear();
        }
    }
}
// Only positions are sorted. Display and serialization retain insertion order.
#[derive(Default, Clone)]
pub(super) struct BookmarkIndex {
    entries: Vec<Entry>,
    by_url: Vec<usize>,
}
impl std::ops::Deref for BookmarkIndex {
    type Target = [Entry];
    fn deref(&self) -> &[Entry] {
        &self.entries
    }
}
impl BookmarkIndex {
    fn new(entries: Vec<Entry>) -> Self {
        let mut by_url: Vec<_> = (0..entries.len()).collect();
        by_url.sort_unstable_by_key(|&i| (&entries[i].url, i));
        Self { entries, by_url }
    }
    pub(super) fn lookup(&self, url: &str) -> Option<&Entry> {
        let pos = self
            .by_url
            .partition_point(|&i| self.entries[i].url.as_str() < url);
        self.by_url
            .get(pos)
            .map(|&i| &self.entries[i])
            .filter(|e| e.url == url)
    }
    pub(super) fn push(&mut self, e: Entry) {
        let pos = self
            .by_url
            .partition_point(|&i| self.entries[i].url <= e.url);
        self.by_url.insert(pos, self.entries.len());
        self.entries.push(e);
    }
    fn remove(&mut self, index: usize) {
        self.entries.remove(index);
        self.by_url.retain_mut(|i| {
            if *i == index {
                return false;
            }
            if *i > index {
                *i -= 1
            }
            true
        });
    }
}
#[derive(Default)]
pub(super) struct RuntimeData {
    pub(super) history: HistoryState,
    pub(super) bookmarks: BookmarkIndex,
    downloads: Vec<Transfer>,
}
impl RuntimeData {
    fn from_data(mut data: LibraryData) -> Self {
        let mut history = VecDeque::from(data.history);
        history.drain(..history.len().saturating_sub(HISTORY_LIMIT));
        data.bookmarks.truncate(2000);
        data.downloads.truncate(100);
        for d in &mut data.downloads {
            if d.status == "Загрузка" {
                d.status = "Прервано при выходе".into();
            }
        }
        Self {
            history: HistoryState::Loaded(history),
            bookmarks: BookmarkIndex::new(data.bookmarks),
            downloads: data.downloads,
        }
    }
    pub(super) fn snapshot(&self) -> LibraryData {
        LibraryData {
            history: self.history.iter().cloned().collect(),
            bookmarks: self.bookmarks.entries.clone(),
            downloads: self.downloads.clone(),
        }
    }
    pub(super) fn update_title(&mut self, url: &str, title: &str) -> bool {
        match &mut self.history {
            HistoryState::Unloaded => false,
            HistoryState::Loaded(q) => update_latest(q.iter_mut().rev(), url, title),
        }
    }
}
fn update_latest<'a>(
    mut entries: impl Iterator<Item = &'a mut Entry>,
    url: &str,
    title: &str,
) -> bool {
    let Some(entry) = entries.find(|e| e.url == url) else {
        return false;
    };
    if entry.title == title {
        return false;
    }
    title.clone_into(&mut entry.title);
    true
}
fn load_data(path: &std::path::Path) -> Option<LibraryData> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    if size >= FILE_LIMIT {
        return None;
    }
    let mut bytes = Vec::with_capacity(size as usize + 1);
    // Keep the bound even if the file grows between metadata and read.
    file.take(FILE_LIMIT).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 >= FILE_LIMIT {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}
#[cfg(test)]
mod runtime_tests {
    use super::*;
    fn entry(n: usize) -> Entry {
        Entry {
            url: format!("https://example.org/{n}"),
            title: format!("Страница {n}"),
            visited: n as u64,
        }
    }
    fn transfer(n: u32) -> Transfer {
        Transfer {
            id: n,
            name: "a".into(),
            path: "b".into(),
            received: 5,
            total: 20,
            status: "Загрузка".into(),
            live: false,
        }
    }
    fn data(n: usize) -> LibraryData {
        LibraryData {
            history: (0..n).map(entry).collect(),
            ..Default::default()
        }
    }
    #[test]
    fn unloaded_to_loaded() {
        let mut d = RuntimeData::default();
        assert!(matches!(d.history, HistoryState::Unloaded));
        assert!(d.snapshot().history.is_empty());
        d.history.append(entry(3));
        assert!(matches!(d.history, HistoryState::Loaded(_)));
        assert_eq!(d.history[0].visited, 3);
    }
    #[test]
    fn empty_profile() {
        let d = RuntimeData::from_data(data(0));
        assert!(matches!(d.history, HistoryState::Loaded(_)));
        assert!(d.history.is_empty() && d.bookmarks.is_empty() && d.downloads.is_empty());
    }
    #[test]
    fn only_bookmarks() {
        let d = RuntimeData::from_data(LibraryData {
            bookmarks: vec![entry(7)],
            ..Default::default()
        });
        assert!(d.bookmarks.lookup(&entry(7).url).is_some());
        assert!(d.history.is_empty() && d.downloads.is_empty());
    }
    #[test]
    fn repeated_visit_replaces_tail() {
        let mut d = RuntimeData::from_data(data(2));
        let mut e = entry(1);
        e.visited = 77;
        d.history.append(e);
        assert_eq!(d.history.len(), 2);
        assert_eq!(d.history.back().unwrap().visited, 77);
    }
    #[test]
    fn separate_visits_preserved() {
        let mut d = RuntimeData::from_data(data(2));
        d.history.append(entry(0));
        assert_eq!(d.history.len(), 3);
        assert!(d.update_title(&entry(0).url, "новое"));
        assert_eq!(d.history[0].title, "Страница 0");
        assert!(!d.update_title(&entry(0).url, "новое"));
        assert!(!d.update_title("missing", "x"));
    }
    #[test]
    fn snapshot_title_compatibility() {
        let mut d = data(1);
        assert!(title(&mut d, &entry(0).url, "updated"));
        assert!(!title(&mut d, &entry(0).url, "updated"));
    }
    #[test]
    fn overflow_on_load() {
        let d = RuntimeData::from_data(data(2010));
        assert_eq!(d.history.len(), 2000);
        assert_eq!(d.history.front().unwrap().visited, 10);
        assert_eq!(d.history.back().unwrap().visited, 2009);
    }
    #[test]
    fn bounded_after_200_cycles() {
        let mut d = RuntimeData::from_data(data(2000));
        let cap = d.history.capacity();
        for i in 2000..2200 {
            d.history.append(entry(i));
            assert_eq!(d.history.len(), 2000);
            assert_eq!(d.history.capacity(), cap);
        }
        assert!(d.snapshot().history.iter().map(|e| e.visited).eq(200..2200));
    }
    #[test]
    fn wrapped_order_json() {
        let mut d = RuntimeData::from_data(data(2000));
        for i in 2000..4017 {
            d.history.append(entry(i));
        }
        let expected = LibraryData {
            history: (2017..4017).map(entry).collect(),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_vec_pretty(&d.snapshot()).unwrap(),
            serde_json::to_vec_pretty(&expected).unwrap()
        );
    }
    #[test]
    fn clear_then_append() {
        let mut d = RuntimeData::from_data(data(5));
        d.history.clear();
        assert!(d.snapshot().history.is_empty());
        d.history.append(entry(3));
        assert_eq!(d.history.len(), 1);
    }
    #[test]
    fn bookmark_order_and_removal() {
        let mut b = BookmarkIndex::new(vec![entry(7), entry(3), entry(4)]);
        b.remove(1);
        b.push(entry(2));
        assert!(b.lookup(&entry(3).url).is_none());
        for i in [2, 4, 7] {
            assert_eq!(b.lookup(&entry(i).url).unwrap().visited, i as u64);
        }
        assert!(b.iter().map(|e| e.visited).eq([7, 4, 2]));
    }
    #[test]
    fn duplicate_bookmarks_keep_first() {
        let mut e = entry(1);
        e.visited = 9;
        let mut b = BookmarkIndex::new(vec![entry(1), e]);
        assert_eq!(b.lookup(&entry(1).url).unwrap().visited, 1);
        b.remove(0);
        assert_eq!(b.lookup(&entry(1).url).unwrap().visited, 9);
    }
    #[test]
    fn import_rollback() {
        let mut b = BookmarkIndex::new(vec![entry(1)]);
        let old = b.clone();
        b.push(entry(3));
        assert!(b.lookup(&entry(3).url).is_some());
        b = old;
        assert!(b.lookup(&entry(3).url).is_none());
    }
    #[test]
    fn profile_limits() {
        let d = RuntimeData::from_data(LibraryData {
            history: vec![],
            bookmarks: (0..2001).map(entry).collect(),
            downloads: (0..200).map(transfer).collect(),
        });
        assert_eq!(d.bookmarks.len(), 2000);
        assert_eq!(d.downloads.len(), 100);
        assert!(
            d.downloads
                .iter()
                .all(|d| !d.live && d.status == "Прервано при выходе")
        );
    }
    #[test]
    fn json_roundtrip() {
        let mut a = data(12);
        a.bookmarks = vec![entry(5), entry(1)];
        let mut row = transfer(1);
        row.status = "Готово".into();
        a.downloads.push(row);
        let bytes = serde_json::to_vec_pretty(&a).unwrap();
        let b = RuntimeData::from_data(serde_json::from_slice(&bytes).unwrap());
        assert_eq!(bytes, serde_json::to_vec_pretty(&b.snapshot()).unwrap());
    }
    #[test]
    fn file_boundary() {
        use std::io::Write;
        let path = std::env::temp_dir().join(format!(
            "library-check-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut f = std::fs::File::create_new(&path).unwrap();
        let mut bytes = serde_json::to_vec(&data(1)).unwrap();
        bytes.resize(FILE_LIMIT as usize - 1, b' ');
        f.write_all(&bytes).unwrap();
        assert_eq!(load_data(&path).unwrap().history.len(), 1);
        f.write_all(b" ").unwrap();
        assert!(load_data(&path).is_none());
        drop(f);
        std::fs::remove_file(path).unwrap();
    }
}
