use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};
type Res<T> = Result<T, String>;
pub fn root() -> PathBuf {
    std::env::current_exe().unwrap().with_file_name("zapret")
}
fn exe(dir: &Path) -> PathBuf {
    dir.join("bin").join("winws.exe")
}
pub fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|item| {
            let name = item.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".bat")?;
            (stem.starts_with("general")
                && stem.len() < 80
                && stem
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b" ()_-".contains(&c)))
            .then(|| stem.to_owned())
        })
        .collect();
    out.sort();
    out
}
fn parse(bytes: &[u8], dir: &Path) -> Res<String> {
    // Non-ASCII comments in OEM files do not affect the ASCII command.
    let raw = String::from_utf8_lossy(bytes);
    let text = raw.replace('\r', "").replace("^\n", " ").replace("^!", "!");
    let mut cmds = text
        .lines()
        .map(str::trim)
        .filter(|l| l.to_ascii_lowercase().starts_with("start ") && l.contains("winws.exe\""));
    let line = cmds.next().ok_or("Нет команды WinWS")?;
    if cmds.next().is_some() {
        return Err("Несколько команд".into());
    }
    let args = line.split_once("winws.exe\"").unwrap().1.trim();
    if !args.starts_with("--")
        || args.contains(['&', '|', '<', '>', '^', '\0'])
        || args.matches('"').count() % 2 != 0
    {
        return Err("Некорректная команда".into());
    }
    // Supplied 1.10.3 utils/game_filter.enabled: mode=all, both ranges 1024-65535.
    let args = args
        .replace("%GameFilterTCP%", "1024-65535")
        .replace("%GameFilterUDP%", "1024-65535")
        .replace("%BIN%", r"%~dp0bin\")
        .replace("%LISTS%", r"%~dp0lists\");
    if args.replace("%~dp0", "").contains('%') {
        return Err("Неизвестная переменная".into());
    }
    let args = args.replace("%~dp0", &format!("{}\\", dir.display()));
    if args.encode_utf16().count() > 30000 {
        return Err("Команда слишком длинная".into());
    }
    Ok(args)
}
fn prepare(dir: &Path, name: &str) -> Res<String> {
    if !exe(dir).is_file() {
        return Err("Не найден bin\\winws.exe".into());
    }
    if !names(dir).iter().any(|n| n == name) {
        return Err("Стратегия не найдена".into());
    }
    let bat = format!("{name}.bat");
    let mut args = None;
    for line in include_str!("zapret.sha256").lines() {
        let (hash, file) = line.split_once(' ').unwrap();
        if file.ends_with(".bat") && file != bat {
            continue;
        }
        let path = dir.join(file);
        if std::fs::metadata(&path).map_or(true, |m| m.len() > 16_777_216) {
            return Err(format!("Нет или повреждён {file}"));
        }
        let data = std::fs::read(path).map_err(|_| format!("Ошибка чтения {file}"))?;
        if platform::digest(&data).as_deref() != Some(hash) {
            return Err(format!("Изменён файл {file}"));
        }
        if file == bat {
            args = Some(parse(&data, dir)?)
        }
    }
    args.ok_or("Нет в поставке 1.10.3".into())
}
#[derive(Clone, Default)]
pub struct Status {
    pub pid: Option<u32>,
    pub busy: bool,
    pub error: String,
    pub stopped: bool,
    pub restarts: u64,
    pub started: bool,
    pub strategy: String,
    last: Option<Instant>,
}
impl Status {
    pub fn phase(&self) -> &'static str {
        if self.busy {
            "Starting"
        } else if !self.error.is_empty() {
            "Error"
        } else if self.pid.is_some() {
            "Running"
        } else if self.stopped {
            "Stopped"
        } else {
            "Off"
        }
    }
    fn finish(&mut self, out: Res<Option<u32>>, strategy: String) {
        self.busy = false;
        match out {
            Ok(pid) => {
                self.error.clear();
                self.pid = pid;
                self.stopped = pid.is_none();
                if pid.is_some() {
                    if self.started {
                        self.restarts += 1
                    }
                    self.started = true;
                    self.strategy = strategy
                } else {
                    self.strategy.clear()
                }
            }
            Err(e) => {
                self.error = e;
                self.last = None;
            }
        }
    }
    fn json(&self, saved: &str) -> serde_json::Value {
        serde_json::json!({"zapret_state":self.phase(),"zapret_strategy":if self.strategy.is_empty(){saved}else{&self.strategy},"zapret_pid":self.pid,"zapret_restart_count":self.restarts,"zapret_error":self.error})
    }
}
static STATUS: std::sync::LazyLock<Mutex<Status>> = std::sync::LazyLock::new(Default::default);
pub fn current() -> Status {
    let mut s = STATUS.lock().unwrap();
    if !s.busy && s.last.is_none_or(|t| t.elapsed() >= Duration::from_secs(2)) {
        let pid = platform::find(&exe(&root()));
        if s.pid != pid {
            s.strategy.clear();
            s.stopped = pid.is_none();
            s.pid = pid;
        }
        s.started |= pid.is_some();
        s.last = Some(Instant::now());
    }
    s.clone()
}
pub fn publish(out: &mut serde_json::Value, saved: &str) {
    let status = current();
    for (k, v) in status.json(saved).as_object().unwrap() {
        out[k] = v.clone();
    }
}
pub fn request(name: String, stop: Option<u32>) {
    let mut s = STATUS.lock().unwrap();
    if s.busy || s.pid != stop {
        return;
    }
    s.busy = true;
    s.error.clear();
    if std::thread::Builder::new()
        .name("zapret-control".into())
        .spawn(move || {
            let dir = root();
            let file = exe(&dir);
            let result = if let Some(pid) = stop {
                platform::stop(&file, pid).map(|_| None)
            } else {
                prepare(&dir, &name)
                    .and_then(|args| platform::start(&file, &args))
                    .map(Some)
            };
            STATUS.lock().unwrap().finish(result, name);
        })
        .is_err()
    {
        s.busy = false;
        s.error = "Не удалось создать поток".into()
    }
}
fn failure(code: u32) -> String {
    match code {
        5 | 1223 => "Доступ отклонён или UAC отменён".into(),
        _ => format!("Ошибка Windows {code}"),
    }
}
// Only the first two CSV columns matter. Session labels and memory are localized.
fn listed(bytes: &[u8]) -> Vec<u32> {
    let mut ids = Vec::new();
    for line in String::from_utf8_lossy(bytes).lines() {
        let mut cols = line.trim_start_matches('\u{feff}').trim().split(',');
        let field = |s: &str| s.trim().trim_matches('"').to_owned();
        if !field(cols.next().unwrap_or("")).eq_ignore_ascii_case("winws.exe") {
            continue;
        }
        if let Some(pid) = cols
            .next()
            .and_then(|v| field(v).parse::<u32>().ok())
            .filter(|p| *p > 0)
        {
            if !ids.contains(&pid) {
                ids.push(pid)
            }
        }
    }
    ids
}
fn candidate(pid: u32, before: Option<&[u32]>, ids: &[u32]) -> Res<u32> {
    if pid != 0 {
        return if ids.contains(&pid) {
            Ok(pid)
        } else {
            Err(format!("Нет winws.exe с PID {pid}. Проверьте вручную."))
        };
    }
    let before = before.ok_or("Нет исходного списка PID. Проверьте вручную.")?;
    let mut new = ids.iter().copied().filter(|id| !before.contains(id));
    match (new.next(), new.next()) {
        (Some(id), None) => Ok(id),
        (None, _) => Err("Новый winws.exe не найден. Проверьте вручную.".into()),
        _ => Err("Несколько новых WinWS. Сверьте PID вручную.".into()),
    }
}
#[cfg(test)]
mod confirm_tests {
    use super::*;
    #[test]
    fn csv() {
        assert_eq!(
            listed(b"\"winws.exe\",\"23480\",\"Console\",\"1\",\"1,200 K\"\r\n"),
            [23480]
        );
    }
    #[test]
    fn localised() {
        assert_eq!(listed(b"\"WINWS.EXE\",\"7\",\"\x90\x81\",\"3\""), [7]);
    }
    #[test]
    fn no_tasks() {
        assert!(listed(b"INFO: No tasks are running").is_empty());
    }
    #[test]
    fn invalid() {
        assert!(
            listed(b"fake-winws.exe,7\nwinws.exe,0\nwinws.exe,-3\nwinws.exe,abc\nwinws.exe")
                .is_empty()
        );
    }
    #[test]
    fn exact() {
        assert_eq!(candidate(23480, None, &[3, 23480]).unwrap(), 23480);
    }
    #[test]
    fn other_pid() {
        assert!(candidate(23480, None, &[2348, 234800]).is_err());
    }
    #[test]
    fn new_only() {
        assert_eq!(candidate(0, Some(&[1]), &[1, 2]).unwrap(), 2);
    }
    #[test]
    fn ambiguous() {
        assert!(candidate(0, Some(&[]), &[7, 8]).is_err());
    }
    #[test]
    fn old_only() {
        assert!(candidate(0, Some(&[7]), &[7]).is_err());
    }
    #[test]
    fn unknown_snapshot() {
        assert!(candidate(0, None, &[7]).is_err());
    }
}
#[cfg(not(windows))]
mod platform {
    use super::*;
    pub fn digest(_: &[u8]) -> Option<String> {
        None
    }
    pub fn find(_: &Path) -> Option<u32> {
        None
    }
    pub fn start(_: &Path, _: &str) -> Res<u32> {
        Err("Только Windows".into())
    }
    pub fn stop(_: &Path, _: u32) -> Res<()> {
        Err("Только Windows".into())
    }
}
#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        mem::{size_of, zeroed},
        os::windows::ffi::OsStrExt,
        ptr::null_mut,
    };
    use windows_sys::Win32::{
        Foundation::*,
        System::{Diagnostics::ToolHelp::*, Threading::*},
    };
    #[repr(C)]
    struct Execute {
        size: u32,
        mask: u32,
        hwnd: HANDLE,
        verb: *const u16,
        file: *const u16,
        args: *const u16,
        dir: *const u16,
        show: i32,
        instance: HANDLE,
        list: HANDLE,
        class: *const u16,
        key: HANDLE,
        hot: u32,
        icon: HANDLE,
        process: HANDLE,
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteExW(info: *mut Execute) -> i32;
    }
    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptHashCertificate2(
            alg: *const u16,
            flags: u32,
            reserved: HANDLE,
            data: *const u8,
            len: u32,
            hash: *mut u8,
            size: *mut u32,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemDirectoryW(buf: *mut u16, size: u32) -> u32;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    pub fn digest(data: &[u8]) -> Option<String> {
        let mut hash = [0u8; 32];
        let mut len = 32;
        if unsafe {
            CryptHashCertificate2(
                wide("SHA256").as_ptr(),
                0,
                null_mut(),
                data.as_ptr(),
                data.len() as u32,
                hash.as_mut_ptr(),
                &mut len,
            )
        } == 0
        {
            return None;
        }
        Some(hash.iter().map(|b| format!("{b:02x}")).collect())
    }
    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    fn same_image(actual: &str, file: &Path) -> bool {
        actual.replace('/', "\\").eq_ignore_ascii_case(&file.to_string_lossy().replace('/', "\\"))
    }
    #[test]
    fn mixed_separators(){
        let actual=r"C:\Mayer\zapret\bin\winws.exe";
        assert!(same_image(actual,Path::new(r"c:\mayer\zapret\bin/winws.exe")));
        assert!(!same_image(actual,Path::new(r"c:\other\bin/winws.exe")));
        assert_eq!(exe(Path::new(r"C:\Mayer\zapret")).to_str(),Some(actual));
    }
    #[test]
    fn real_process_path(){
        let own=std::env::current_exe().unwrap();
        let mixed=own.to_string_lossy().replace('\\',"/");
        assert!(matching(Path::new(&mixed),std::process::id()).is_some());
    }
    fn matching(file: &Path, pid: u32) -> Option<Handle> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | 0x100000, 0, pid);
            if h.is_null() {
                return None;
            }
            let h = Handle(h);
            let mut path = [0u16; 32768];
            let mut size = path.len() as u32;
            if QueryFullProcessImageNameW(h.0, 0, path.as_mut_ptr(), &mut size) == 0 {
                return None;
            }
            let actual = String::from_utf16(&path[..size as usize]).ok()?;
            (same_image(&actual,file)
                && WaitForSingleObject(h.0, 0) == 258)
                .then_some(h)
        }
    }
    use std::os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    };
    struct Launch {
        pid: u32,
        handle: OwnedHandle,
        exact: bool,
    }
    static LAUNCH: Mutex<Option<Launch>> = Mutex::new(None);
    fn running(handle: HANDLE, delay: u32) -> Res<()> {
        unsafe {
            let wait = WaitForSingleObject(handle, delay);
            if wait == 258 {
                return Ok(());
            }
            let mut code = 0;
            if GetExitCodeProcess(handle, &mut code) != 0 {
                if wait != 0 && code == 259 {
                    return Ok(());
                }
                return Err(format!("WinWS завершился. Код выхода {code}."));
            }
            if wait == 0 {
                return Err("WinWS завершился сразу после запуска.".into());
            }
            Err(format!(
                "Нет доступа к WinWS ({}). Сверьте PID вручную.",
                GetLastError()
            ))
        }
    }
    fn retained() -> Option<u32> {
        let mut slot = LAUNCH.lock().unwrap();
        let launch = slot.as_ref()?;
        if running(launch.handle.as_raw_handle(), 0).is_ok() {
            return Some(launch.pid);
        }
        *slot = None;
        None
    }
    fn system_tool(name: &str) -> Res<PathBuf> {
        let mut path = [0u16; 1024];
        let n = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), 1024) } as usize;
        if n == 0 || n >= path.len() {
            return Err("Нет системной папки".into());
        }
        Ok(PathBuf::from(String::from_utf16_lossy(&path[..n])).join(name))
    }
    fn tasklist() -> Res<Vec<u32>> {
        use std::process::{Command, Stdio};
        let mut child = Command::new(system_tool("tasklist.exe")?)
            .args(["/FI", "IMAGENAME eq winws.exe", "/FO", "CSV", "/NH"])
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("tasklist недоступен ({})", e.raw_os_error().unwrap_or(0)))?;
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if start.elapsed() < Duration::from_secs(4) => {
                    std::thread::sleep(Duration::from_millis(40))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("tasklist не ответил. Проверьте PID вручную.".into());
                }
            }
        }
        let output = child
            .wait_with_output()
            .map_err(|_| "Не удалось прочитать tasklist")?;
        if !output.status.success() {
            return Err(format!(
                "tasklist: ошибка {}. Сверьте PID вручную.",
                output.status.code().unwrap_or(-1)
            ));
        }
        Ok(listed(&output.stdout))
    }
    #[test]
    fn tasklist_smoke() {
        tasklist().unwrap();
    }
    #[test]
    fn native_snapshot_available() {
        assert!(snapshot().is_some());
    }
    fn launch_fallback(file: &Path, h: Handle, pid: u32, before: Option<&[u32]>) -> Res<u32> {
        let ids = tasklist()?;
        running(h.0, 0)?;
        let id = candidate(pid, before, &ids)?;
        if matching(file, id).is_some() {
            return Ok(id);
        }
        // A readable but different path must never be accepted.
        if let Some(actual) = path_only(id) {
            if !same_image(&actual,file) {
                return Err(format!("PID {id}: другая папка WinWS."));
            }
        }
        running(h.0, 0)?;
        let handle = unsafe { OwnedHandle::from_raw_handle(std::mem::ManuallyDrop::new(h).0) };
        *LAUNCH.lock().unwrap() = Some(Launch {
            pid: id,
            handle,
            exact: pid != 0,
        });
        Ok(id)
    }
    fn recognized(file:&Path,pid:u32)->bool{
        matching(file,pid).is_some() || path_only(pid).is_some_and(|p|same_image(&p,file))
    }
    fn path_only(pid: u32) -> Option<String> {
        unsafe {
            let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if raw.is_null() {
                return None;
            }
            let h = Handle(raw);
            let mut path = [0u16; 32768];
            let mut n = path.len() as u32;
            if QueryFullProcessImageNameW(h.0, 0, path.as_mut_ptr(), &mut n) == 0 {
                return None;
            }
            String::from_utf16(&path[..n as usize]).ok()
        }
    }
    fn snapshot() -> Option<Vec<u32>> {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return None;
            }
            let snap = Handle(snap);
            let mut row: PROCESSENTRY32W = zeroed();
            row.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut ids = Vec::new();
            let mut ok = Process32FirstW(snap.0, &mut row);
            if ok == 0 {
                return None;
            }
            while ok != 0 {
                let n = row
                    .szExeFile
                    .iter()
                    .position(|v| *v == 0)
                    .unwrap_or(row.szExeFile.len());
                if String::from_utf16_lossy(&row.szExeFile[..n]).eq_ignore_ascii_case("winws.exe") {
                    ids.push(row.th32ProcessID);
                }
                ok = Process32NextW(snap.0, &mut row)
            }
            if GetLastError() != 18 {
                return None;
            }
            Some(ids)
        }
    }

    pub fn find(file: &Path) -> Option<u32> {
        retained().or_else(|| {
            snapshot()?
                .into_iter()
                .find(|&pid| recognized(file, pid))
        })
    }
    fn elevate(file: &Path, args: &str) -> Res<Handle> {
        let path = |p: &Path| {
            p.as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>()
        };
        let (verb, f, a, d) = (
            wide("runas"),
            path(file),
            wide(args),
            path(file.parent().ok_or("Нет папки")?),
        );
        unsafe {
            let mut info: Execute = zeroed();
            info.size = size_of::<Execute>() as u32;
            info.mask = 0x40 | 0x100;
            info.verb = verb.as_ptr();
            info.file = f.as_ptr();
            info.args = a.as_ptr();
            info.dir = d.as_ptr();
            info.show = 0;
            if ShellExecuteExW(&mut info) == 0 {
                return Err(failure(GetLastError()));
            }
            if info.process.is_null() {
                return Err("Нет дескриптора процесса".into());
            }
            Ok(Handle(info.process))
        }
    }
    pub(super) fn control_service(args:&str)->Res<u32>{
        let exe=std::env::var_os("SystemRoot").map(std::path::PathBuf::from).ok_or("Нет папки Windows")?.join("System32/sc.exe");
        let h=elevate(&exe,args)?;
        let mut code=0;
        if unsafe{WaitForSingleObject(h.0,30000)}!=0||unsafe{GetExitCodeProcess(h.0,&mut code)}==0{return Err("Нет ответа от диспетчера служб".into())}
        Ok(code)
    }
    pub fn start(file: &Path, args: &str) -> Res<u32> {
        let before = snapshot();
        if retained().is_some()
            || before
                .iter()
                .flatten()
                .any(|&p| recognized(file, p))
        {
            return Err("WinWS уже запущен".into());
        }
        let h = elevate(file, args)?;
        let pid = unsafe { GetProcessId(h.0) };
        running(h.0, 1600)?;
        if pid != 0 && matching(file, pid).is_some() {
            return Ok(pid);
        }
        launch_fallback(file, h, pid, before.as_deref())
    }
    pub fn stop(file: &Path, pid: u32) -> Res<()> {
        // Keep a handle to the exact process through elevation; never kill by image name.
        let target = matching(file, pid)
            .or_else(|| {
                let slot = LAUNCH.lock().unwrap();
                let launch = slot.as_ref()?;
                if !launch.exact
                    || launch.pid != pid
                    || running(launch.handle.as_raw_handle(), 0).is_err()
                {
                    return None;
                }
                use std::os::windows::io::IntoRawHandle;
                Some(Handle(launch.handle.try_clone().ok()?.into_raw_handle()))
            })
            .ok_or("Не удалось сверить PID. Проверьте вручную.")?;
        let tool = system_tool("taskkill.exe")?;
        let _child = elevate(&tool, &format!("/PID {pid} /F"))?;
        if unsafe { WaitForSingleObject(target.0, 6000) } != 0 {
            return Err("Не удалось остановить WinWS".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests{
use super::*;
fn dir()->PathBuf{Path::new(file!()).parent().unwrap().join("../../../../zapret")}
fn sample(args:&str)->String{parse(format!("start \"zapret: general\" /min \"%BIN%winws.exe\" {args}").as_bytes(),Path::new("C:\\My Browser")).unwrap()}
#[test] fn arguments(){assert_eq!(sample("--wf-tcp=443"),"--wf-tcp=443")}
#[test] fn paths(){assert_eq!(sample(r#"--a="%BIN%x" --b="%LISTS%y" --c="%~dp0z""#),r#"--a="C:\My Browser\bin\x" --b="C:\My Browser\lists\y" --c="C:\My Browser\z""#)}
#[test] fn oem(){assert_eq!(parse(b":: \x90\xe3\xe1\r\nstart \"t\" \"winws.exe\" --a ^\r\n--b",Path::new("x")).unwrap().split_whitespace().count(),2)}
#[test] fn no_injection(){for data in ["--x & whoami","--x %UNKNOWN%","--x | test"]{assert!(parse(format!("start \"winws.exe\" {data}").as_bytes(),Path::new("")).is_err())}}
#[test] fn absent(){assert!(prepare(Path::new("missing-zapret-folder"),"general").unwrap_err().contains("winws.exe"))}
#[test] fn disabled_defaults(){let s=Status::default();assert_eq!(s.phase(),"Off");assert!(s.json("")["zapret_pid"].is_null())}
#[test] fn uac_cancel(){for n in [5,1223]{let mut s=Status::default();s.finish(Err(failure(n)),String::new());assert_eq!(s.phase(),"Error");assert!(s.error.contains("UAC"))}}
#[test] fn lifecycle(){let mut s=Status{busy:true,..Default::default()};assert_eq!(s.phase(),"Starting");s.finish(Ok(Some(100)),"general".into());assert_eq!(s.phase(),"Running");s.finish(Ok(None),String::new());assert_eq!(s.phase(),"Stopped");}
#[test] fn restart(){let mut s=Status::default();s.finish(Ok(Some(1)),"general".into());s.finish(Ok(None),String::new());s.finish(Ok(Some(2)),"general (ALT)".into());let v=s.json("");assert_eq!(v["zapret_strategy"],"general (ALT)");assert_eq!(v["zapret_pid"],2);assert_eq!(v["zapret_restart_count"],1);}
#[test] fn ranges(){assert_eq!(sample("--x=%GameFilterTCP% --y=%GameFilterUDP%"),"--x=1024-65535 --y=1024-65535")}
#[test] fn unknown(){assert!(prepare(&dir(),"../service").is_err())}
#[test] #[ignore="requires external zapret 1.10.3 fixture"] fn inventory(){let list=names(&dir());assert_eq!(list.len(),22);assert_eq!(list[0],"general")}
#[cfg(windows)]
#[test] #[ignore="requires external zapret 1.10.3 fixture"] fn all_commands(){let dir=dir();assert!(dir.exists());for name in names(&dir){let command=prepare(&dir,&name).unwrap_or_else(|e|panic!("{name}: {e}"));assert!(command.starts_with("--wf-"));assert!(!command.contains('%'));assert!(!command.contains("service.bat"));}}
}


#[cfg(windows)]
pub(super) fn service(action:usize,strategy:&str)->Res<String>{
 use super::wave_data::{SERVICE_ROOT,service_args,service_exit};
 let mut params=String::new();
 if matches!(action,7|8){
 let root=Path::new(SERVICE_ROOT);
 if !std::env::var_os("ProgramW6432").or_else(||std::env::var_os("ProgramFiles")).is_some_and(|p|Path::new(&p)==root.parent().unwrap()){
 return Err("Нужен системный каталог C:\\Program Files".into())}
 if !exe(root).exists(){return Err(format!("Нужна защищённая копия 1.10.3: {SERVICE_ROOT}"))}
 for child in ["","bin","lists","utils"]{
 let p=root.join(child);
 if !p.canonicalize().is_ok_and(|v|v.to_string_lossy().trim_start_matches(r"\\?\").eq_ignore_ascii_case(p.to_string_lossy().trim_end_matches('\\'))){return Err("Папка службы недоступна или перенаправлена".into())}
 }
 params=prepare(root,strategy)?;
 }
 let args=service_args(action,&params).ok_or("Недопустимая операция службы")?;
 service_exit(action,platform::control_service(&args)?)?;
 Ok(match action{7=>"Установлена. Запустите службу или перезагрузите ПК.",8=>"Windows приняла запрос запуска службы",9=>"Windows приняла запрос остановки",_=>"Служба помечена для удаления"}.into())
}