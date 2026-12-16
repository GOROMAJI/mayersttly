use super::*;
use discard_guard::{ProtectionLevel, ProtectionReason::*, Protections};
pub(super) fn set(t: &mut Tab, flags: [bool; 5]) {
    discard_guard::apply_flags(
        [
            &mut t.webrtc_audio,
            &mut t.webrtc_video,
            &mut t.screen_share,
            &mut t.unsaved_forms,
            &mut t.focus_in_editable,
        ],
        flags,
    );
}
pub(super) fn report(
    s: &State,
    id: u64,
    b: Option<&Browser>,
    f: Option<&Frame>,
    source: ProcessId,
    m: Option<&ProcessMessage>,
) -> bool {
    let (Some(b), Some(f), Some(m)) = (b, f, m) else {
        return false;
    };
    if source != ProcessId::RENDERER || CefString::from(&m.name()).to_string() != "mayer.protection"
    {
        return false;
    }
    if f.is_main() == 0 || f.is_valid() == 0 {
        return true;
    }
    let Some(main) = b.main_frame() else {
        return true;
    };
    if CefString::from(&main.identifier()).to_string()
        != CefString::from(&f.identifier()).to_string()
    {
        return true;
    }
    let Some(a) = m.argument_list() else {
        return true;
    };
    if a.size() != 5 || (0..5).any(|i| a.get_type(i) != ValueType::BOOL) {
        return true;
    }
    let flags = std::array::from_fn(|i| a.bool(i) != 0);
    let bid = b.identifier();
    let mut d = s.borrow_mut();
    if d.site.browsers.get(&bid) == Some(&id) {
        if let Some(t) = d.tabs.iter_mut().find(|t| {
            t.id == id && matches!(t.lifecycle, TabLifecycle::Active | TabLifecycle::Background)
        }) {
            set(t, flags);
        }
    }
    true
}
pub(super) fn protections_for(d: &Shell, t: &Tab) -> Protections {
    discard_guard::protections_for(
        scroll::discard_warnings_for(t),
        media::protections(&d.media, t.id),
        d.library.downloading(t.id),
        [
            t.webrtc_audio,
            t.webrtc_video,
            t.screen_share,
            t.unsaved_forms,
            t.focus_in_editable,
        ],
    )
}
pub(super) fn info(list: &Protections) {
    for (_, l) in list {
        if *l == ProtectionLevel::Info {
            diagnostics::hit::discard_info_count();
        }
    }
}
pub(super) fn record(result: &Result<(), DiscardError>) {
    use diagnostics::hit::*;
    match result {
        Err(DiscardError::Blocked(r)) => match r {
            WebRtcAudio => discard_blocked_webrtc_audio_count(),
            WebRtcVideo => discard_blocked_webrtc_video_count(),
            ScreenShare => discard_blocked_screen_share_count(),
            ActiveDownload => discard_blocked_download_count(),
            _ => discard_blocked_strong_count(),
        },
        Err(DiscardError::NeedsConfirmation(reasons)) => {
            for r in reasons {
                match r {
                    PostNavigation => discard_needs_confirm_post_count(),
                    UnsavedForms => discard_needs_confirm_forms_count(),
                    DeepScroll => discard_needs_confirm_deep_scroll_count(),
                    MediaSession => discard_needs_confirm_media_count(),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}
