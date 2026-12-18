//! CEF-independent presentation and batch selection.
use super::super::resource_monitor::MemoryPressure;
use super::{
    TabLifecycle,
    discard_guard::{ProtectionLevel, Protections},
};

pub(super) fn bytes(n: u64) -> String {
    let (unit, scale) = match n {
        0..=999 => return format!("{n} Б"),
        1000..=999_999 => ("КБ", 1000u64),
        1_000_000..=999_999_999 => ("МБ", 1_000_000),
        1_000_000_000..=999_999_999_999 => ("ГБ", 1_000_000_000),
        _ => ("ТБ", 1_000_000_000_000),
    };
    let value = format!("{:.2}", n as f64 / scale as f64);
    format!(
        "{} {unit}",
        value.trim_end_matches('0').trim_end_matches('.')
    )
}

pub(super) fn history_line(peak: u64, avg: Option<u64>) -> String {
    match avg {
        Some(n) => format!("Пик  {}    ·    Среднее  {}", bytes(peak), bytes(n)),
        None => "Ожидаем замер памяти".into(),
    }
}
pub(super) fn processes(n: u32, ms: u64) -> String {
    format!("Процессов рендеринга  {n}    ·    {} UTC", clock(ms))
}
#[test]
fn history_empty() { assert_eq!(history_line(0, None), "Ожидаем замер памяти"); }
#[test]
fn history_mixed() {
    assert_eq!(history_line(1240000000, Some(842000000)), "Пик  1.24 ГБ    ·    Среднее  842 МБ");
}
#[test]
fn process_clock() { assert_eq!(processes(6, 61999), "Процессов рендеринга  6    ·    00:01:01 UTC"); }

pub(super) fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60)
}

pub(super) fn pressure(p: MemoryPressure, light: bool) -> (&'static str, u32) {
    use MemoryPressure::*;
    let (text, dark, pale) = match p {
        Normal => ("● Normal", 0xff65d5a5, 0xff126443),
        Elevated => ("● Elevated", 0xffedd46c, 0xff745900),
        High => ("● High", 0xffffaa62, 0xff954200),
        Critical => ("● Critical", 0xffff8890, 0xffae2036),
    };
    (text, if light { pale } else { dark })
}

pub(super) fn counts(states: impl Iterator<Item = TabLifecycle>) -> (usize, usize, usize) {
    use TabLifecycle::*;
    states.fold((0, 0, 0), |(n, loaded, gone), s| {
        (
            n + 1,
            loaded + usize::from(matches!(s, Active | Background)),
            gone + usize::from(s == Discarded),
        )
    })
}

pub(super) fn estimate(state: TabLifecycle, n: Option<u64>) -> String {
    if matches!(state, TabLifecycle::Active | TabLifecycle::Background) {
        if let Some(v) = n {
            return format!("≈ {}", bytes(v));
        }
    }
    "—".into()
}

#[derive(Default)]
pub(super) struct Selection {
    pub ids: Vec<u64>,
    pub strong: usize,
    pub blocking: usize,
}
impl Selection {
    pub fn consider(&mut self, id: u64, eligible: bool, list: &Protections) {
        use ProtectionLevel::*;
        if list.iter().any(|x| x.1 == Blocking) {
            self.blocking += 1
        } else if list.iter().any(|x| x.1 == Strong) {
            self.strong += 1
        } else if eligible {
            self.ids.push(id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::discard_guard::{ProtectionLevel::*, ProtectionReason::*};
    use super::*;
    use TabLifecycle::*;
    #[test]
    fn units() {
        for (n, t) in [
            (0, "0 Б"),
            (1000, "1 КБ"),
            (1_000_000, "1 МБ"),
            (842_000_000, "842 МБ"),
            (1_000_000_000, "1 ГБ"),
            (1_000_000_000_000, "1 ТБ"),
        ] {
            assert_eq!(bytes(n), t)
        }
    }
    #[test]
    fn rounding() {
        assert_eq!(bytes(1_239_999_999), "1.24 ГБ")
    }
    #[test]
    fn times() {
        assert_eq!(clock(90_061_000), "01:01:01")
    }
    #[test]
    fn levels() {
        use MemoryPressure::*;
        for p in [Normal, Elevated, High, Critical] {
            let (t, c) = pressure(p, false);
            assert_eq!(t, format!("● {p:?}"));
            assert_ne!(c, pressure(p, true).1)
        }
    }
    #[test]
    fn mixed() {
        assert_eq!(
            counts([Active, Background, Discarded, Dormant].into_iter()),
            (4, 2, 1)
        )
    }
    #[test]
    fn empty() {
        assert_eq!(counts(std::iter::empty()), (0, 0, 0))
    }
    #[test]
    fn all_gone() {
        assert_eq!(counts([Discarded; 4].into_iter()), (4, 0, 4))
    }
    #[test]
    fn estimates() {
        assert_eq!(estimate(Discarded, Some(123)), "—");
        assert_eq!(estimate(Background, None), "—");
        assert_eq!(estimate(Background, Some(84_000_000)), "≈ 84 МБ")
    }
    #[test]
    fn allowed() {
        let mut x = Selection::default();
        x.consider(1, true, &vec![(SpaState, Info)]);
        x.consider(2, false, &vec![]);
        assert_eq!(x.ids, [1])
    }
    #[test]
    fn protected() {
        let mut x = Selection::default();
        x.consider(1, true, &vec![(DeepScroll, Strong)]);
        x.consider(
            2,
            true,
            &vec![(UnsavedForms, Strong), (WebRtcAudio, Blocking)],
        );
        assert_eq!((x.strong, x.blocking, x.ids.len()), (1, 1, 0))
    }
}

// Native charts in logical pixels. Opaque BGRA for CefImage.
pub(super) fn percent(n:u64,base:u64)->Option<u64>{
    (base>0).then(|| ((n as u128*100+base as u128/2)/base as u128) as u64)
}

pub(super) fn chart(w:usize,h:usize,scale:usize,bg:u32,mut ink:impl FnMut(f32,f32)->(u32,f32))->Vec<u8>{
    let mut pixels=Vec::with_capacity(w*h*scale*scale*4);
    for y in 0..h*scale {
        for x in 0..w*scale {
            let (color,a)=ink((x as f32+0.5)/scale as f32,(y as f32+0.5)/scale as f32);
            for (b,c) in bg.to_le_bytes()[..3].iter().zip(color.to_le_bytes()){
                pixels.push((*b as f32+(c as f32-*b as f32)*a.clamp(0.,1.)).round() as u8);
            }
            pixels.push(255);
        }
    }
    pixels
}

pub(super) fn ring(scale:usize,pct:Option<u64>,bg:u32,fg:u32,color:u32,kind:usize)->Vec<u8>{
    use std::f32::consts::TAU;
    let angle=pct.unwrap_or(0).min(100) as f32*TAU/100.;
    let end=(28.*angle.sin(),-28.*angle.cos());
    chart(70,70,scale,bg,|x,y|{
        let (x,y)=(x-35.,y-35.);
        let r=x.hypot(y);
        let aa=|d:f32|0.5-d*scale as f32;
        if r>19. {
            let d=(r-28.).abs()-3.4;
            if d>1. {return (bg,0.)}
            if angle>0. && x.atan2(-y).rem_euclid(TAU)<=angle {return (color,aa(d))}
            let cap=x.hypot(y+28.).min((x-end.0).hypot(y-end.1))-3.4;
            if angle>0. && cap<0.5/scale as f32 {return (color,aa(cap))}
            return (fg,aa(d).min(1.)*0.13)
        }
        let rect=|cx:f32,cy:f32,w:f32,h:f32| {
            let u=(x-cx).abs()-w+2.;
            let v=(y-cy).abs()-h+2.;
            u.max(0.).hypot(v.max(0.))+u.max(v).min(0.)-2.
        };
        let shape=match kind {
            0=>{ // memory chip
                let mut d=rect(0.,0.,9.,9.).abs().min(rect(0.,0.,4.,4.).abs());
                for i in [-5.,0.,5.]{
                    d=d.min((x-i).abs().max((y.abs()-11.).abs()-1.))
                       .min((y-i).abs().max((x.abs()-11.).abs()-1.));
                }
                d
            }
            1=>rect(2.,2.,9.,7.).abs().min(rect(-2.,-2.,9.,7.).abs().max(1.-rect(2.,2.,9.,7.))),
            _=>rect(0.,-2.,12.,8.).abs().min(x.abs().max((y-8.).abs()-2.)).min((y-11.).abs().max(x.abs()-5.))
        };
        (color,aa(shape-0.95))
    })
}

pub(super) fn trend(scale:usize,values:&[u64],bg:u32,color:u32)->Vec<u8>{
    let top=values.iter().max().copied().unwrap_or(1).max(1) as f32;
    chart(312,42,scale,bg,|x,y|{
        if values.is_empty(){return (bg,0.)}
        let t=x/312.*(values.len()-1) as f32;
        let i=t.floor() as usize;
        let a=values[i] as f32;
        let b=values[(i+1).min(values.len()-1)] as f32;
        let line=38.-32.*(a+(b-a)*t.fract())/top;
        let dy=y-line;
        (color,if dy.abs()<1.6{(1.6-dy.abs()).min(1.)}else if dy>0.{0.24*(42.-y)/36.}else{0.})
    })
}
#[test] fn ratio_limits(){assert_eq!(percent(1,0),None);assert_eq!(percent(7,6),Some(117));}
#[test] fn two_scales(){for s in [1,2]{assert_eq!(ring(s,Some(77),0,1,2,0).len(),70*70*s*s*4);}}
#[test] fn flat_chart(){assert_eq!(trend(1,&[0],0,1).len(),312*42*4);}

#[path="bypass_status.rs"]
pub(super) mod bypass;
