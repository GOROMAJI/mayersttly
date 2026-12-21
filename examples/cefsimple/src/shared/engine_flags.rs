use super::ProfileSettings;
use std::sync::OnceLock;
pub const FEATURES: [&str; 3] = ["BackForwardCache", "Prerender2", "SpeculationRulesPrefetch"];
pub static START: OnceLock<ProfileSettings> = OnceLock::new();
pub static ACTIVE: OnceLock<Applied> = OnceLock::new();

pub static ISOLATION_REQUEST: OnceLock<bool> = OnceLock::new();
pub static ISOLATION_ACTIVE: OnceLock<bool> = OnceLock::new();
pub const OPT_OUT: &str = "disable-site-isolation-trials";
pub const ISOLATION_FEATURES: [&str; 2] = ["IsolateOrigins", "site-per-process"];

pub fn isolation_plan(request: bool, current: &str, cache: Option<String>) -> (bool, Option<String>) {
    if !request {
        return (false, cache);
    }
    let mut list = cache.unwrap_or_else(|| current.to_owned());
    for name in ISOLATION_FEATURES {
        if !has(&list, name) {
            if !list.is_empty() && !list.ends_with(',') {
                list.push(',');
            }
            list.push_str(name);
        }
    }
    (true, (list != current).then_some(list))
}

pub fn applied_isolation(opt_out: bool, list: &str) -> bool {
    opt_out && ISOLATION_FEATURES.iter().all(|n| has(list, n))
}

#[derive(Default)]
pub struct Consent {
    checked: bool,
    done: bool,
}
impl Consent {
    pub fn toggle(&mut self) -> bool {
        if !self.done { self.checked = !self.checked; }
        self.allowed()
    }
    pub fn allowed(&self) -> bool { self.checked && !self.done }
    pub fn consume(&mut self) -> bool {
        let allowed = self.allowed();
        self.done = true;
        allowed
    }
    pub fn cancel(&mut self) { self.done = true; }
}
pub fn has(list: &str, name: &str) -> bool {
    list.split(',')
        .any(|item| item.trim().split(['<', ':']).next() == Some(name))
}
pub fn switches(cfg: ProfileSettings, list: &str) -> (Option<String>, Option<String>) {
    let limit = (cfg.renderer_process_limit > 0).then(|| cfg.renderer_process_limit.to_string());
    let mut merged = list.to_owned();
    if cfg.disable_bfcache {
        for name in FEATURES {
            if !has(list, name) {
                if !merged.is_empty() && !merged.ends_with(',') {
                    merged.push(',')
                }
                merged.push_str(name);
            }
        }
    }
    (limit, (merged != list).then_some(merged))
}
#[derive(Default, Clone, Copy)]
pub struct Applied {
    pub limit: u32,
    pub cache: bool,
    pub prerender: bool,
    pub prefetch: bool,
    pub profile: bool,
}
impl Applied {
    pub fn read(limit: &str, list: &str, profile: bool) -> Self {
        Self {
            limit: limit.parse().unwrap_or(0),
            cache: has(list, FEATURES[0]),
            prerender: has(list, FEATURES[1]),
            prefetch: has(list, FEATURES[2]),
            profile,
        }
    }
    pub fn publish(self, out: &mut serde_json::Value, next: ProfileSettings) {
        out["renderer_process_limit_active"] = self.limit.into();
        out["renderer_process_limit_source"] =
            if self.profile { "profile" } else { "default" }.into();
        out["renderer_process_limit_pending"] = serde_json::json!(
            (self.limit != next.renderer_process_limit).then_some(next.renderer_process_limit)
        );
        out["bfcache_disabled"] = self.cache.into();
        out["prerender_disabled"] = self.prerender.into();
        out["speculation_rules_prefetch_disabled"] = self.prefetch.into();
        out["disable_bfcache_pending"] =
            serde_json::json!((self.cache != next.disable_bfcache).then_some(next.disable_bfcache));
    }
}
pub fn active() -> Applied {
    ACTIVE.get().copied().unwrap_or_default()
}
#[cfg(test)]
mod tests {
    use super::super::Profile;
    use super::*;
    #[test]
    fn presets() {
        for (p, n) in Profile::ALL.into_iter().zip([6, 3, 2, 8]) {
            let mut c = ProfileSettings::default();
            c.select(p);
            assert_eq!(c.renderer_process_limit, n);
            assert!(c.disable_bfcache);
        }
    }
    #[test]
    fn fresh() {
        let c = ProfileSettings::default();
        assert_eq!(c.renderer_process_limit, 6);
        assert!(c.disable_bfcache);
    }
    #[test]
    fn legacy() {
        let c: ProfileSettings = serde_json::from_str(r#"{"version":1,"active":"work"}"#).unwrap();
        assert_eq!(switches(c, "Other"), (None, None));
        assert_eq!(c.active, Profile::Work);
    }
    #[test]
    fn roundtrip() {
        let mut c = ProfileSettings::default();
        c.renderer_process_limit = 11;
        c.disable_bfcache = false;
        assert_eq!(
            serde_json::from_slice::<ProfileSettings>(&serde_json::to_vec(&c).unwrap()).unwrap(),
            c
        );
    }
    #[test]
    fn merge() {
        assert_eq!(
            switches(ProfileSettings::default(), "X,Prerender2")
                .1
                .unwrap(),
            "X,Prerender2,BackForwardCache,SpeculationRulesPrefetch"
        );
    }
    #[test]
    fn exact() {
        let (limit, list) = switches(ProfileSettings::default(), "");
        assert_eq!(limit.unwrap(), "6");
        assert_eq!(list.unwrap(), FEATURES.join(","));
    }
    #[test]
    fn decorated() {
        assert!(
            switches(
                ProfileSettings::default(),
                "BackForwardCache:abc/1,Prerender2<Trial,SpeculationRulesPrefetch"
            )
            .1
            .is_none()
        );
    }
    #[test]
    fn zero() {
        let mut c = ProfileSettings::default();
        c.renderer_process_limit = 0;
        assert!(switches(c, "").0.is_none());
    }
    #[test]
    fn pending() {
        let a = Applied::read("6", &FEATURES.join(","), true);
        let mut c = ProfileSettings::default();
        c.select(Profile::Game);
        let mut v = serde_json::json!({});
        a.publish(&mut v, c);
        assert_eq!(v["renderer_process_limit_active"], 6);
        assert_eq!(v["renderer_process_limit_pending"], 2);
        assert_eq!(v["renderer_process_limit_source"], "profile");
        assert_eq!(v["bfcache_disabled"], true);
        assert_eq!(v["prerender_disabled"], true);
    }
    #[test]
    fn restart() {
        let mut v = serde_json::json!({});
        Applied::read("6", &FEATURES.join(","), true).publish(&mut v, ProfileSettings::default());
        assert!(v["renderer_process_limit_pending"].is_null());
    }
}

#[cfg(test)]
mod isolation_tests {
    use super::*;
    #[test]
    fn off_preserves_previous_flags() {
        assert_eq!(isolation_plan(false, "X", None), (false, None));
        assert_eq!(isolation_plan(false, "X", Some("X,Y".into())), (false, Some("X,Y".into())));
    }
    #[test]
    fn merge_cache_and_existing() {
        let cfg = ProfileSettings::default();
        let (_, cache) = switches(cfg, "Other");
        let (opt, list) = isolation_plan(true, "Other", cache);
        assert!(opt);
        assert_eq!(OPT_OUT, "disable-site-isolation-trials");
        assert_eq!(list.unwrap(), "Other,BackForwardCache,Prerender2,SpeculationRulesPrefetch,IsolateOrigins,site-per-process");
    }
    #[test]
    fn no_duplicate_features() {
        assert_eq!(isolation_plan(true, "IsolateOrigins<Trial,site-per-process", None), (true,None));
    }
    #[test]
    fn no_cache_changes_needed() {
        let (opt,list)=isolation_plan(true,"",None);
        assert!(applied_isolation(opt,&list.unwrap()));
        assert!(!applied_isolation(false,"IsolateOrigins,site-per-process"));
        assert!(!applied_isolation(true,"IsolateOrigins"));
    }
    #[test]
    fn minimal_and_other_profiles_are_independent() {
        let mut cfg = ProfileSettings::default();
        for profile in super::super::Profile::ALL {
            cfg.select(profile);
            assert!(serde_json::to_value(cfg).unwrap().get("disable_site_isolation").is_none());
            let (_,cache)=switches(cfg,"");
            for saved in [true,false] {
                let (opt,list)=isolation_plan(saved,"",cache.clone());
                assert_eq!(opt,saved);
                assert_eq!(has(&list.unwrap(),"IsolateOrigins"),saved);
            }
        }
    }
    #[test]
    fn unchecked_rejected() {
        let mut ticket=Consent::default();
        assert!(!ticket.allowed());
        assert!(!ticket.consume());
    }
    #[test]
    fn cancel_and_uncheck() {
        let mut ticket=Consent::default();
        assert!(ticket.toggle());
        assert!(!ticket.toggle());
        assert!(ticket.toggle());
        ticket.cancel();
        assert!(!ticket.consume());
    }
    #[test]
    fn single_use() {
        let mut ticket=Consent::default();
        ticket.toggle();
        assert!(ticket.consume());
        assert!(!ticket.consume());
    }
}
