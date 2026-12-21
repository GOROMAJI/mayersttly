use super::diagnostics;
#[path = "runner.rs"]
mod runner;
use serde_json::{Value, json};
use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};
pub(super) const URL: &str = "https://coding.mayersttly.invalid/";
const JS: &str = "https://coding.mayersttly.invalid/app.js";
pub(super) fn asset(url: &str) -> Option<(&'static str, &'static [u8])> {
    match url {
        URL => Some(("text/html", include_bytes!("coding/index.html"))),
        JS => Some(("text/javascript", include_bytes!("coding/app.js"))),
        _ => None,
    }
}
fn drain(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.by_ref().take(131072).read_to_end(&mut bytes);
        let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        let mut text = String::from_utf8_lossy(&bytes).into_owned();
        if bytes.len() == 131072 {
            text.push_str("\n… [лимит вывода]")
        }
        let _ = tx.send(text);
    });
    rx
}
fn execute(
    shell: &str,
    line: &str,
    cwd: &std::path::Path,
    stop: mpsc::Receiver<()>,
) -> std::io::Result<Value> {
    let root = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into()))
        .join("System32");
    let c = if shell == "cmd" {
        let mut c = Command::new(root.join("cmd.exe"));
        c.args(["/d", "/s", "/c"])
            .raw_arg(format!("\"chcp 65001 >nul & {line}\""));
        c
    } else {
        let mut c = Command::new(root.join("WindowsPowerShell/v1.0/powershell.exe"));
        c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
            .arg(format!(
                "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); {line}"
            ));
        c
    };
    run_child(c, cwd, &stop)
}
fn run_child(
    mut c: Command,
    cwd: &std::path::Path,
    stop: &mpsc::Receiver<()>,
) -> std::io::Result<Value> {
    if stop.try_recv() != Err(mpsc::TryRecvError::Empty) {
        return Ok(json!({"code":-1}));
    }
    let mut child = c
        .current_dir(cwd)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let out = drain(child.stdout.take().unwrap());
    let err = drain(child.stderr.take().unwrap());
    let now = Instant::now();
    let code = loop {
        if let Some(s) = child.try_wait()? {
            break s.code().unwrap_or(-1);
        }
        if now.elapsed() > Duration::from_secs(120)
            || stop.try_recv() != Err(mpsc::TryRecvError::Empty)
        {
            let _ = child.kill();
            let _ = child.wait();
            break -1;
        }
        std::thread::sleep(Duration::from_millis(40))
    };
    let get = |rx: mpsc::Receiver<String>| {
        rx.recv_timeout(Duration::from_secs(1))
            .unwrap_or_else(|_| "Поток всё ещё открыт дочерней программой".into())
    };
    Ok(json!({"code":code,"out":get(out),"err":get(err)}))
}
#[derive(Default)]
pub(super) struct Session {
    pub(super) saved: Vec<PathBuf>,
    pub(super) script: bool,
    pub(super) accepted: bool,
    pub(super) cwd: PathBuf,
    pub(super) history: Vec<String>,
    pub(super) job: Option<(mpsc::Receiver<Value>, mpsc::Sender<()>)>,
}
impl Session {
    fn finish(&self, mut v: Value) -> Value {
        if v["code"] != 0 {
            diagnostics::hit::terminal_error_count()
        }
        super::record(&format!("coding_command_exit_{}", v["code"]));
        v["cwd"] = json!(self.cwd);
        v
    }
    pub(super) fn dispatch(&mut self, v: Value) -> Value {
        let op = v["op"].as_str().unwrap_or("");
        match op {
            "file" => diagnostics::hit::editor_file_opened_count(),
            "palette" => diagnostics::hit::palette_changed_count(),
            "background" => diagnostics::hit::background_changed_count(),
            "accept" => self.accepted = true,
            "history" => return json!(self.history),
            "stop" => {
                if let Some((_, tx)) = &self.job {
                    let _ = tx.send(());
                }
            }
            "poll" => {
                if let Some((rx, _)) = &self.job {
                    let res = match rx.try_recv() {
                        Ok(r) => r,
                        Err(mpsc::TryRecvError::Empty) => return json!({"busy":true}),
                        Err(_) => json!({"code":-1,"err":"Ошибка процесса"}),
                    };
                    self.job = None;
                    if std::mem::take(&mut self.script) && res["code"] != 0 {
                        diagnostics::hit::coding_run_errors_count();
                    }
                    return self.finish(res);
                }
            }
            "script" if self.accepted && self.job.is_none() => {
                let Some(path) = v["id"]
                    .as_u64()
                    .and_then(|i| self.saved.get(i as usize))
                    .cloned()
                else {
                    return json!({"err":"Сохраните файл"});
                };
                let Some(app) = runner::program(&path) else {
                    diagnostics::hit::coding_run_errors_count();
                    return json!({"err":"Язык не определён"});
                };
                diagnostics::hit::coding_run_count();
                if app == "html" {
                    return match url::Url::from_file_path(path) {
                        Ok(u) => json!({"page":u.as_str()}),
                        Err(_) => json!({"err":"Недопустимый путь"}),
                    };
                }
                let (tx, rx) = mpsc::channel();
                let (stop, cancel) = mpsc::channel();
                self.job = Some((rx, stop));
                self.script = true;
                std::thread::spawn(move || {
                    let _ = tx.send(
                        runner::start(path, cancel)
                            .unwrap_or_else(|e| json!({"code":-1,"err":format!("{app} · {e}")})),
                    );
                });
                return json!({"busy":true});
            }
            "run" if self.accepted && self.job.is_none() => {
                let line = v["line"].as_str().unwrap_or("").trim();
                let shell = v["shell"].as_str().unwrap_or("");
                if line.is_empty()
                    || line.len() > 8000
                    || line.contains(['\0', '\n', '\r'])
                    || !matches!(shell, "cmd" | "ps")
                {
                    return json!({"err":"Проверьте команду и оболочку"});
                }
                self.history.push(line.into());
                if self.history.len() > 100 {
                    self.history.remove(0);
                }
                diagnostics::hit::terminal_command_count();
                if matches!(line, "clear" | "cls") {
                    return self.finish(json!({"code":0,"clear":true}));
                }
                if let Some(path) = line
                    .strip_prefix("cd ")
                    .or_else(|| line.strip_prefix("CD "))
                {
                    let path = path
                        .trim()
                        .trim_start_matches("/d ")
                        .trim_matches(['"', '\'']);
                    let dir = self.cwd.join(path);
                    if !dir.is_dir() {
                        return self.finish(json!({"code":1,"err":"Каталог не найден"}));
                    }
                    self.cwd = dir.components().collect();
                    return self.finish(json!({"code":0}));
                }
                let (tx, rx) = mpsc::channel();
                let (stop, cancel) = mpsc::channel();
                self.job = Some((rx, stop));
                let (s, l, d) = (shell.to_owned(), line.to_owned(), self.cwd.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(
                        execute(&s, &l, &d, cancel)
                            .unwrap_or_else(|e| json!({"code":-1,"err":e.to_string()})),
                    );
                });
                return json!({"busy":true});
            }
            _ => return json!({"err":"Нет подтверждения или оболочка занята"}),
        }
        json!({"cwd":self.cwd})
    }
}
pub(super) fn trusted(origin: &str, frame: &str) -> bool {
    matches!(origin, URL | "https://coding.mayersttly.invalid") && frame == URL
}

#[cfg(test)]
mod tests {
    use super::*;
    fn session() -> Session {
        let mut s = Session::default();
        s.dispatch(json!({"op":"accept"}));
        s
    }
    fn run(s: &mut Session, line: &str) -> Value {
        s.dispatch(json!({"op":"run","line":line,"shell":"ps"}))
    }
    #[test]
    fn deny_before_consent() {
        let mut s = Session::default();
        assert!(run(&mut s, "clear")["err"].is_string());
        assert!(s.history.is_empty())
    }
    #[test]
    fn accept_clear() {
        assert_eq!(run(&mut session(), "cls")["clear"], true)
    }
    #[test]
    fn history_limit() {
        let mut s = session();
        for _ in 0..103 {
            run(&mut s, "cls");
        }
        run(&mut s, "clear");
        assert_eq!(s.history.len(), 100);
        assert_eq!(s.history[99], "clear")
    }
    #[test]
    fn reject_multiline() {
        assert!(run(&mut session(), "a\nb")["err"].is_string())
    }
    #[test]
    fn unknown_shell() {
        assert!(
            session().dispatch(json!({"op":"run","line":"echo","shell":"other"}))["err"]
                .is_string()
        )
    }
    #[test]
    fn cd_directory() {
        let mut s = session();
        s.cwd = std::env::temp_dir();
        assert_eq!(run(&mut s, "cd .")["code"], 0)
    }
    #[test]
    fn cd_missing() {
        assert_eq!(
            run(&mut session(), "cd missing-45-test-directory-abc")["code"],
            1
        )
    }
    fn mock(v: Value) -> Value {
        let mut s = session();
        let (tx, rx) = mpsc::channel();
        s.job = Some((rx, mpsc::channel().0));
        assert!(run(&mut s, "clear")["err"].is_string());
        tx.send(v).unwrap();
        s.dispatch(json!({"op":"poll"}))
    }
    #[test]
    fn mock_stdout() {
        assert_eq!(mock(json!({"code":0,"out":"Привет"}))["out"], "Привет")
    }
    #[test]
    fn mock_stderr() {
        assert_eq!(mock(json!({"code":2,"err":"failed"}))["code"], 2)
    }
    #[test]
    fn origin() {
        assert!(trusted(URL, URL));
        assert!(!trusted("https://example.com", URL));
        assert!(!trusted(URL, JS))
    }
    #[test]
    fn bundle() {
        assert!(asset(JS).unwrap().1.len() > 10000);
        assert!(asset(URL).is_some());
        assert!(asset("https://example.com").is_none())
    }
    #[test]
    fn counters() {
        let keys = diagnostics::snapshot();
        for name in [
            "coding_tab_opened_count",
            "terminal_command_count",
            "terminal_error_count",
            "editor_file_opened_count",
            "background_changed_count",
            "palette_changed_count",
        ] {
            assert!(keys.iter().any(|(k, _)| *k == name))
        }
    }
}

pub(super) fn write_document(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::{fs, io::Write};
    let temp = path.with_file_name(format!(
        ".mayer-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)?;
    let result = f.write_all(text.as_bytes()).and_then(|_| f.sync_all());
    drop(f);
    let result = result.and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
#[test]
fn utf8_document_roundtrip() {
    let root = std::env::temp_dir().join(format!("studio45-test-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let p = root.join("тест.py");
    write_document(&p, "first").unwrap();
    let text = "\u{feff}print('Привет')\r\n";
    write_document(&p, text).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
    std::fs::remove_file(p).unwrap();
    std::fs::remove_dir(root).unwrap();
}
