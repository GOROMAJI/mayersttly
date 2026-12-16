//! Single producer (UI), single consumer. The worker never owns CEF handles.
use super::{Session as SessionSnapshot, diagnostics, library::LibraryData as LibrarySnapshot};
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};

#[derive(Default, Clone, Copy)]
pub(super) struct DirtyFlags {
    pub session: bool,
    pub history: bool,
    pub bookmarks: bool,
    pub downloads: bool,
}

impl DirtyFlags {
    pub fn library(self) -> bool {
        self.history || self.bookmarks || self.downloads
    }
    pub fn snapshots(
        self,
        session: impl FnOnce() -> SessionSnapshot,
        library: impl FnOnce() -> LibrarySnapshot,
    ) -> SaveJob {
        SaveJob {
            revision: 0,
            session: self.session.then(session),
            library: self.library().then(library),
        }
    }
}

pub(super) struct SaveJob {
    revision: u64,
    session: Option<SessionSnapshot>,
    library: Option<LibrarySnapshot>,
}

impl SaveJob {
    // Replacing a session-only job must never lose a pending library update.
    fn inherit(&mut self, older: Self) {
        debug_assert!(self.revision > older.revision);
        self.session = self.session.take().or(older.session);
        self.library = self.library.take().or(older.library);
    }
}

type ResultMsg = Result<(), String>;
type Receipt = mpsc::Sender<ResultMsg>;

#[derive(Default)]
struct Queue {
    revision: u64,
    pending: Option<SaveJob>,
    import: Option<Receipt>,
    busy: bool,
    #[cfg(test)]
    processed: usize,
    stop: bool,
    error: Option<String>,
}

impl Queue {
    fn push(&mut self, mut job: SaveJob, receipt: Option<Receipt>) -> ResultMsg {
        if self.stop || self.import.is_some() {
            return Err("Очередь записи недоступна".into());
        }
        self.revision += 1;
        job.revision = self.revision;
        if let Some(old) = self.pending.take() {
            job.inherit(old);
        }
        self.pending = Some(job);
        self.import = receipt;
        Ok(())
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<Queue>,
    wake: Condvar,
}

pub(super) struct Worker {
    shared: Arc<Shared>,
    done: mpsc::Receiver<ResultMsg>,
    handle: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start(profile: PathBuf) -> Result<Self, String> {
        Self::spawn(profile, Arc::default())
    }

    fn spawn(profile: PathBuf, shared: Arc<Shared>) -> Result<Self, String> {
        let queue = shared.clone();
        let (tx, done) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("profile-writer".into())
            .spawn(move || {
                let _ = tx.send(run(&profile, &queue));
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            shared,
            done,
            handle: Some(handle),
        })
    }

    fn enqueue(&self, job: SaveJob, receipt: Option<Receipt>) -> ResultMsg {
        if self.handle.as_ref().is_none_or(|h| h.is_finished()) {
            return Err("Поток сохранения остановлен".into());
        }
        self.shared
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(job, receipt)?;
        self.shared.wake.notify_one();
        Ok(())
    }

    pub fn submit(&self, job: SaveJob) -> ResultMsg {
        self.enqueue(job, None)
    }

    // Only the existing transactional HTML bookmark importer needs a receipt.
    pub fn import(&self, library: LibrarySnapshot) -> ResultMsg {
        let (tx, rx) = mpsc::channel();
        self.enqueue(
            SaveJob {
                revision: 0,
                session: None,
                library: Some(library),
            },
            Some(tx),
        )?;
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Timeout)
                    if self.handle.as_ref().is_some_and(|h| !h.is_finished()) =>
                {
                    ()
                }
                _ => return Err("Запись закладок прервана".into()),
            }
        }
    }

    pub fn poll(&self) -> (bool, Option<String>) {
        let mut q = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if self.handle.as_ref().is_some_and(|h| h.is_finished()) {
            return (false, Some("Поток сохранения остановлен".into()));
        }
        (q.busy || q.pending.is_some(), q.error.take())
    }

    fn stop(&self) {
        self.shared
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .stop = true;
        self.shared.wake.notify_one();
    }

    pub fn shutdown(mut self) -> ResultMsg {
        self.stop();
        let result = self
            .done
            .recv_timeout(Duration::from_secs(3))
            .map_err(|e| format!("Завершение записи профиля: {e}"))?;
        if let Some(handle) = self.handle.take() {
            handle
                .join()
                .map_err(|_| "Поток сохранения завершился с ошибкой")?;
        }
        result
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if self.handle.is_some() {
            self.stop();
        }
    }
}

fn run(profile: &Path, shared: &Shared) -> ResultMsg {
    let mut retry: Option<SaveJob> = None;
    loop {
        let (mut job, receipt, stopping) = {
            let q = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            let mut q = shared
                .wake
                .wait_while(q, |q| q.pending.is_none() && !q.stop)
                .unwrap_or_else(|e| e.into_inner());
            let Some(job) = q.pending.take().or_else(|| retry.take()) else {
                return Ok(());
            };
            q.busy = true;
            #[cfg(test)]
            {
                q.processed += 1;
            }
            (job, q.import.take(), q.stop)
        };
        if let Some(old) = retry.take() {
            job.inherit(old);
        }
        let mut errors = Vec::new();
        if let Some(session) = &job.session {
            match atomic(profile, "session.json", session) {
                Ok(()) => {
                    diagnostics::hit::session_write_count();
                    job.session = None;
                }
                Err(e) => errors.push(e),
            }
        }
        if let Some(library) = &job.library {
            let result = atomic(profile, "library.json", library);
            if result.is_ok() {
                diagnostics::hit::library_write_count();
                job.library = None;
            } else if let Err(e) = &result {
                errors.push(e.clone());
            }
            if let Some(tx) = receipt {
                // UI rolls back a failed import. Never replay the rejected bookmarks.
                job.library = None;
                let _ = tx.send(result);
            }
        }
        let error = (!errors.is_empty())
            .then(|| format!("Запись #{}: {}", job.revision, errors.join("; ")));
        let mut q = shared.state.lock().unwrap_or_else(|e| e.into_inner());
        q.busy = false;
        if stopping {
            return error.map_or(Ok(()), Err);
        }
        if error.is_some() {
            q.error = error;
            if job.session.is_some() || job.library.is_some() {
                retry = Some(job);
            }
        }
    }
}

fn atomic(profile: &Path, name: &str, data: &impl serde::Serialize) -> ResultMsg {
    let target = profile.join(name);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = profile.join(format!("{name}.{}.{stamp}.tmp", std::process::id()));
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(profile)?;
        let file = File::create_new(&temp)?;
        let result = (|| {
            let mut buf = BufWriter::new(file);
            serde_json::to_writer_pretty(&mut buf, data)?;
            buf.flush()?;
            buf.get_ref().sync_all()?;
            drop(buf);
            fs::rename(&temp, &target)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    };
    write().map_err(|e| format!("{name}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::{AtomicU64, Ordering},
        time::Instant,
    };

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "mayer-a02-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn session(n: usize) -> SessionSnapshot {
        SessionSnapshot {
            groups: vec![], active_group: None,
            version: 1,
            engine: "google".into(),
            active: n,
            tabs: vec![],
        }
    }
    fn job(n: usize) -> SaveJob {
        DirtyFlags {
            session: true,
            ..Default::default()
        }
        .snapshots(
            || session(n),
            || panic!("session-only save cloned the library"),
        )
    }
    fn wait_error(worker: &Worker) -> String {
        let start = Instant::now();
        loop {
            let (busy, error) = worker.poll();
            if let Some(e) = error {
                return e;
            }
            assert!(busy && start.elapsed() < Duration::from_secs(3));
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn latest_of_100_preserves_pending_library() {
        let dir = Temp::new();
        // Hold the consumer until all 100 submissions reach the real single slot.
        let shared = Arc::new(Shared::default());
        {
            let mut queue = shared.state.lock().unwrap();
            for i in 1..=100 {
                let mut next = job(i);
                if i == 2 {
                    next.library = Some(LibrarySnapshot::default());
                }
                queue.push(next, None).unwrap();
            }
            let last = queue.pending.as_ref().unwrap();
            assert_eq!(last.revision, 100);
            assert_eq!(last.session.as_ref().unwrap().active, 100);
            assert!(last.library.is_some());
        }
        Worker::spawn(dir.0.clone(), shared.clone())
            .unwrap()
            .shutdown()
            .unwrap();
        assert_eq!(
            fs::read(dir.0.join("session.json")).unwrap(),
            serde_json::to_vec_pretty(&session(100)).unwrap()
        );
        assert_eq!(shared.state.lock().unwrap().processed, 1);
        assert!(dir.0.join("library.json").exists());
    }

    #[test]
    fn session_only_and_immediate_stop() {
        let dir = Temp::new();
        let worker = Worker::start(dir.0.clone()).unwrap();
        worker.submit(job(0)).unwrap();
        worker.shutdown().unwrap();
        assert!(dir.0.join("session.json").exists());
        assert!(!dir.0.join("library.json").exists());
    }

    #[test]
    fn each_library_flag_and_both_files_keep_pretty_format() {
        let dir = Temp::new();
        for flags in [
            DirtyFlags {
                session: true,
                history: true,
                ..Default::default()
            },
            DirtyFlags {
                session: true,
                bookmarks: true,
                ..Default::default()
            },
            DirtyFlags {
                session: true,
                downloads: true,
                ..Default::default()
            },
        ] {
            let original = br#"{"history":[],"bookmarks":[],"downloads":[]}"#;
            let data: LibrarySnapshot = serde_json::from_slice(original).unwrap();
            let expected = serde_json::to_vec_pretty(&data).unwrap();
            let worker = Worker::start(dir.0.clone()).unwrap();
            worker
                .submit(flags.snapshots(|| session(0), || data))
                .unwrap();
            worker.shutdown().unwrap();
            assert_eq!(fs::read(dir.0.join("library.json")).unwrap(), expected);
            assert_eq!(
                fs::read(dir.0.join("session.json")).unwrap(),
                serde_json::to_vec_pretty(&session(0)).unwrap()
            );
            fs::remove_file(dir.0.join("library.json")).unwrap();
        }
    }

    #[test]
    fn failed_rename_cleans_temp_and_retries_only_failed_part() {
        let dir = Temp::new();
        let library = dir.0.join("library.json");
        fs::create_dir(&library).unwrap();
        let worker = Worker::start(dir.0.clone()).unwrap();
        let mut both = job(1);
        both.library = Some(LibrarySnapshot::default());
        worker.submit(both).unwrap();
        assert!(wait_error(&worker).contains("library.json"));
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
        fs::remove_dir(&library).unwrap();
        worker.submit(job(2)).unwrap();
        worker.shutdown().unwrap();
        assert!(library.is_file());
        assert_eq!(
            fs::read(dir.0.join("session.json")).unwrap(),
            serde_json::to_vec_pretty(&session(2)).unwrap()
        );
    }

    #[test]
    fn serialization_error_preserves_old_file() {
        let dir = Temp::new();
        let file = dir.0.join("session.json");
        let original = serde_json::to_vec_pretty(&session(4)).unwrap();
        fs::write(&file, &original).unwrap();
        let invalid = std::collections::BTreeMap::from([((1, 2), 3)]);
        assert!(atomic(&dir.0, "session.json", &invalid).is_err());
        assert_eq!(fs::read(file).unwrap(), original);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn rejected_bookmark_import_is_not_replayed() {
        let dir = Temp::new();
        let library = dir.0.join("library.json");
        fs::create_dir(&library).unwrap();
        let worker = Worker::start(dir.0.clone()).unwrap();
        assert!(worker.import(LibrarySnapshot::default()).is_err());
        fs::remove_dir(&library).unwrap();
        worker.shutdown().unwrap();
        assert!(!library.exists());
    }

    #[test]
    fn old_file_survives_worker_error_then_shutdown_retries() {
        let dir = Temp::new();
        let profile = dir.0.join("profile");
        fs::write(&profile, b"existing").unwrap();
        let worker = Worker::start(profile.clone()).unwrap();
        worker.submit(job(7)).unwrap();
        assert!(wait_error(&worker).contains("session.json"));
        assert_eq!(fs::read(&profile).unwrap(), b"existing");
        fs::remove_file(&profile).unwrap();
        worker.shutdown().unwrap();
        assert_eq!(
            fs::read(profile.join("session.json")).unwrap(),
            serde_json::to_vec_pretty(&session(7)).unwrap()
        );
    }

    #[test]
    fn legacy_session_and_library_round_trip() {
        let dir = Temp::new();
        let before: SessionSnapshot = serde_json::from_str(r#"{"version":1,"engine":"google","active":0,"tabs":[{"url":"velocity:newtab","title":"Новая вкладка"}]}"#).unwrap();
        let data: LibrarySnapshot = serde_json::from_str(r#"{"history":[{"title":"Страница","url":"https://example.org/","visited":42}],"bookmarks":[],"downloads":[{"id":1,"name":"x","path":"x","received":1,"total":1,"status":"Готово"}]}"#).unwrap();
        let old_session = serde_json::to_vec_pretty(&before).unwrap();
        let old_library = serde_json::to_vec_pretty(&data).unwrap();
        let worker = Worker::start(dir.0.clone()).unwrap();
        worker
            .submit(SaveJob {
                revision: 0,
                session: Some(before),
                library: None,
            })
            .unwrap();
        worker.import(data).unwrap();
        assert_eq!(fs::read(dir.0.join("library.json")).unwrap(), old_library);
        worker.shutdown().unwrap();
        assert_eq!(fs::read(dir.0.join("session.json")).unwrap(), old_session);
    }

    #[test]
    fn live_producer_and_shutdown_keep_last_revision() {
        let dir = Temp::new();
        let worker = Worker::start(dir.0.clone()).unwrap();
        for n in 1..=100 {
            worker.submit(job(n)).unwrap();
        }
        worker.shutdown().unwrap();
        assert_eq!(
            fs::read(dir.0.join("session.json")).unwrap(),
            serde_json::to_vec_pretty(&session(100)).unwrap()
        );
    }
}
