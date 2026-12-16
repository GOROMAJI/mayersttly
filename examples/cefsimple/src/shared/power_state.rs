//! Windows power snapshots and mutually exclusive temporary modes.
use super::resource_profiles::Profile;
pub(crate) const TOGGLE: i32 = 7220;
pub(crate) const AUTO: i32 = 7221;
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
pub(crate) enum Supply {
    Ac = 0,
    Battery = 1,
    #[default]
    Unknown = 2,
    None = 3,
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Power {
    pub source: Supply,
    pub percent: Option<u8>,
}
impl Power {
    pub fn decode(ac: u8, flag: u8, pct: u8) -> Self {
        let source = if flag != 255 && flag & 128 != 0 {
            Supply::None
        } else {
            match ac {
                1 => Supply::Ac,
                0 if flag != 255 => Supply::Battery,
                _ => Supply::Unknown,
            }
        };
        Self {
            source,
            percent: (source != Supply::None && pct <= 100).then_some(pct),
        }
    }
    pub fn label(self) -> String {
        let name = match self.source {
            Supply::Ac => "Сеть",
            Supply::Battery => "Батарея",
            Supply::Unknown => "Питание н/д",
            Supply::None => "Без батареи",
        };
        self.percent
            .map_or_else(|| name.into(), |n| format!("{name} {n}%"))
    }
}
#[cfg(windows)]
pub(crate) fn read() -> Power {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    // SYSTEM_POWER_STATUS from the Windows SDK. The workspace enables
    // LibraryLoader but not Win32_System_Power.
    #[repr(C)]
    #[derive(Default)]
    struct Status {
        ac: u8,
        flag: u8,
        percent: u8,
        saver: u8,
        seconds: u32,
        full: u32,
    }
    const _: () = assert!(std::mem::size_of::<Status>() == 12);
    type Query = unsafe extern "system" fn(*mut Status) -> windows_sys::core::BOOL;
    static API: std::sync::OnceLock<Option<Query>> = std::sync::OnceLock::new();
    // SAFETY: kernel32 remains loaded throughout the process. The export
    // takes one writable SYSTEM_POWER_STATUS and returns BOOL.
    let Some(query) = API.get_or_init(|| unsafe {
        let module = GetModuleHandleW(windows_sys::w!("kernel32.dll"));
        if module.is_null() {
            return None;
        }
        let proc = GetProcAddress(module, c"GetSystemPowerStatus".as_ptr().cast())?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            Query,
        >(proc))
    }) else {
        return Power::default();
    };
    let mut s = Status::default();
    // SAFETY: s is writable and lives through this synchronous call.
    if unsafe { query(&mut s) } == 0 {
        return Power::default();
    }
    Power::decode(s.ac, s.flag, s.percent)
}
#[cfg(not(windows))]
pub(crate) fn read() -> Power {
    Power::default()
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Normal,
    Game,
    Manual,
    Automatic,
}
impl Mode {
    pub fn eco(self) -> bool {
        matches!(self, Self::Manual | Self::Automatic)
    }
    pub fn profile(self, base: Profile) -> Profile {
        match self {
            Self::Normal => base,
            Self::Game => Profile::Game,
            _ => Profile::Minimal,
        }
    }
    pub fn message(self) -> &'static str {
        match self {
            Self::Game => "game-on",
            Self::Normal => "game-off",
            _ => "eco-on",
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Event {
    Sample(Power),
    Setting,
    ToggleEco,
    ToggleGame,
}
#[derive(Default)]
pub(crate) struct Energy {
    pub mode: Mode,
    pub power: Power,
    paused: bool,
}
impl Energy {
    pub fn update(&mut self, event: Event, auto: bool) -> bool {
        use Mode::*;
        let old = self.mode;
        match event {
            Event::ToggleEco => {
                if old.eco() {
                    self.mode = Normal;
                    self.paused =
                        auto && matches!(self.power.source, Supply::Battery | Supply::Unknown)
                } else {
                    self.mode = Manual;
                    self.paused = false
                }
            }
            Event::ToggleGame if old != Game => self.mode = Game,
            e => {
                match e {
                    Event::Sample(p) => {
                        self.power = p;
                        if matches!(p.source, Supply::Ac | Supply::None) {
                            self.paused = false
                        }
                    }
                    Event::Setting => self.paused = false,
                    Event::ToggleGame => self.mode = Normal,
                    _ => unreachable!(),
                }
                if self.mode == Automatic
                    && (!auto || matches!(self.power.source, Supply::Ac | Supply::None))
                {
                    self.mode = Normal
                }
                if self.mode == Normal
                    && auto
                    && !self.paused
                    && self.power.source == Supply::Battery
                {
                    self.mode = Automatic
                }
            }
        }
        old != self.mode
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use Event::*;
    use Mode::*;
    fn battery() -> Event {
        Sample(Power::decode(0, 1, 75))
    }
    fn ac() -> Event {
        Sample(Power::decode(1, 8, 90))
    }
    #[test]
    fn detect() {
        for (a, b, code) in [
            (0, 1, 1),
            (1, 8, 0),
            (255, 255, 2),
            (1, 128, 3),
            (0, 255, 2),
        ] {
            assert_eq!(Power::decode(a, b, 85).source as u64, code)
        }
    }
    #[test]
    fn percent() {
        for n in [0, 1, 100, 101, 255] {
            assert_eq!(Power::decode(0, 1, n).percent, (n <= 100).then_some(n))
        }
        assert_eq!(Power::decode(1, 128, 50).percent, None)
    }
    #[test]
    fn system_probe() {
        let p = read();
        println!("Power: {p:?}");
        assert!(p.percent.is_none_or(|v| v <= 100))
    }
    #[test]
    fn automatic() {
        let mut e = Energy::default();
        assert!(e.update(battery(), true));
        assert_eq!(e.mode, Automatic);
        assert!(!e.update(battery(), true));
        assert!(e.update(ac(), true));
        assert_eq!(e.mode, Normal)
    }
    #[test]
    fn opt_in() {
        let mut e = Energy::default();
        assert!(!e.update(battery(), false));
        assert!(e.update(Setting, true));
        assert!(e.update(Setting, false));
        assert_eq!(e.mode, Normal)
    }
    #[test]
    fn manual_ac() {
        let mut e = Energy::default();
        e.update(ToggleEco, true);
        e.update(battery(), true);
        e.update(ac(), true);
        assert_eq!(e.mode, Manual)
    }
    #[test]
    fn manual_off() {
        let mut e = Energy::default();
        e.update(battery(), true);
        e.update(ToggleEco, true);
        e.update(battery(), true);
        assert_eq!(e.mode, Normal);
        e.update(ac(), true);
        e.update(battery(), true);
        assert_eq!(e.mode, Automatic)
    }
    #[test]
    fn desktop() {
        let mut e = Energy::default();
        e.update(Sample(Power::decode(1, 128, 255)), true);
        assert_eq!(e.mode, Normal);
        e.update(ToggleEco, true);
        assert_eq!(e.mode, Manual)
    }
    #[test]
    fn game_priority() {
        let mut e = Energy::default();
        e.update(ToggleEco, true);
        e.update(ToggleGame, true);
        e.update(battery(), true);
        assert_eq!(e.mode, Game);
        e.update(ToggleGame, true);
        assert_eq!(e.mode, Automatic)
    }
    #[test]
    fn eco_replaces_game() {
        let mut e = Energy::default();
        e.update(ToggleGame, false);
        e.update(ToggleEco, false);
        assert_eq!(e.mode, Manual);
        assert_eq!(e.mode.message(), "eco-on");
        e.update(ToggleEco, false);
        assert_eq!(e.mode.profile(Profile::Work), Profile::Work)
    }
    #[test]
    fn unknown() {
        let mut e = Energy::default();
        e.update(battery(), true);
        e.update(Sample(Power::default()), true);
        assert_eq!(e.mode, Automatic)
    }
    #[test]
    fn policy() {
        use super::super::{
            memory_budget::Budget, resource_governor::ResourceGovernor,
            resource_monitor::ResourceMonitor,
        };
        let mut m = ResourceMonitor::default();
        let mut g = ResourceGovernor::default();
        Manual.profile(Profile::Work).install(&mut m, &mut g);
        assert_eq!(g.policy.recent_tabs_limit, 1);
        assert_eq!(m.effective_policy().high_private_bytes, 1_200_000_000);
        m.set_budget_policy(Budget::parse("1536").unwrap().policy());
        Automatic.profile(Profile::Work).install(&mut m, &mut g);
        assert_eq!(m.effective_policy().high_private_bytes, 1_536_000_000)
    }
    #[test]
    fn storage() {
        use super::super::resource_profiles::ProfileSettings;
        let mut cfg: ProfileSettings =
            serde_json::from_str(r#"{"version":1,"active":"work","memory_budget_mb":1536}"#)
                .unwrap();
        assert!(!cfg.auto_eco_on_battery);
        cfg.auto_eco_on_battery = true;
        let path = std::env::temp_dir().join(format!("mst24-{}", std::process::id()));
        cfg.save(&path).unwrap();
        assert_eq!(ProfileSettings::load(&path), cfg);
        std::fs::remove_dir_all(path).unwrap()
    }
}
