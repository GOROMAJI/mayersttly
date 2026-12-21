#![allow(dead_code,unused_imports)]
#[path="../../examples/cefsimple/src/shared/diagnostics.rs"] mod diagnostics;
#[path="../../examples/cefsimple/src/shared/resource_monitor.rs"] mod resource_monitor;
#[path="../../examples/cefsimple/src/shared/resource_sampler.rs"] mod resource_sampler;
#[path="../../examples/cefsimple/src/shared/resource_governor.rs"] mod resource_governor;
#[path="../../examples/cefsimple/src/shared/tab_lifecycle.rs"] mod tab_lifecycle;
#[path="../../examples/cefsimple/src/shared/manual_discard.rs"] mod manual_discard;
#[path="../../examples/cefsimple/src/shared/scroll_state.rs"] mod scroll_state;
#[path="../../examples/cefsimple/src/shared/discard_guard.rs"] mod discard_guard;
#[path="../../examples/cefsimple/src/shared"] mod panel_host {
    use crate::{tab_lifecycle::TabLifecycle,discard_guard};
    #[path="resource_panel_data.rs"] mod panel_data;
}
#[path="../../examples/cefsimple/src/shared/resource_profiles.rs"] mod resource_profiles;
use resource_profiles::Profile;
use resource_governor::RecentTabs;
use tab_lifecycle::TabLifecycle;
#[path="../../examples/cefsimple/src/shared/game_mode.rs"] mod game_mode;
#[test]fn diagnostics_delta(){
 diagnostics::enable();
 let value=|k:&str|diagnostics::snapshot().into_iter().find(|x|x.0==k).unwrap().1;
 let keys=["game_mode_enable_count","game_mode_disable_count","game_mode_initial_discards","game_mode_blocked_count"];
 let before=keys.map(value);
 let mut g=game_mode::GameMode::default();g.switch(true,resource_profiles::Profile::Work);assert_eq!(value("game_mode_enabled"),1);
 g.prepare(4,Err(discard_guard::DiscardError::Blocked(discard_guard::ProtectionReason::MediaSession)));
 assert!(g.prepare(2,Ok(())));g.result(2,Ok(()));g.switch(false,resource_profiles::Profile::Game);g.finished(2);g.finished(2);
 for (k,v) in keys.into_iter().zip(before){assert_eq!(value(k),v+1)}
}

#[path="../../examples/cefsimple/src/shared/sleeping_tabs.rs"] mod sleeping_tabs;
#[path="../../examples/cefsimple/src/shared/palette_model.rs"] mod palette_model;
#[path="../../examples/cefsimple/src/shared/lite_home.rs"] mod lite_home;
#[path="../../examples/cefsimple/src/shared/memory_budget.rs"] mod memory_budget;
#[path="../../examples/cefsimple/src/shared/power_state.rs"] mod power_state;
#[path="../../examples/cefsimple/src/shared/group_data.rs"] mod group_data;

mod group_data_legacy {
use serde::{Deserialize,Serialize};
#[derive(Clone, Serialize, Deserialize)]
struct SavedTab {
    #[serde(default)]
    pinned: bool,
    url: String,
    title: String,
}
#[derive(Serialize, Deserialize)]
struct Session {
    version: u32,
    engine: String,
    active: usize,
    tabs: Vec<SavedTab>,
}

fn compare(size:usize,n:usize){
 let mut old=Session{version:1,engine:"google".into(),active:0,tabs:vec![SavedTab{pinned:false,url:"https://a.test/".into(),title:String::new()};n]};
 old.tabs[0].pinned=true;
 let padding=size-serde_json::to_vec_pretty(&old).unwrap().len();
 old.tabs[0].title="a".repeat(padding);
 let bytes=serde_json::to_vec_pretty(&old).unwrap();
 assert_eq!(bytes.len(),size);
 let mut s:super::group_data::Session=serde_json::from_slice(&bytes).unwrap();
 let (book,index)=super::group_data::Book::restore(s.groups,&mut s.tabs,s.active,s.active_group);
 s.groups=book.groups;s.active=index;s.active_group=book.active;
 assert!(s.tabs.iter().all(|t|t.group_id.is_none()));
 assert_eq!(serde_json::to_vec_pretty(&s).unwrap(),bytes);
}
#[test]fn bytes270(){compare(270,2)}
#[test]fn bytes405(){compare(405,3)}
}

#[test]
fn group_data_gauges(){
 let mut out=serde_json::json!({});
 diagnostics::publish_groups(&mut out,0,None);
 assert_eq!(out,serde_json::json!({"tab_groups_count":1,"tab_group_active":"default"}));
 diagnostics::publish_groups(&mut out,2,Some("work"));
 assert_eq!(out,serde_json::json!({"tab_groups_count":3,"tab_group_active":"work"}));
}

#[test]
#[ignore="set SESSION_SAMPLES to paths of legacy sessions"]
fn sample_roundtrip(){
 let paths=std::env::var_os("SESSION_SAMPLES").unwrap();
 for path in std::env::split_paths(&paths){
 let bytes=std::fs::read(path).unwrap();
 let s:group_data::Session=serde_json::from_slice(&bytes).unwrap();
 assert!(s.groups.is_empty() && s.tabs.iter().all(|t|t.group_id.is_none()));
 assert!(serde_json::to_vec_pretty(&s).unwrap()==bytes);
 println!("PASS {} bytes",bytes.len());
 }
}

#[path="../../examples/cefsimple/src/shared/row_drag.rs"] mod row_drag;
#[path="../../examples/cefsimple/src/shared/search_engine.rs"] mod search_engine;
mod design{pub const SETTINGS_URL:&str="mayersttly://settings";}
fn safe_url(value: &str, home: &str) -> Option<String> {

    if value==design::SETTINGS_URL{return Some(value.into());}

    if value == "velocity:newtab" && !home.is_empty(){return Some(home.into());}

    if lite_home::matches(value, home) || value == format!("{}&personalize=1", lite_home::variant(home,false)) {
        return Some(value.into());

    }

    let u = url::Url::parse(value).ok()?;

    (matches!(u.scheme(), "http" | "https")

        && u.host_str().is_some()

        && u.username().is_empty()

        && u.password().is_none())

    .then(|| u.into())

}


#[path="../../examples/cefsimple/src/shared/library_actions.rs"] mod library_actions;

#[path="../../examples/cefsimple/src/shared/zapret.rs"] mod zapret;

#[path="../../examples/cefsimple/src/shared/updates.rs"] mod updates;

#[path="../../examples/cefsimple/src/shared"] mod coding_host {
    use crate::diagnostics;
    fn record(_: &str) {}
    #[path="coding_model.rs"] mod model;
}

use resource_profiles::ProfileSettings;
#[path="../../examples/cefsimple/src/shared/profile_transfer.rs"] mod profile_transfer;
#[path="../../examples/cefsimple/src/shared/loading_model.rs"] mod loading_model;

#[path="../../examples/cefsimple/src/shared/wave_data.rs"] mod wave_data;
#[path="../../examples/cefsimple/src/shared/extras.rs"] mod extras;
#[path="../../examples/cefsimple/src/shared/extension_model.rs"] mod extension_model;
