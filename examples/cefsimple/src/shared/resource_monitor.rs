//! Measurements only. No CEF handles, timers, URLs or policy actions.
use super::diagnostics;
use std::collections::{BTreeMap, VecDeque};

const HISTORY: usize = 120;
// Откалибровано по baseline 0.20: 24 вкладки ~1.01 GB idle / 1.05 GB peak.
// Decimal GB. Initial app thresholds, not a measure of system paging.
const ELEVATED: u64 = 1_200_000_000;
const HIGH: u64 = 1_600_000_000;
const CRITICAL: u64 = 2_400_000_000;

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct ResourceSample {
    pub timestamp_ms: u64,
    pub total_private_bytes: u64,
    pub total_working_set_bytes: u64,
    pub renderer_count: u32,
    pub browser_process_private_bytes: u64,
    pub gpu_process_private_bytes: u64,
    /// CEF main-task footprint, not exclusive Private Bytes. Shared renderers
    /// can overlap. Subframes and workers may be missing. Never sum these.
    /// Missing ID means unavailable, including unmounted restored tabs.
    pub per_tab_estimate: BTreeMap<u64, u64>,
    /// Tree snapshot, memory or child type unavailable. Totals may be low.
    pub partial: bool,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryPressure {
    #[default]
    Normal,
    Elevated,
    High,
    Critical,
}
#[derive(Debug, Clone, Copy)]
pub struct PressurePolicy {
    pub elevated_private_bytes: u64,
    pub high_private_bytes: u64,
    pub critical_private_bytes: u64,
}
impl Default for PressurePolicy {
    fn default() -> Self {
        Self {
            elevated_private_bytes: ELEVATED,
            high_private_bytes: HIGH,
            critical_private_bytes: CRITICAL,
        }
    }
}
impl PressurePolicy {
    fn levels(&self) -> [(MemoryPressure, u64); 3] {
        use MemoryPressure::*;
        [
            (Critical, self.critical_private_bytes),
            (High, self.high_private_bytes),
            (Elevated, self.elevated_private_bytes),
        ]
    }
}
pub fn classify(sample: &ResourceSample, policy: &PressurePolicy) -> MemoryPressure {
    policy
        .levels()
        .into_iter()
        .find(|&(_, limit)| sample.total_private_bytes >= limit)
        .map_or(MemoryPressure::Normal, |(level, _)| level)
}

#[derive(Default)]
pub struct ResourceMonitor {
    ring: VecDeque<ResourceSample>,
    pressure: MemoryPressure,
    policy: PressurePolicy,
    budget_policy: Option<PressurePolicy>,
}
impl ResourceMonitor {
    pub(crate) fn set_pressure_policy(&mut self, policy: PressurePolicy) {
        self.policy = policy;
    }
    pub(crate) fn set_budget_policy(&mut self, policy: Option<PressurePolicy>) {
        self.budget_policy = policy;
    }
    pub(crate) fn effective_policy(&self) -> PressurePolicy {
        self.budget_policy.unwrap_or(self.policy)
    }
    pub fn record(&mut self, sample: ResourceSample) {
        let policy = self.effective_policy();
        let mut next = classify(&sample, &policy);
        if next < self.pressure {
            // Release each previously crossed level at <= 90%, even on a multi-level drop.
            for (level, threshold) in policy.levels() {
                if level <= self.pressure
                    && u128::from(sample.total_private_bytes) * 10 > u128::from(threshold) * 9
                {
                    next = level;
                    break;
                }
            }
        }
        if self.pressure != next {
            self.pressure = next;
            diagnostics::hit::resource_monitor_pressure_changes();
        }
        if self.ring.len() == HISTORY {
            self.ring.pop_front();
        }
        self.ring.push_back(sample);
        diagnostics::hit::resource_monitor_sample_count();
    }
    pub fn latest(&self) -> Option<&ResourceSample> {
        self.ring.back()
    }
    pub fn latest_pressure(&self) -> MemoryPressure {
        self.pressure
    }
    pub fn history(&self) -> &VecDeque<ResourceSample> {
        &self.ring
    }
    pub fn average_private_last(&self, n: usize) -> Option<u64> {
        let count = n.min(self.ring.len());
        if count == 0 {
            return None;
        }
        let sum: u128 = self
            .ring
            .iter()
            .rev()
            .take(count)
            .map(|s| u128::from(s.total_private_bytes))
            .sum();
        Some((sum / count as u128) as u64)
    }
    /// Peak in the retained window.
    pub fn peak_private(&self) -> u64 {
        self.ring
            .iter()
            .map(|s| s.total_private_bytes)
            .max()
            .unwrap_or(0)
    }
}
pub trait ProcessSampler {
    fn sample(&self) -> Option<ResourceSample>;
}

#[cfg(any(windows, test))]
impl ResourceSample {
    fn add_child(&mut self, private: u64, ws: u64, kind: Option<&str>) {
        self.total_private_bytes = self.total_private_bytes.saturating_add(private);
        self.total_working_set_bytes = self.total_working_set_bytes.saturating_add(ws);
        match kind {
            Some("renderer") => self.renderer_count = self.renderer_count.saturating_add(1),
            Some("gpu-process") => {
                self.gpu_process_private_bytes =
                    self.gpu_process_private_bytes.saturating_add(private)
            }
            None => self.partial = true,
            _ => {}
        }
    }
}

#[cfg(windows)]
pub use win::WindowsSampler;
#[cfg(windows)]
mod win {
    use super::*;
    use std::{
        mem::size_of,
        time::{SystemTime, UNIX_EPOCH},
    };
    use windows_sys::{
        Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation},
        Win32::{
            Foundation::{
                CloseHandle, ERROR_NO_MORE_FILES, FILETIME, GetLastError, HANDLE,
                INVALID_HANDLE_VALUE, UNICODE_STRING,
            },
            System::{Diagnostics::ToolHelp::*, ProcessStatus::*, Threading::*},
        },
    };

    pub struct WindowsSampler;
    struct Owned(HANDLE);
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    fn memory(h: HANDLE) -> Option<(u64, u64)> {
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        m.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        // EX extends the base structure. Pass the full size to obtain PrivateUsage.
        let ok = unsafe { K32GetProcessMemoryInfo(h, (&raw mut m).cast(), m.cb) };
        (ok != 0).then_some((m.PrivateUsage as u64, m.WorkingSetSize as u64))
    }
    fn image_path(h: HANDLE) -> Option<Vec<u16>> {
        let mut path = vec![0u16; 32768];
        let mut n = path.len() as u32;
        if unsafe { QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut n) } == 0 {
            return None;
        }
        path.truncate(n as usize);
        Some(path)
    }
    fn created(h: HANDLE) -> Option<u64> {
        let mut times = [FILETIME::default(); 4];
        let ok = unsafe {
            GetProcessTimes(
                h,
                &mut times[0],
                &mut times[1],
                &mut times[2],
                &mut times[3],
            )
        };
        (ok != 0).then_some(
            (u64::from(times[0].dwHighDateTime) << 32) | u64::from(times[0].dwLowDateTime),
        )
    }
    // Same --type convention as validation/collect_diagnostics.py. Only query
    // descendants of this executable. Do not retain or log command lines.
    fn kind(h: HANDLE) -> Option<&'static str> {
        let mut buf = vec![0usize; (65536 + size_of::<UNICODE_STRING>()) / size_of::<usize>()];
        let mut used = 0;
        let size = std::mem::size_of_val(buf.as_slice());
        let status = unsafe {
            NtQueryInformationProcess(
                h,
                ProcessCommandLineInformation,
                buf.as_mut_ptr().cast(),
                size as u32,
                &mut used,
            )
        };
        if status < 0 || (used as usize) < size_of::<UNICODE_STRING>() || used as usize > size {
            return None;
        }
        // UNICODE_STRING points inside the caller-owned, word-aligned buffer.
        let header = unsafe { &*buf.as_ptr().cast::<UNICODE_STRING>() };
        let off = (header.Buffer as usize).checked_sub(buf.as_ptr() as usize)?;
        let len = usize::from(header.Length);
        if off < size_of::<UNICODE_STRING>()
            || off % 2 != 0
            || len % 2 != 0
            || off.checked_add(len)? > used as usize
        {
            return None;
        }
        let words =
            unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u16>().add(off / 2), len / 2) };
        for arg in words.split(|c| *c == 32 || *c == 9) {
            let arg = arg.strip_prefix(&[34]).unwrap_or(arg);
            if arg.starts_with(&[45, 45, 116, 121, 112, 101, 61]) {
                let token = String::from_utf16_lossy(arg);
                return Some(match token.trim_end_matches('"') {
                    "--type=renderer" => "renderer",
                    "--type=gpu-process" => "gpu-process",
                    _ => "other",
                });
            }
        }
        None
    }
    impl ProcessSampler for WindowsSampler {
        fn sample(&self) -> Option<ResourceSample> {
            let root = unsafe { GetCurrentProcess() };
            let pid = unsafe { GetCurrentProcessId() };
            let (private, ws) = memory(root)?;
            let mut out = ResourceSample {
                timestamp_ms: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .ok()?
                    .as_millis()
                    .try_into()
                    .ok()?,
                browser_process_private_bytes: private,
                total_private_bytes: private,
                total_working_set_bytes: ws,
                ..Default::default()
            };
            let Some(start) = created(root) else {
                out.partial = true;
                return Some(out);
            };
            let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
            if snap == INVALID_HANDLE_VALUE {
                out.partial = true;
                return Some(out);
            }
            let snap = Owned(snap);
            let mut e = PROCESSENTRY32W::default();
            e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut children = BTreeMap::<u32, Vec<u32>>::new();
            let mut ok = unsafe { Process32FirstW(snap.0, &mut e) };
            while ok != 0 {
                children
                    .entry(e.th32ParentProcessID)
                    .or_default()
                    .push(e.th32ProcessID);
                ok = unsafe { Process32NextW(snap.0, &mut e) };
            }
            if unsafe { GetLastError() } != ERROR_NO_MORE_FILES {
                out.partial = true;
            }
            let Some(exe) = image_path(root) else {
                out.partial = true;
                return Some(out);
            };
            let mut pending = vec![(pid, start)];
            while let Some((parent, born)) = pending.pop() {
                for child in children.remove(&parent).unwrap_or_default() {
                    if child == pid {
                        continue;
                    }
                    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, child) };
                    if h.is_null() {
                        out.partial = true;
                        continue;
                    }
                    let h = Owned(h);
                    let Some(t) = created(h.0).filter(|t| *t >= born) else {
                        out.partial = true;
                        continue;
                    };
                    let Some(path) = image_path(h.0) else {
                        out.partial = true;
                        continue;
                    };
                    if path != exe {
                        continue;
                    }
                    pending.push((child, t));
                    if let Some((p, w)) = memory(h.0) {
                        out.add_child(p, w, kind(h.0));
                    } else {
                        out.partial = true;
                    }
                }
            }
            Some(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use MemoryPressure::*;
    struct MockSampler(Option<ResourceSample>);
    impl ProcessSampler for MockSampler {
        fn sample(&self) -> Option<ResourceSample> {
            self.0.clone()
        }
    }
    fn sample(n: u64) -> ResourceSample {
        ResourceSample {
            total_private_bytes: n,
            ..Default::default()
        }
    }
    #[test]
    fn empty() {
        let m = ResourceMonitor::default();
        assert_eq!(m.latest(), None);
        assert_eq!(m.average_private_last(1), None);
        assert_eq!(m.peak_private(), 0);
        assert_eq!(m.latest_pressure(), Normal);
    }
    #[test]
    fn thresholds() {
        let p = PressurePolicy::default();
        for (limit, below, at) in [
            (ELEVATED, Normal, Elevated),
            (HIGH, Elevated, High),
            (CRITICAL, High, Critical),
        ] {
            assert_eq!(classify(&sample(limit - 1), &p), below);
            assert_eq!(classify(&sample(limit), &p), at);
            assert_eq!(classify(&sample(limit + 1), &p), at);
        }
    }
    #[test]
    fn release_edges() {
        for (limit, lower, current) in [
            (ELEVATED, Normal, Elevated),
            (HIGH, Elevated, High),
            (CRITICAL, High, Critical),
        ] {
            let mut m = ResourceMonitor::default();
            m.record(sample(limit));
            m.record(sample(limit * 9 / 10 + 1));
            assert_eq!(m.latest_pressure(), current);
            m.record(sample(limit * 9 / 10));
            assert_eq!(m.latest_pressure(), lower);
        }
    }
    #[test]
    fn sawtooth() {
        let mut m = ResourceMonitor::default();
        for n in [HIGH, HIGH - 1, HIGH + 1, HIGH - 1] {
            m.record(sample(n));
            assert_eq!(m.latest_pressure(), High);
        }
        for n in [0, HIGH, 0, HIGH] {
            m.record(sample(n));
            assert_eq!(m.latest_pressure(), if n == 0 { Normal } else { High });
        }
    }
    #[test]
    fn multiple_bands() {
        let mut m = ResourceMonitor::default();
        m.record(sample(CRITICAL));
        m.record(sample(HIGH - 1));
        assert_eq!(m.latest_pressure(), High);
        m.record(sample(ELEVATED - 1));
        assert_eq!(m.latest_pressure(), Elevated);
    }
    #[test]
    fn transitions() {
        let mut m = ResourceMonitor::default();
        let mut changes = 0;
        for (n, expected) in [(0, Normal), (ELEVATED, Elevated), (HIGH, High), (0, Normal)] {
            let old = m.latest_pressure();
            m.record(sample(n));
            assert_eq!(m.latest_pressure(), expected);
            changes += usize::from(old != expected);
        }
        assert_eq!(changes, 3);
    }
    #[test]
    fn bounded() {
        let mut m = ResourceMonitor::default();
        m.record(sample(999));
        for n in 1..=120 {
            m.record(sample(n));
        }
        assert_eq!(m.history().len(), 120);
        assert_eq!(m.history().front().unwrap().total_private_bytes, 1);
        assert_eq!(m.peak_private(), 120);
    }
    #[test]
    fn stats() {
        let mut m = ResourceMonitor::default();
        for n in [50, 10, 20] {
            m.record(sample(n));
        }
        assert_eq!(m.latest(), Some(&sample(20)));
        assert_eq!(m.peak_private(), 50);
        assert_eq!(m.average_private_last(0), None);
        assert_eq!(m.average_private_last(2), Some(15));
        assert_eq!(m.average_private_last(99), Some(26));
    }
    #[test]
    fn extremes() {
        let mut m = ResourceMonitor::default();
        for _ in 0..120 {
            m.record(sample(u64::MAX));
        }
        assert_eq!(m.average_private_last(usize::MAX), Some(u64::MAX));
        let mut s = sample(u64::MAX);
        s.add_child(42, 1, Some("renderer"));
        assert_eq!(s.total_private_bytes, u64::MAX);
        m.record(sample(0));
        assert_eq!(m.latest_pressure(), Normal);
    }
    #[test]
    fn stable_sampler() {
        let src = MockSampler(Some(sample(1_050_000_000)));
        let mut m = ResourceMonitor::default();
        for _ in 0..5 {
            m.record(src.sample().unwrap());
            assert_eq!(m.latest_pressure(), Normal);
        }
        assert_eq!(m.latest(), src.sample().as_ref());
    }
    #[test]
    fn missing() {
        let mut m = ResourceMonitor::default();
        if let Some(s) = MockSampler(None).sample() {
            m.record(s)
        }
        assert!(m.history().is_empty());
    }
    #[test]
    fn roles_and_shared_estimates() {
        let mut s = sample(100);
        s.add_child(40, 70, Some("renderer"));
        s.add_child(10, 30, Some("gpu-process"));
        s.add_child(5, 20, None);
        s.per_tab_estimate.extend([(1, 40), (2, 40)]);
        assert!(s.partial);
        assert_eq!(s.total_private_bytes, 155);
        assert_eq!(s.total_working_set_bytes, 120);
        assert_eq!(s.renderer_count, 1);
        assert_eq!(s.gpu_process_private_bytes, 10);
    }
}
