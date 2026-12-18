#[path="proxy_config.rs"] pub(super) mod proxy_config;
#[path="theme.rs"] pub(super) mod theme;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};
pub(super) const TOGGLE: i32 = 7200;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    #[serde(default)] pub theme: theme::Theme,
    #[serde(default,deserialize_with="proxy_config::deserialize")]
    pub proxy:proxy_config::ProxyConfig,
    #[serde(default,skip_serializing_if="String::is_empty")] pub zapret_strategy: String,
    #[serde(default,skip_serializing_if="std::ops::Not::not")] pub zapret_enabled: bool,
    pub light: bool,
    pub mascots: u8,
    pub decor: bool,
    #[serde(default)]
    pub lite_home: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Default::default(),
            proxy:Default::default(),
            zapret_strategy: String::new(),
            zapret_enabled: false,
            light: false,
            mascots: 0,
            decor: true,
            lite_home: false,
        }
    }
}
pub(super) fn read(profile: &Path) -> Preferences {
    let file = profile.join("appearance.json");
    let mut prefs:Preferences=fs::metadata(&file)
        .ok()
        .filter(|m| m.len() < 4096)
        .and_then(|_| fs::read(file).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    prefs.theme.resolve();
    prefs
}
pub(super) fn save(profile: &Path, p: &Preferences) -> io::Result<()> {
    fs::create_dir_all(profile)?;
    let temp = profile.join("appearance.json.tmp");
    fs::write(&temp, serde_json::to_vec_pretty(p)?)?;
    fs::rename(temp, profile.join("appearance.json"))
}
pub(super) fn toggle(profile: &Path, p: &mut Preferences) -> io::Result<()> {
    let mut next = p.clone();
    next.lite_home = !next.lite_home;
    save(profile, &next)?;
    *p = next;
    Ok(())
}
pub(super) fn home(p: &Preferences, engine: &str) -> String {
    let path = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join(if p.lite_home {
            "assets/home-lite.html"
        } else {
            "assets/home.html"
        });
    let mut u = url::Url::from_file_path(path).unwrap();
    u.query_pairs_mut()
        .append_pair("theme", if p.light { "light" } else { "dark" })
        .append_pair(
            "mascots",
            match p.mascots {
                1 => "her",
                2 => "him",
                3 => "none",
                _ => "both",
            },
        )
        .append_pair("decor", if p.decor { "1" } else { "0" })
        .append_pair("engine", engine);
    u.into()
}
// Only swap the bundled filename. Keep the directory and all URL parameters exact.
pub(super) fn variant(home: &str, lite: bool) -> String {
    let Some((path, q)) = home.split_once('?') else {
        return home.into();
    };
    let Some((base, file)) = path.rsplit_once('/') else {
        return home.into();
    };
    if !home.starts_with("file:") || !matches!(file, "home.html" | "home-lite.html") {
        return home.into();
    }
    let file = if lite { "home-lite.html" } else { "home.html" };
    format!("{base}/{file}?{q}")
}
pub(super) fn matches(value: &str, home: &str) -> bool {
    value == home
        || (value.starts_with("file:")
            && value == variant(home, !home.contains("/home-lite.html?")))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn prefs() -> Preferences {
        serde_json::from_str(r#"{"light":true,"mascots":2,"decor":false}"#).unwrap()
    }
    #[test]
    fn legacy() {
        let p = prefs();
        assert!(p.light && !p.decor && !p.lite_home);
        assert_eq!(p.mascots, 2)
    }
    #[test]
    fn defaults() {
        let p: Preferences = serde_json::from_str("{}").unwrap();
        assert!(!p.lite_home && p.decor)
    }
    #[test]
    fn normal() {
        assert!(
            home(&prefs(), "google")
                .contains("/assets/home.html?theme=light&mascots=him&decor=0&engine=google")
        )
    }
    #[test]
    fn lite() {
        let mut p = prefs();
        p.lite_home = true;
        assert!(
            home(&p, "yandex")
                .contains("/assets/home-lite.html?theme=light&mascots=him&decor=0&engine=yandex")
        )
    }
    #[test]
    fn keys() {
        let mut p = prefs();
        p.lite_home = true;
        assert_eq!(
            serde_json::to_value(p).unwrap(),
            serde_json::json!({"light":true,"mascots":2,"decor":false,"lite_home":true,"theme":theme::Theme::default(),"proxy":proxy_config::ProxyConfig::default()})
        )
    }
    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("mst22-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut p = prefs();
        for expected in [true, false] {
            toggle(&dir, &mut p).unwrap();
            let saved = read(&dir);
            assert_eq!(saved.lite_home, expected);
            assert!(saved.light && !saved.decor && saved.mascots == 2)
        }
        fs::remove_dir_all(dir).unwrap()
    }
    #[test]
    fn failed_write() {
        let mut p = prefs();
        assert!(toggle(&std::env::current_exe().unwrap(), &mut p).is_err());
        assert!(!p.lite_home)
    }
    #[test]
    fn both_variants() {
        let h = home(&prefs(), "google");
        let l = variant(&h, true);
        assert!(matches(&h, &l) && matches(&l, &h));
        assert_eq!(variant(&l, false), h);
        assert!(!matches("file:///other/home-lite.html", &h));
        assert!(!matches("https://example.org", &h))
    }
    #[test]
    fn private_unchanged() {
        let p = "file:///assets/private.html";
        assert_eq!(variant(p, true), p)
    }
    #[test]
    fn palette() {
        use super::super::palette_model::{Command, Model, Step};
        let mut m = Model::new(false, false);
        m.filter("lite home");
        assert_eq!(m.hits.len(), 1);
        assert_eq!(m.key(13), Step::Run(Command::Action(TOGGLE)))
    }
}

#[cfg(test)]
mod home_search_tests{
    const FULL:&str=include_str!("../../../../assets/home.html");
    const LITE:&str=include_str!("../../../../assets/home-lite.html");
    fn order(html:&str){let select=html.split("<select id=\"engine\"").nth(1).unwrap().split("</select>").next().unwrap();let ids:Vec<_>=select.split("option value=\"").skip(1).map(|s|s.split('"').next().unwrap()).collect();assert_eq!(ids,["google","yandex","duckduckgo"]);}
    #[test]fn full_order(){order(FULL)}
    #[test]fn lite_order(){order(LITE)}
    #[test]fn ddg_forms(){for html in [FULL,LITE]{assert!(html.split("form-action").nth(1).unwrap().split('"').next().unwrap().contains("https://duckduckgo.com"))}}
    #[test]fn ddg_config(){for lite in [true,false]{let p=super::Preferences{lite_home:lite,..Default::default()};assert!(super::home(&p,"duckduckgo").contains("engine=duckduckgo"))}}
    #[test]fn previous_settings(){let p:super::Preferences=serde_json::from_str("{}").unwrap();assert!(!p.zapret_enabled);assert!(p.zapret_strategy.is_empty())}
}
