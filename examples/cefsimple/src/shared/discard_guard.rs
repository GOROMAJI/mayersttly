//! Policy only. No CEF handles or page data.
use super::{manual_discard, scroll_state::DiscardWarning};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionLevel {
    Info,
    Strong,
    Blocking,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionReason {
    PostNavigation,
    BackForwardHistory,
    SpaState,
    DeepScroll,
    MediaSession,
    MediaPending,
    ActiveDownload,
    WebRtcAudio,
    WebRtcVideo,
    ScreenShare,
    UnsavedForms,
    FocusInEditable,
}
use ProtectionLevel::*;
use ProtectionReason::*;
impl ProtectionReason {
    pub fn level(self) -> ProtectionLevel {
        match self {
            // Never interrupt a transfer, capture or presentation.
            ActiveDownload | WebRtcAudio | WebRtcVideo | ScreenShare => Blocking,
            // Interrupting playback, losing input/position or revisiting POST requires consent.
            PostNavigation | DeepScroll | MediaSession | UnsavedForms => Strong,
            // History and SPA are hints. Focus and pending probes alone do not imply edits.
            BackForwardHistory | SpaState | MediaPending | FocusInEditable => Info,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiscardError {
    Lifecycle(manual_discard::DiscardError),
    Blocked(ProtectionReason),
    NeedsConfirmation(Vec<ProtectionReason>),
}
impl From<manual_discard::DiscardError> for DiscardError {
    fn from(e: manual_discard::DiscardError) -> Self {
        Self::Lifecycle(e)
    }
}
pub type Protections = Vec<(ProtectionReason, ProtectionLevel)>;
pub fn protections_for(
    warnings: Vec<DiscardWarning>,
    media: (bool, bool),
    download: bool,
    flags: [bool; 5],
) -> Protections {
    let mut list = Protections::new();
    for w in warnings {
        let r = match w {
            DiscardWarning::PostNavigation => PostNavigation,
            DiscardWarning::BackForwardHistory => BackForwardHistory,
            DiscardWarning::SpaState => SpaState,
            DiscardWarning::DeepScroll => DeepScroll,
        };
        list.push((r, r.level()));
    }
    for (on, r) in [media.0, media.1, download].into_iter().chain(flags).zip([
        MediaSession,
        MediaPending,
        ActiveDownload,
        WebRtcAudio,
        WebRtcVideo,
        ScreenShare,
        UnsavedForms,
        FocusInEditable,
    ]) {
        if on {
            list.push((r, r.level()))
        }
    }
    list
}
pub fn authorize(
    list: &Protections,
    force: bool,
    confirmed: &[ProtectionReason],
) -> Result<(), DiscardError> {
    if let Some(&(r, _)) = list.iter().find(|(_, l)| *l == Blocking) {
        return Err(DiscardError::Blocked(r));
    }
    let mut ask = vec![];
    for &(r, l) in list {
        if l == Strong {
            if !force {
                return Err(DiscardError::Blocked(r));
            }
            if !confirmed.contains(&r) {
                ask.push(r)
            }
        }
    }
    if ask.is_empty() {
        Ok(())
    } else {
        Err(DiscardError::NeedsConfirmation(ask))
    }
}
pub fn apply_flags([a, b, c, d, e]: [&mut bool; 5], flags: [bool; 5]) {
    [*a, *b, *c, *d, *e] = flags;
}
#[cfg(test)]
mod tests {
    use super::*;
    macro_rules! reason {
        ($name:ident,$n:expr,$level:ident) => {
            #[test]
            fn $name() {
                let mut inputs = [false; 12];
                inputs[$n] = true;
                let w = [
                    DiscardWarning::PostNavigation,
                    DiscardWarning::BackForwardHistory,
                    DiscardWarning::SpaState,
                    DiscardWarning::DeepScroll,
                ]
                .into_iter()
                .zip(inputs)
                .filter_map(|(r, b)| b.then_some(r))
                .collect();
                let p = protections_for(
                    w,
                    (inputs[4], inputs[5]),
                    inputs[6],
                    inputs[7..].try_into().unwrap(),
                );
                assert_eq!(p, [(ProtectionReason::$name, $level)]);
                for force in [false, true] {
                    for confirmed in [false, true] {
                        let result = authorize(
                            &p,
                            force,
                            if confirmed {
                                std::slice::from_ref(&ProtectionReason::$name)
                            } else {
                                &[]
                            },
                        );
                        let expected = match $level {
                            Blocking => Err(DiscardError::Blocked(ProtectionReason::$name)),
                            Strong if !force => Err(DiscardError::Blocked(ProtectionReason::$name)),
                            Strong if !confirmed => Err(DiscardError::NeedsConfirmation(vec![
                                ProtectionReason::$name,
                            ])),
                            _ => Ok(()),
                        };
                        assert_eq!(result, expected);
                    }
                }
            }
        };
    }
    #[allow(non_snake_case)]
    mod cases {
        use super::*;
        reason!(PostNavigation, 0, Strong);
        reason!(BackForwardHistory, 1, Info);
        reason!(SpaState, 2, Info);
        reason!(DeepScroll, 3, Strong);
        reason!(MediaSession, 4, Strong);
        reason!(MediaPending, 5, Info);
        reason!(ActiveDownload, 6, Blocking);
        reason!(WebRtcAudio, 7, Blocking);
        reason!(WebRtcVideo, 8, Blocking);
        reason!(ScreenShare, 9, Blocking);
        reason!(UnsavedForms, 10, Strong);
        reason!(FocusInEditable, 11, Info);
    }
    #[test]
    fn new_capture_overrides_consent() {
        let p = protections_for(vec![], (true, true), false, [true; 5]);
        assert_eq!(
            authorize(&p, true, &[MediaSession, UnsavedForms]),
            Err(DiscardError::Blocked(WebRtcAudio))
        );
    }
    #[test]
    fn consent_scoped() {
        let p = protections_for(
            vec![],
            (true, true),
            false,
            [false, false, false, true, false],
        );
        assert_eq!(
            authorize(&p, true, &[MediaSession]),
            Err(DiscardError::NeedsConfirmation(vec![UnsavedForms]))
        );
    }
    #[test]
    fn mock_message_and_reset() {
        let mut tab = [true; 5];
        apply_flags(tab.each_mut(), [true, false, false, true, false]);
        assert!(tab[0] && !tab[2] && tab[3]);
        apply_flags(tab.each_mut(), [false; 5]);
        assert_eq!(tab, [false; 5]);
    }
    #[test]
    fn empty() {
        assert_eq!(authorize(&vec![], false, &[]), Ok(()));
    }
}
