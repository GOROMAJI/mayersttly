use super::*;
use std::path::Path;
pub(super) fn program(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "py" => Some("python.exe"),
        "js" | "mjs" => Some("node.exe"),
        "rs" => Some("rustc.exe"),
        "sh" => Some("bash.exe"),
        "html" | "htm" => Some("html"),
        _ => None,
    }
}
pub(super) fn start(path: PathBuf, stop: mpsc::Receiver<()>) -> std::io::Result<Value> {
    let dir = path
        .parent()
        .ok_or_else(|| std::io::Error::other("Нет каталога"))?;
    let app = program(&path).ok_or_else(|| std::io::Error::other("Язык не определён"))?;
    let mut c = Command::new(app);
    if app == "rustc.exe" {
        let tmp = std::env::temp_dir().join(format!(
            "mayer-run-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir(&tmp)?;
        let exe = tmp.join("script.exe");
        c.args(["--edition=2024", "--crate-name", "script"])
            .arg(&path)
            .arg("-o")
            .arg(&exe);
        let r = run_child(c, dir, &stop).and_then(|v| {
            if v["code"] == 0 {
                run_child(Command::new(&exe), dir, &stop)
            } else {
                Ok(v)
            }
        });
        let _ = std::fs::remove_file(exe);
        let _ = std::fs::remove_file(tmp.join("script.pdb"));
        let _ = std::fs::remove_dir(tmp);
        return r;
    }
    if app == "bash.exe" {
        c.arg("--").arg(path.file_name().unwrap());
    } else {
        c.arg(&path);
    }
    run_child(c, dir, &stop)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn python() {
        assert_eq!(program(Path::new("x & y.PY")), Some("python.exe"))
    }
    #[test]
    fn node() {
        assert_eq!(program(Path::new("demo.js")), Some("node.exe"))
    }
    #[test]
    fn rust() {
        assert_eq!(program(Path::new("main.rs")), Some("rustc.exe"))
    }
    #[test]
    fn html() {
        assert_eq!(program(Path::new("a.html")), Some("html"))
    }
    #[test]
    fn reject() {
        assert_eq!(program(Path::new("oops.py.exe")), None)
    }
    #[test]
    fn consent() {
        let mut s = Session::default();
        assert!(s.dispatch(json!({"op":"script","id":1}))["err"].is_string());
        assert!(s.job.is_none())
    }
    #[test]
    fn mock_stop() {
        let mut s = Session::default();
        let (tx, rx) = mpsc::channel();
        let (stop, cancel) = mpsc::channel();
        s.job = Some((rx, stop));
        s.script = true;
        s.dispatch(json!({"op":"stop"}));
        assert!(cancel.try_recv().is_ok());
        tx.send(json!({"code":-1})).unwrap();
        assert_eq!(s.dispatch(json!({"op":"poll"}))["code"], -1);
        assert!(!s.script)
    }
    #[test]
    fn counters() {
        let d = diagnostics::snapshot();
        for k in ["coding_run_count", "coding_run_errors_count"] {
            assert!(d.iter().any(|(key, _)| *key == k))
        }
    }
}
