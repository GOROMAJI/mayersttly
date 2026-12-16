//! CEF-free producer. Only the UI relay posts tasks, even during shutdown.
use super::resource_monitor::{ProcessSampler, ResourceSample};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub struct Worker {
    cancelled: Arc<AtomicBool>,
    wake: mpsc::Sender<()>,
    pub results: mpsc::Receiver<Option<ResourceSample>>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Worker {
    pub fn start(
        source: impl ProcessSampler + Send + 'static,
        interval_ms: u64,
    ) -> std::io::Result<Self> {
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let (wake, wait) = mpsc::channel();
        let (tx, results) = mpsc::sync_channel(1);
        let interval = Duration::from_millis(interval_ms.max(1));
        let handle = thread::Builder::new()
            .name("resource-sampler".into())
            .spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    let start = Instant::now();
                    let result = source.sample();
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    // Never block on a busy UI or build an unbounded queue.
                    if matches!(
                        tx.try_send(result),
                        Err(mpsc::TrySendError::Disconnected(_))
                    ) {
                        break;
                    }
                    let delay = interval.checked_sub(start.elapsed()).unwrap_or(interval);
                    if !matches!(
                        wait.recv_timeout(delay),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
            })?;
        Ok(Self {
            cancelled,
            wake,
            results,
            thread: Some(handle),
        })
    }
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        let _ = self.wake.send(());
    }
    pub fn shutdown(mut self, timeout: Duration) {
        self.cancel();
        if let Some(handle) = self.thread.take() {
            let start = Instant::now();
            while !handle.is_finished() {
                if start.elapsed() >= timeout {
                    return;
                } // detach: no Shell, CEF or UI callback in thread
                thread::sleep(Duration::from_millis(1));
            }
            let _ = handle.join();
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Source(AtomicBool);
    impl ProcessSampler for Source {
        fn sample(&self) -> Option<ResourceSample> {
            self.0
                .swap(true, Ordering::Relaxed)
                .then(ResourceSample::default)
        }
    }
    #[test]
    fn skip_failure_then_recover() {
        let w = Worker::start(Source(AtomicBool::new(false)), 10).unwrap();
        let limit = Duration::from_secs(2);
        assert!(w.results.recv_timeout(limit).unwrap().is_none());
        assert!(w.results.recv_timeout(limit).unwrap().is_some());
        w.shutdown(limit);
    }
    #[test]
    fn wake_long_wait() {
        let w = Worker::start(Source(AtomicBool::new(true)), 60000).unwrap();
        w.results.recv_timeout(Duration::from_secs(2)).unwrap();
        let t = Instant::now();
        w.shutdown(Duration::from_secs(2));
        assert!(t.elapsed() < Duration::from_secs(1));
    }
    struct Slow(mpsc::Sender<()>, mpsc::Receiver<()>);
    impl ProcessSampler for Slow {
        fn sample(&self) -> Option<ResourceSample> {
            self.0.send(()).unwrap();
            let _ = self.1.recv();
            Some(Default::default())
        }
    }
    #[test]
    fn blocked_source_detaches() {
        let (ready, rx) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let w = Worker::start(Slow(ready, gate), 5000).unwrap();
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let t = Instant::now();
        w.shutdown(Duration::from_millis(20));
        release.send(()).unwrap();
        assert!(t.elapsed() < Duration::from_secs(1));
    }
}
