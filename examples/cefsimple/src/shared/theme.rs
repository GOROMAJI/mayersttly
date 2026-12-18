use serde::{Deserialize, Serialize};
macro_rules! options {
 ($name:ident,$($v:ident),+) => {
 #[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
 #[serde(rename_all="snake_case")]
 pub enum $name {$($v),+}
 impl $name { pub fn next(self)->Self { let a=[$(Self::$v),+]; a[(a.iter().position(|x| *x==self).unwrap()+1)%a.len()] } }
 }
}
options!(Base, Dark, Light, System);
options!(Shape, Rounded, Square, Pill);
options!(Fill, Surface, Accent, Custom);
options!(Density, Normal, Compact, Comfortable);
options!(Style, Smooth, PixelArt);
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub base: Base,
    pub accent: String,
    pub tab_shape: Shape,
    pub tab_border_width: u8,
    pub tab_border_color: Option<String>,
    pub tab_active_fill: Fill,
    pub custom_fill: String,
    pub panel_border_width: u8,
    pub panel_border_color: Option<String>,
    pub panel_radius: u8,
    pub density: Density,
    pub render_style: Style,
    pub high_contrast: bool,
    #[serde(skip)]
    pub system_light: bool,
}
pub const NAMES: [&str; 7] = [
    "Тёмная",
    "Светлая",
    "Системная",
    "Пиксельная",
    "Минимализм",
    "Высокий контраст",
    "Своя",
];
impl Default for Theme {
    fn default() -> Self {
        Self {
            base: Base::Dark,
            accent: "#E5A4B5".into(),
            tab_shape: Shape::Rounded,
            tab_border_width: 0,
            tab_border_color: None,
            tab_active_fill: Fill::Surface,
            custom_fill: "#284568".into(),
            panel_border_width: 0,
            panel_border_color: None,
            panel_radius: 8,
            density: Density::Normal,
            render_style: Style::Smooth,
            high_contrast: false,
            system_light: false,
        }
    }
}
pub fn hex(s: &str) -> Option<u32> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(0xff000000 | u32::from_str_radix(h, 16).ok()?)
}
pub fn contrast(rgb: u32) -> u32 {
    let channel = |n: u32| {
        let v = ((rgb >> n) & 255) as f64 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    if 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0) > 0.1791288 {
        0xff000000
    } else {
        0xffffffff
    }
}
impl Density {
    pub fn pad(self, n: i32) -> i32 {
        (n * match self {
            Self::Normal => 100,
            Self::Compact => 65,
            Self::Comfortable => 120,
        } + 50)
            / 100
    }
    pub fn delta(self) -> i32 {
        self.pad(10) - 10
    }
}
impl Theme {
    pub fn preset(i: usize) -> Self {
        let mut t = Self::default();
        match i {
            1 => {
                t.base = Base::Light;
                t.accent = "#863248".into()
            }
            2 => t.base = Base::System,
            3 => {
                t.render_style = Style::PixelArt;
                t.tab_shape = Shape::Square;
                t.panel_radius = 0;
                t.tab_border_width = 1;
                t.panel_border_width = 1;
                t.accent = "#66FFD1".into();
                t.tab_active_fill = Fill::Accent
            }
            4 => {
                t.tab_shape = Shape::Square;
                t.panel_radius = 0;
                t.density = Density::Compact
            }
            5 => {
                t.high_contrast = true;
                t.tab_shape = Shape::Square;
                t.panel_radius = 0;
                t.tab_border_width = 2;
                t.panel_border_width = 2;
                t.tab_active_fill = Fill::Accent;
                t.accent = "#FFFF00".into()
            }
            _ => {}
        }
        t
    }
    pub fn index(&self) -> usize {
        (0..6)
            .find(|&i| {
                let mut t = Self::preset(i);
                t.system_light = self.system_light;
                t == *self
            })
            .unwrap_or(6)
    }
    pub fn resolve(&mut self) {
        self.system_light = self.base == Base::System && os_light();
        self.panel_radius = self.panel_radius.min(12);
        self.tab_border_width = self.tab_border_width.min(2);
        self.panel_border_width = self.panel_border_width.min(2);
        if hex(&self.accent).is_none() {
            self.accent = Self::default().accent
        }
    }
    pub fn light(&self) -> bool {
        self.base == Base::Light || self.base == Base::System && self.system_light
    }
    pub fn pixel(&self) -> bool {
        self.render_style == Style::PixelArt
    }
    pub fn radius(&self) -> u8 {
        if self.pixel() { 0 } else { self.panel_radius }
    }
    pub fn tab_radius(&self, h: u8) -> u8 {
        if self.pixel() {
            0
        } else {
            match self.tab_shape {
                Shape::Square => 0,
                Shape::Rounded => 8.min(h / 2),
                Shape::Pill => h / 2,
            }
        }
    }
    pub fn font(&self) -> &'static str {
        if self.pixel() {
            "Consolas, monospace, 13px"
        } else {
            "Segoe UI Variable, Segoe UI, 13px"
        }
    }
    pub fn muted(&self) -> u32 {
        if self.high_contrast {
            self.colors().1
        } else if self.light() {
            0xff64616d
        } else {
            0xffaaa9b5
        }
    }
    pub fn colors(&self) -> (u32, u32, u32, u32) {
        let a = hex(&self.accent).unwrap_or(0xffe5a4b5);
        if self.high_contrast {
            if self.light() {
                (0xffffffff, 0xff000000, 0xffeeeeee, a)
            } else {
                (0xff000000, 0xffffffff, 0xff161616, a)
            }
        } else if self.light() {
            (0xfff4f2ee, 0xff24232a, 0xffe9e6e1, a)
        } else {
            (0xff0d0e12, 0xffeeeae3, 0xff1d1e26, a)
        }
    }
    pub fn ink(&self) -> u32 {
        let (_, fg, _, a) = self.colors();
        if contrast(a) == contrast(fg) { a } else { fg }
    }
    pub fn border(&self, tab: bool) -> u32 {
        let c = if tab {
            &self.tab_border_color
        } else {
            &self.panel_border_color
        };
        c.as_deref().and_then(hex).unwrap_or(self.colors().3)
    }
    pub fn active(&self) -> (u32, u32) {
        let (_, _, surface, a) = self.colors();
        match self.tab_active_fill {
            Fill::Surface => (surface, self.ink()),
            Fill::Accent => (a, contrast(a)),
            Fill::Custom => {
                let c = hex(&self.custom_fill).unwrap_or(a);
                (c, contrast(c))
            }
        }
    }
}
#[cfg(windows)]
fn os_light() -> bool {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            h: isize,
            key: *const u16,
            name: *const u16,
            flags: u32,
            ty: *mut u32,
            data: *mut u32,
            size: *mut u32,
        ) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let mut value = 0;
    unsafe {
        RegGetValueW(
            -2147483647,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            16,
            std::ptr::null_mut(),
            &mut value,
            &mut 4,
        ) == 0
            && value != 0
    }
}
#[cfg(not(windows))]
fn os_light() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::super::Preferences;
    use super::*;
    #[test]
    fn defaults() {
        let t = Theme::default();
        assert_eq!(t.base, Base::Dark);
        assert_eq!(t.index(), 0);
        assert_eq!(t.density, Density::Normal);
    }
    #[test]
    fn light() {
        assert!(Theme::preset(1).light());
    }
    #[test]
    fn system() {
        let mut t = Theme::preset(2);
        t.system_light = true;
        assert!(t.light());
        assert_eq!(t.index(), 2);
    }
    #[test]
    fn pixel() {
        let t = Theme::preset(3);
        assert_eq!(
            (t.radius(), t.tab_border_width, t.panel_border_width),
            (0, 1, 1)
        );
        assert!(t.font().contains("Consolas"));
    }
    #[test]
    fn minimal() {
        let t = Theme::preset(4);
        assert_eq!(
            (t.density, t.tab_border_width, t.panel_radius),
            (Density::Compact, 0, 0)
        );
    }
    #[test]
    fn high() {
        let t = Theme::preset(5);
        assert_eq!(t.colors().0, 0xff000000);
        assert_eq!(t.active(), (0xffffff00, 0xff000000));
    }
    #[test]
    fn legacy() {
        let p: Preferences =
            serde_json::from_str(r#"{"light":true,"mascots":2,"decor":false,"lite_home":true}"#)
                .unwrap();
        assert!(p.light && p.lite_home && !p.decor);
        assert_eq!(p.mascots, 2);
        assert_eq!(p.theme, Theme::default());
    }
    #[test]
    fn roundtrip() {
        for i in 0..6 {
            let p = Preferences {
                theme: Theme::preset(i),
                ..Default::default()
            };
            let v = serde_json::to_value(&p).unwrap();
            assert_eq!(
                serde_json::from_value::<Preferences>(v).unwrap().theme,
                p.theme
            );
        }
    }
    #[test]
    fn accent() {
        let mut t = Theme::preset(3);
        t.accent = "#000022".into();
        assert_eq!(t.active().1, 0xffffffff);
        t.accent = "#ffffff".into();
        assert_eq!(t.active().1, 0xff000000);
    }
    #[test]
    fn invalid() {
        for s in ["123456", "#ffffff00", "#+12345", "#中文"] {
            assert_eq!(hex(s), None)
        }
    }
    #[test]
    fn padding() {
        assert_eq!(
            [Density::Compact, Density::Normal, Density::Comfortable].map(|d| d.pad(20)),
            [13, 20, 24]
        );
    }
    #[test]
    fn shape() {
        let mut t = Theme::default();
        assert_eq!(t.tab_radius(28), 8);
        t.tab_shape = Shape::Pill;
        assert_eq!(t.tab_radius(28), 14);
        t.render_style = Style::PixelArt;
        assert_eq!(t.tab_radius(28), 0);
    }
    #[test]
    fn custom() {
        let mut t = Theme::default();
        t.tab_border_color = Some("#123ABC".into());
        assert_eq!(t.border(true), 0xff123abc);
        assert_eq!(t.index(), 6);
    }
}
