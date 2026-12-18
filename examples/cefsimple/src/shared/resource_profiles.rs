use super::{
    diagnostics,
    resource_governor::ResourceGovernor,
    resource_monitor::{PressurePolicy, ResourceMonitor},
};
use std::{fs, io, path::Path};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u64)]
pub(crate) enum Profile {
    #[default]
    Balanced = 0,
    Minimal = 1,
    Game = 2,
    Work = 3,
}
impl Profile {
    pub fn renderer_limit(self)->u32{match self{Self::Balanced=>6,Self::Minimal=>3,Self::Game=>2,Self::Work=>8}}

    pub const ALL: [Self; 4] = [Self::Balanced, Self::Minimal, Self::Game, Self::Work];
    pub fn name(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::Minimal => "Minimal",
            Self::Game => "Game",
            Self::Work => "Work",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Balanced => "Стандартный режим",
            Self::Minimal => "Больше свободной памяти",
            Self::Game => "Для игр, без защиты недавних вкладок",
            Self::Work => "Для работы с несколькими вкладками",
        }
    }
    // Decimal tenths of a GB, then protected MRU length.
    fn limits(self) -> ([u64; 3], usize) {
        match self {
            Self::Balanced => ([12, 16, 24], 3),
            Self::Minimal => ([8, 12, 16], 1),
            Self::Game => ([6, 10, 14], 0),
            Self::Work => ([15, 20, 30], 5),
        }
    }
    pub fn details(self) -> String {
        let (limits, n) = self.limits();
        let [a, b, c] = limits.map(|x| format!("{}.{}", x / 10, x % 10));
        format!("{a} / {b} / {c} ГБ   ·   недавних {n}")
    }
    pub fn install(self, m: &mut ResourceMonitor, g: &mut ResourceGovernor) {
        let (limits, n) = self.limits();
        let [e, h, c] = limits.map(|x| x * 100_000_000);
        m.set_pressure_policy(PressurePolicy {
            elevated_private_bytes: e,
            high_private_bytes: h,
            critical_private_bytes: c,
        });
        g.set_recent_limit(n);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ProfileSettings {
    version: u32,
    pub active: Profile,
    #[serde(default)]
    pub renderer_process_limit:u32,
    #[serde(default)]
    pub disable_bfcache:bool,
    #[serde(default)]
    pub auto_eco_on_battery: bool,
    #[serde(default, deserialize_with = "super::memory_budget::Budget::deserialize_optional")]
    pub memory_budget_mb: super::memory_budget::Budget,
}
impl Default for ProfileSettings {
    fn default() -> Self {
        Self { renderer_process_limit:Profile::Balanced.renderer_limit(), disable_bfcache:true, version: 1, auto_eco_on_battery: false, active: Profile::Balanced, memory_budget_mb: Default::default() }
    }
}
impl ProfileSettings {
    pub fn select(&mut self,profile:Profile){
        self.active=profile;
        self.renderer_process_limit=profile.renderer_limit();
        self.disable_bfcache=true;
    }

    pub fn load(dir: &Path) -> Self {
        let read = || -> io::Result<Self> {
            let path = dir.join("profiles.json");
            if fs::metadata(&path)?.len() > 4096 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let v: Self = serde_json::from_slice(&fs::read(path)?)?;
            if v.version == 1 { return Ok(v); }
            Err(io::ErrorKind::InvalidData.into())
        };
        match read() {
            Ok(p) => p,
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    diagnostics::hit::resource_profile_load_failed_count();
                    eprintln!("profiles.json: {:?}, using Balanced", e.kind());
                }
                Self::default()
            }
        }
    }
    pub fn save(self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join("profiles.json.tmp");
        let bytes = serde_json::to_vec_pretty(&self)?;
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, dir.join("profiles.json"))?;
        diagnostics::hit::resource_profile_saved_count();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::super::resource_monitor::{MemoryPressure::*, ResourceSample};
    use super::*;
    fn temp() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mst18-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap().replace(':', "_")
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn default_profile() {
        assert_eq!(Profile::default(), Profile::Balanced)
    }
    #[test]
    fn descriptions() {
        for p in Profile::ALL {
            assert!(!p.description().is_empty());
            assert!(p.details().contains("ГБ"));
        }
    }
    fn check(p: Profile, levels: [u64; 3], n: usize) {
        let mut m = ResourceMonitor::default();
        let mut g = ResourceGovernor::default();
        p.install(&mut m, &mut g);
        assert_eq!(g.policy.recent_tabs_limit, n);
        for (v, level) in levels.into_iter().zip([Elevated, High, Critical]) {
            m.record(ResourceSample {
                total_private_bytes: v * 100_000_000 - 1,
                ..Default::default()
            });
            assert!(m.latest_pressure() < level);
            m.record(ResourceSample {
                total_private_bytes: v * 100_000_000,
                ..Default::default()
            });
            assert_eq!(m.latest_pressure(), level);
        }
    }
    #[test]
    fn balanced() {
        check(Profile::Balanced, [12, 16, 24], 3)
    }
    #[test]
    fn minimal() {
        check(Profile::Minimal, [8, 12, 16], 1)
    }
    #[test]
    fn game() {
        check(Profile::Game, [6, 10, 14], 0)
    }
    #[test]
    fn work() {
        check(Profile::Work, [15, 20, 30], 5)
    }
    #[test]
    fn history() {
        let mut m = ResourceMonitor::default();
        let mut g = ResourceGovernor::default();
        for id in 1..=6 {
            g.touch(id)
        }
        Profile::Game.install(&mut m, &mut g);
        assert!(g.recent_tabs.protected_ids().is_empty());
        g.touch(2);
        Profile::Work.install(&mut m, &mut g);
        assert_eq!(g.recent_tabs.protected_ids(), [3, 4, 5, 6, 2]);
    }
    #[test]
    fn missing() {
        let d = temp();
        assert_eq!(ProfileSettings::load(&d).active, Profile::Balanced);
        fs::remove_dir(d).unwrap();
    }
    #[test]
    fn invalid() {
        let d = temp();
        for s in [
            "{",
            r#"{"version":2,"active":"game"}"#,
            r#"{"version":1,"active":"other"}"#,
        ] {
            fs::write(d.join("profiles.json"), s).unwrap();
            assert_eq!(ProfileSettings::load(&d).active, Profile::Balanced);
        }
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn roundtrip() {
        let d = temp();
        for p in Profile::ALL {
            ProfileSettings { active: p, ..Default::default() }.save(&d).unwrap();
            assert_eq!(ProfileSettings::load(&d).active, p);
        }
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn no_invented_settings() {
        let d = temp();
        let mut cfg=ProfileSettings::default(); cfg.select(Profile::Game);cfg.save(&d).unwrap();
        let v: serde_json::Value =
            serde_json::from_slice(&fs::read(d.join("profiles.json")).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({"version":1,"active":"game","renderer_process_limit":2,"disable_bfcache":true,"memory_budget_mb":0,"auto_eco_on_battery":false}));
        fs::remove_dir_all(d).unwrap();
    }
}

#[path="engine_flags.rs"]
pub(crate) mod engine_flags;
