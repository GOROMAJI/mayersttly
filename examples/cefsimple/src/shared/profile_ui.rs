use super::{
    State, diagnostics,
    profile_transfer::{self, Mark, Package},
    snapshot,
};
use std::{
    cell::RefCell,
    ffi::{OsString, c_void},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
};
use windows_sys::Win32::UI::{Controls::Dialogs::*, WindowsAndMessaging::*};
thread_local! {static PENDING:RefCell<Option<(PathBuf,Package)>>=const{RefCell::new(None)};}
type Owner = *mut c_void;
fn message(owner: Owner, text: &str, flags: u32) -> i32 {
    let title: Vec<_> = "Профиль · MayerSttly\0".encode_utf16().collect();
    let body: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(owner, body.as_ptr(), title.as_ptr(), flags) }
}
fn choose(owner: Owner, export: bool, date: &str) -> Result<Option<PathBuf>, String> {
    let mut buf = vec![0u16; 32768];
    if export {
        let name = format!("mayersttly-profile-{}-{}.zip", env!("CARGO_PKG_VERSION"), date.replace(':', ""));
        for (a, b) in buf.iter_mut().zip(name.encode_utf16()) {
            *a = b
        }
    }
    let filter: Vec<_> = "Профиль MayerSttly (*.zip)\0*.zip\0\0"
        .encode_utf16()
        .collect();
    let ext: Vec<_> = "zip\0".encode_utf16().collect();
    let mut a = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        lpstrDefExt: ext.as_ptr(),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if export {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let ok = unsafe {
        if export {
            GetSaveFileNameW(&mut a)
        } else {
            GetOpenFileNameW(&mut a)
        }
    };
    if ok == 0 {
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 {
            Ok(None)
        } else {
            Err(format!("Ошибка выбора файла {code}"))
        };
    }
    let end = buf.iter().position(|v| *v == 0).unwrap_or(buf.len());
    let path = PathBuf::from(OsString::from_wide(&buf[..end]));
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        return Err("Выберите файл .zip".into());
    }
    Ok(Some(path))
}
pub(super) fn action(s: &State, export: bool) {
    use cef::ImplWindow;
    let owner = {
        let d = s.borrow();
        if d.private || d.closing {
            return;
        }
        let Some(w) = &d.window else { return };
        w.window_handle().0 as Owner
    };
    if let Err(e) = transfer(s, export, owner) {
        if !export {
            diagnostics::hit::profile_import_errors_count()
        }
        message(owner, &e, MB_ICONERROR);
    }
}
fn transfer(s: &State, export: bool, owner: Owner) -> Result<(), String> {
    let date = profile_transfer::iso(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    );
    let Some(path) = choose(owner, export, &date)? else {
        return Ok(());
    };
    if export {
        let pack = {
            let d = s.borrow();
            Package {
                date,
                appearance: d.appearance.clone(),
                profiles: d.profile_settings,
                marks: d
                    .library
                    .data
                    .bookmarks
                    .iter()
                    .map(|b| Mark {
                        url: b.url.clone(),
                        title: b.title.clone(),
                    })
                    .collect(),
                session: snapshot(&d),
            }
        };
        let raw = pack.export()?;
        profile_transfer::write(&path, &raw)?;
        diagnostics::profile_export(raw.len());
        message(
            owner,
            &format!(
                "Экспортировано в {}\nАрхив содержит адреса вкладок и закладок. Храните его в безопасном месте.",
                path.display()
            ),
            MB_ICONINFORMATION,
        );
    } else {
        let pack = Package::read(&path)?;
        let a = &pack.appearance;
        let proxy = if a.proxy.enabled {
            format!("{}:{}", a.proxy.host, a.proxy.port)
        } else {
            "выключен".into()
        };
        let text = format!(
            "MayerSttly · формат 1 · {}\nЗакладки: {}   Вкладки: {}   Группы: {}\nПрофиль: {:?}   Тема: {:?}\nSOCKS5: {}\nИзоляция сайтов: {}\nZapret: {} · {}\n\nИмпорт перезапишет настройки, закладки и сессию при выходе из браузера. Местная история и загрузки сохранятся.\n\nИспользуйте только доверенный архив. Продолжить?",
            pack.date,
            pack.marks.len(),
            pack.session.tabs.len(),
            pack.session.groups.len(),
            pack.profiles.active,
            a.theme.base,
            proxy,
            if a.disable_site_isolation {
                "ОТКЛЮЧЕНА"
            } else {
                "включена"
            },
            if a.zapret_enabled {
                "включён"
            } else {
                "выключен"
            },
            a.zapret_strategy
        );
        if message(owner, &text, MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) == IDYES {
            PENDING.with(|p| *p.borrow_mut() = Some((s.borrow().profile.clone(), pack)));
            message(
                owner,
                "Импорт подготовлен. Закройте все окна MayerSttly обычным способом, затем запустите браузер снова. До выхода действуют прежние настройки.",
                MB_ICONINFORMATION,
            );
        }
    }
    Ok(())
}
// Only after every window has flushed its library and session. No pending
// file in the profile can trigger an unconfirmed import on startup.
pub(super) fn finish() {
    if let Some((dir, p)) = PENDING.with(|v| v.take()) {
        match p.install(&dir) {
            Ok(()) => diagnostics::hit::profile_import_count(),
            Err(e) => {
                diagnostics::hit::profile_import_errors_count();
                message(
                    std::ptr::null_mut(),
                    &format!("Не удалось применить профиль.\n{e}"),
                    MB_ICONERROR,
                );
            }
        }
    }
}
