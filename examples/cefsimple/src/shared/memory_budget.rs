//! Decimal MB, in the same units as the monitor's profile thresholds.
use super::resource_monitor::PressurePolicy;
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Budget(u32);
pub(crate) const FOCUS: i32 = 7210;
pub(crate) const APPLY: i32 = 7211;
impl Budget {
    pub fn deserialize_optional<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Option::<Self>::deserialize(d)?.unwrap_or_default())
    }
    pub fn parse(input: &str) -> Option<Self> {
        let text = input.trim();
        if text.is_empty() || !text.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        text.parse::<u32>().ok().map(Self)
    }
    pub fn mb(self) -> u32 {
        self.0
    }
    pub fn bytes(self) -> u64 {
        u64::from(self.0) * 1_000_000
    }
    pub fn policy(self) -> Option<PressurePolicy> {
        let n = self.bytes();
        (n != 0).then_some(PressurePolicy {
            elevated_private_bytes: n * 90 / 100,
            high_private_bytes: n,
            critical_private_bytes: n * 115 / 100,
        })
    }
    pub fn exceeded(self, total: u64) -> bool {
        self.0 != 0 && total > self.bytes()
    }
    pub fn summary(
        self,
        total: Option<u64>,
        active: Option<u64>,
        eligible: usize,
    ) -> (String, String) {
        let Some(p) = self.policy() else {
            return (
                "Бюджет выключен · 0 = выкл.".into(),
                "Действуют пороги профиля. Укажите целое число в МБ.".into(),
            );
        };
        let base = format!("Бюджет {} МБ", self.0);
        let thresholds = format!(
            "Elevated / High / Critical: {:.2} / {} / {:.2} МБ",
            p.elevated_private_bytes as f64 / 1e6,
            self.0,
            p.critical_private_bytes as f64 / 1e6
        );
        let Some(total) = total else {
            return (format!("{base} · нет полного замера"), thresholds);
        };
        if !self.exceeded(total) {
            return (
                format!(
                    "{base} · {:.0}%",
                    100.0 * total as f64 / self.bytes() as f64
                ),
                thresholds,
            );
        }

        let hint = if active.is_some_and(|n| self.exceeded(n)) {
            "Оценка активной вкладки выше цели. Вкладка защищена. Увеличьте бюджет или закройте тяжёлую страницу вручную."
        } else if eligible == 0 {
            "Нет доступных фоновых вкладок для выгрузки. Увеличьте бюджет или закройте ненужные вкладки."
        } else {
            "Нажмите «Освободить память» или увеличьте бюджет. Активная вкладка останется открытой."
        };
        (
            format!(
                "Превышение бюджета: {} / {} МБ",
                total.div_ceil(1_000_000),
                self.0
            ),
            format!("{base}. {hint}\n{thresholds}"),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn off() {
        assert!(Budget::default().policy().is_none());
        assert!(!Budget(0).exceeded(u64::MAX))
    }
    #[test]
    fn presets() {
        for n in [512, 1024, 1536, 2048, 3072, 4096, 8192, 1729] {
            assert_eq!(Budget::parse(&n.to_string()), Some(Budget(n)));
        }
    }
    #[test]
    fn malformed() {
        for s in ["", "-2", "1.5", "9e4", "4294967296", "abc"] {
            assert_eq!(Budget::parse(s), None)
        }
    }
    #[test]
    fn thresholds() {
        let p = Budget(1536).policy().unwrap();
        assert_eq!(
            [
                p.elevated_private_bytes,
                p.high_private_bytes,
                p.critical_private_bytes
            ],
            [1_382_400_000, 1_536_000_000, 1_766_400_000]
        );
    }
    #[test]
    fn boundary() {
        assert!(!Budget(512).exceeded(512_000_000));
        assert!(Budget(512).exceeded(512_000_001));
    }
    #[test]
    fn large() {
        assert_eq!(
            Budget(u32::MAX).policy().unwrap().critical_private_bytes,
            u64::from(u32::MAX) * 1_150_000
        )
    }
    #[test]
    fn active() {
        let (label, help) = Budget(512).summary(Some(800_000_000), Some(600_000_000), 0);
        assert!(label.contains("800 / 512 МБ"));
        assert!(help.contains("защищена"))
    }
    #[test]
    fn no_candidates() {
        assert!(
            Budget(512)
                .summary(Some(600_000_000), None, 0)
                .1
                .contains("Нет доступных")
        )
    }
    #[test]
    fn partial() {
        assert!(Budget(512).summary(None, None, 0).0.contains("нет полного"))
    }
}
#[cfg(test)]
mod integration {
    use super::super::{
        resource_governor::{GovernorAction, ResourceGovernor, TabFacts},
        resource_monitor::{MemoryPressure, ResourceMonitor, ResourceSample},
        resource_profiles::{Profile, ProfileSettings},
    };
    use super::*;
    fn high(p: Profile, b: u32) -> u64 {
        let mut m = ResourceMonitor::default();
        let mut g = ResourceGovernor::default();
        m.set_budget_policy(Budget(b).policy());
        p.install(&mut m, &mut g);
        m.effective_policy().high_private_bytes
    }
    #[test]
    fn off_profile() {
        assert_eq!(high(Profile::Balanced, 0), 1_600_000_000);
        assert_eq!(high(Profile::Work, 0), 2_000_000_000)
    }
    #[test]
    fn balanced_override() {
        assert_eq!(high(Profile::Balanced, 1536), 1_536_000_000)
    }
    #[test]
    fn minimal_override() {
        assert_eq!(high(Profile::Minimal, 3072), 3_072_000_000)
    }
    #[test]
    fn profile_switch() {
        let mut m = ResourceMonitor::default();
        let mut g = ResourceGovernor::default();
        m.set_budget_policy(Budget(1536).policy());
        for (p, n) in [
            (Profile::Balanced, 3),
            (Profile::Minimal, 1),
            (Profile::Game, 0),
            (Profile::Work, 5),
        ] {
            p.install(&mut m, &mut g);
            assert_eq!(m.effective_policy().high_private_bytes, 1_536_000_000);
            assert_eq!(g.policy.recent_tabs_limit, n)
        }
        m.set_budget_policy(None);
        assert_eq!(m.effective_policy().high_private_bytes, 2_000_000_000);
        Profile::Minimal.install(&mut m, &mut g);
        assert_eq!(m.effective_policy().high_private_bytes, 1_200_000_000);
    }
    #[test]
    fn edit() {
        let mut m = ResourceMonitor::default();
        for (input, level) in [
            ("3072", MemoryPressure::Normal),
            ("1536", MemoryPressure::High),
            ("512", MemoryPressure::Critical),
            ("0", MemoryPressure::High),
        ] {
            m.set_budget_policy(Budget::parse(input).unwrap().policy());
            m.record(ResourceSample {
                total_private_bytes: 1_550_000_000,
                ..Default::default()
            });
            assert_eq!(m.latest_pressure(), level);
        }
    }
    #[test]
    fn active_safe() {
        let mut m = ResourceMonitor::default();
        let mut g = ResourceGovernor::default();
        Profile::Game.install(&mut m, &mut g);
        m.set_budget_policy(Budget(1500).policy());
        m.record(ResourceSample {
            total_private_bytes: 2_100_000_000,
            ..Default::default()
        });
        assert_eq!(m.latest_pressure(), MemoryPressure::Critical);
        g.plan(
            &m,
            Some(7),
            &mut [TabFacts {
                id: 7,
                ..Default::default()
            }],
        );
        assert!(!g.actions_planned.iter().any(|a| matches!(
            a,
            GovernorAction::DiscardCandidate(_) | GovernorAction::DiscardBatch(_)
        )));
    }
    #[test]
    fn legacy() {
        let cfg: ProfileSettings =
            serde_json::from_str(r#"{"version":1,"active":"work"}"#).unwrap();
        assert_eq!(cfg.memory_budget_mb, Budget(0));
        assert_eq!(cfg.active, Profile::Work)
    }
    #[test]
    fn null_off() {
        let c: ProfileSettings =
            serde_json::from_str(r#"{"version":1,"active":"minimal","memory_budget_mb":null}"#)
                .unwrap();
        assert_eq!(c.active, Profile::Minimal);
        assert_eq!(c.memory_budget_mb, Budget(0));
    }
    #[test]
    fn persisted() {
        let dir = std::env::temp_dir().join(format!("budget23-{}", std::process::id()));
        let mut cfg = ProfileSettings::default();
        cfg.memory_budget_mb = Budget(1536);
        for profile in Profile::ALL {
            cfg.active = profile;
            cfg.save(&dir).unwrap();
            assert_eq!(ProfileSettings::load(&dir), cfg)
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
