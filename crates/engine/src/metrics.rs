//! 统计仅用于观测。逐块采样不锁任务表，也不参与进度确认或断点恢复。
use crate::writer::Run;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicI64, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferStats {
    pub written: i64,
    pub average: i64,
    pub elapsed: Duration,
    pub requests: u64,
    pub peak: u64,
    pub network: Duration,
    pub quota: Duration,
    pub writer: Duration,
}

#[derive(Default, Clone)]
pub(crate) struct Registry(Arc<Mutex<HashMap<i64, Arc<Meter>>>>);

impl Registry {
    pub fn start(&self, run: Run) -> Arc<Meter> {
        let meter = Arc::new(Meter::new(run));
        if let Ok(mut entries) = self.0.lock() {
            entries.insert(run.task_id, meter.clone());
        }
        meter
    }
    pub fn remove(&self, id: i64) {
        if let Ok(mut entries) = self.0.lock() {
            entries.remove(&id);
        }
    }
    pub fn snapshot(&self, id: i64, generation: i64) -> Option<TransferStats> {
        let meter = self.0.lock().ok()?.get(&id)?.clone();
        (meter.run.generation == generation).then(|| meter.snapshot())
    }
}

/// 作用域结束时计时，即使等待因暂停、错误或取消而提前结束。
#[derive(Default)]
pub(crate) struct Clock(AtomicU64);
impl Clock {
    pub fn start(&self) -> Timer<'_> {
        Timer(self, Instant::now())
    }
    fn read(&self) -> Duration {
        Duration::from_nanos(self.0.load(Relaxed))
    }
}
pub(crate) struct Timer<'a>(&'a Clock, Instant);
impl Drop for Timer<'_> {
    fn drop(&mut self) {
        self.0
            .0
            .fetch_add(self.1.elapsed().as_nanos() as u64, Relaxed);
    }
}

pub(crate) struct Meter {
    run: Run,
    started: Instant,
    finished: OnceLock<Duration>,
    written: AtomicI64,
    requests: AtomicU64,
    active: AtomicU64,
    peak: AtomicU64,
    pub network: Clock,
    pub quota: Clock,
    pub writer: Clock,
}

pub(crate) struct Reader<'a>(&'a Meter);
impl Drop for Reader<'_> {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Relaxed);
    }
}

impl Meter {
    pub fn new(run: Run) -> Self {
        Self {
            run,
            started: Instant::now(),
            finished: OnceLock::new(),
            written: AtomicI64::default(),
            requests: AtomicU64::default(),
            active: AtomicU64::default(),
            peak: AtomicU64::default(),
            network: Clock::default(),
            quota: Clock::default(),
            writer: Clock::default(),
        }
    }
    pub fn reader(&self) -> Reader<'_> {
        self.peak
            .fetch_max(self.active.fetch_add(1, Relaxed) + 1, Relaxed);
        Reader(self)
    }
    pub fn request(&self) {
        self.requests.fetch_add(1, Relaxed);
    }
    pub fn confirm(&self, bytes: i64) {
        self.written.fetch_add(bytes, Relaxed);
    }
    pub fn finish(&self) {
        self.finished.get_or_init(|| self.started.elapsed());
    }

    fn snapshot(&self) -> TransferStats {
        let elapsed = self
            .finished
            .get()
            .copied()
            .unwrap_or_else(|| self.started.elapsed());
        let written = self.written.load(Relaxed);
        let average = (written as u128 * 1_000_000_000 / elapsed.as_nanos().max(1))
            .min(i64::MAX as u128) as i64;
        TransferStats {
            written,
            average,
            elapsed,
            requests: self.requests.load(Relaxed),
            peak: self.peak.load(Relaxed),
            network: self.network.read(),
            quota: self.quota.read(),
            writer: self.writer.read(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frozen_stats_are_isolated_by_run() {
        let registry = Registry::default();
        let old = registry.start(Run {
            task_id: 1,
            generation: 1,
        });
        old.confirm(42);
        old.finish();
        assert_eq!(old.snapshot(), old.snapshot());
        let current = registry.start(Run {
            task_id: 1,
            generation: 2,
        });
        assert!(registry.snapshot(1, 1).is_none());
        old.confirm(1);
        assert_eq!(current.snapshot().written, 0);
        registry.remove(1);
        assert!(registry.snapshot(1, 2).is_none());
    }
}
