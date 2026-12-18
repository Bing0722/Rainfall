//! The runtime and SQLite owner live off the window thread.
pub mod desktop;
#[cfg(windows)]
pub mod instance;
mod releases;
mod settings;
use TaskState::*;
use directories::{BaseDirs, UserDirs};
use rainfall_engine::scheduler::{self, Event, Handle, Priority, Spec, TaskRecord, TaskStore};
pub use rainfall_engine::scheduler::{
    Fault, LocalFile, RouteOverride, RouteTrace, RouteTransport, Segment, TaskState,
};
pub use rainfall_engine::transfer::routing::{
    BUILTIN_DIRECT_MIRRORS, BUILTIN_PROXY_GITHUB, BUILTIN_PROXY_HUGGINGFACE, MirrorKind,
    MirrorRule, NetworkPolicy, ProxyMode, SplitMode, format_rule_list, parse_rule_list,
    validate_proxy_url,
};
pub use releases::{REPOSITORY, Release};
pub use settings::{Preferences, RATES, REFRESH_INTERVALS};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Controller {
    handle: Handle,
    settings: settings::Settings,
    releases: releases::Releases,
    downloads: String,
    portable: bool,
}
impl Controller {
    pub fn set_rate(&self, id: Option<i64>, rate: i64) -> Result<(), Fault> {
        self.handle.set_rate(id, rate)
    }
    pub fn set_retries(&self, n: u8) -> Result<(), Fault> {
        self.handle.set_retries(n)
    }
    pub fn set_connections(&self, n: u8) -> Result<(), Fault> {
        self.handle.set_connections(n)
    }
    pub fn set_parallel(&self, count: u8) -> Result<(), Fault> {
        self.handle.set_parallel(count)
    }
    pub fn downloads(&self) -> String {
        self.preferences()
            .directory
            .unwrap_or_else(|| self.downloads.clone())
    }
    pub fn is_portable(&self) -> bool {
        self.portable
    }
    pub fn create(
        &self,
        url: &str,
        directory: &str,
        name: &str,
        immediate: bool,
    ) -> Result<(), Fault> {
        self.create_with_route(url, directory, name, immediate, RouteOverride::Auto)
    }
    pub fn create_with_route(
        &self,
        url: &str,
        directory: &str,
        name: &str,
        immediate: bool,
        route_override: RouteOverride,
    ) -> Result<(), Fault> {
        let directory = if directory.trim().is_empty() {
            self.downloads()
        } else {
            directory.trim().to_owned()
        };
        self.handle.create_with_route(
            Spec {
                url: url.trim().to_owned(),
                name: name.trim().to_owned(),
                directory,
                immediate,
            },
            Priority::Normal,
            route_override,
        )
    }
    /// 校验、热更新引擎双连接池并持久化分流与镜像策略。
    pub fn set_network_policy(&self, policy: NetworkPolicy) -> Result<(), Fault> {
        if policy.validate().is_err() {
            return Err(Fault::Invalid);
        }
        self.handle.set_network_policy(policy.clone())?;
        self.configure(|p| p.network = policy);
        Ok(())
    }
    pub fn set_route_override(&self, id: i64, route_override: RouteOverride) -> Result<(), Fault> {
        self.handle.set_route_override(id, route_override)
    }
    /// 按当前持久化的分流与镜像规则实时预判 URL 的下载路线，供新建弹窗与测试器展示。
    pub fn preview_route(&self, url: &str, route_override: RouteOverride) -> Option<RouteTrace> {
        self.preferences().network.preview(url, route_override)
    }
    pub fn delete_file(&self, row: &Row) -> Result<(), Fault> {
        if !row.can_delete_file() {
            return Err(Fault::FileChanged);
        }
        self.handle.delete_file(row.id(), row.revision().0)
    }
    pub fn remove(&self, id: i64) -> Result<(), Fault> {
        self.handle.remove(id)
    }
    pub fn pause(&self, id: i64) -> Result<(), Fault> {
        self.handle.pause(id)
    }
    pub fn resume(&self, id: i64, restart: bool) -> Result<(), Fault> {
        self.handle.resume(id, restart)
    }
}

/// The composition root waits only after the last window is gone.
pub struct Session {
    handle: Handle,
    settings: settings::Settings,
    writer: std::thread::JoinHandle<()>,
    finished: mpsc::Receiver<()>,
}
impl Session {
    pub fn shutdown(self) -> bool {
        self.handle.shutdown();
        self.settings.close();
        let _ = self.writer.join();
        self.finished.recv_timeout(Duration::from_secs(3)).is_ok()
    }
}

pub fn data_directory() -> Option<PathBuf> {
    BaseDirs::new().map(|dirs| dirs.config_dir().join("Rainfall"))
}

pub fn start<S: TaskStore>(
    factory: impl FnOnce() -> Result<S, Fault> + Send + 'static,
) -> (Session, Controller, Feed) {
    start_in(None, factory)
}
pub fn start_in<S: TaskStore>(
    directory: Option<PathBuf>,
    factory: impl FnOnce() -> Result<S, Fault> + Send + 'static,
) -> (Session, Controller, Feed) {
    start_with_directories(directory, None, factory)
}

/// The launcher supplies a portable default. A saved user choice still takes precedence.
pub fn start_with_directories<S: TaskStore>(
    directory: Option<PathBuf>,
    default_downloads: Option<PathBuf>,
    factory: impl FnOnce() -> Result<S, Fault> + Send + 'static,
) -> (Session, Controller, Feed) {
    let (settings, writer) = settings::Settings::open(directory);
    let p = settings.snapshot();
    let (releases, worker) = releases::Releases::channel();
    if p.automatic {
        releases.check();
    }
    let (handle, inbox, events) = scheduler::channels();
    let (done, finished) = mpsc::channel();
    let portable = default_downloads.is_some();
    let downloads = default_downloads
        .or_else(|| UserDirs::new()?.download_dir().map(PathBuf::from))
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    std::thread::spawn(move || {
        if let Ok(runtime) = tokio::runtime::Runtime::new() {
            runtime.spawn(worker);
            runtime.block_on(inbox.run_configured_with_network(
                factory(),
                p.connections,
                p.parallel,
                p.retries,
                p.rate,
                p.network,
            ));
            drop(runtime);
            let _ = done.send(());
        }
    });
    (
        Session {
            handle: handle.clone(),
            finished,
            settings: settings.clone(),
            writer,
        },
        Controller {
            handle,
            releases,
            downloads,
            settings,
            portable,
        },
        Feed {
            activation: Default::default(),
            events,
            samples: HashMap::new(),
        },
    )
}

/// Immutable presentation snapshot; the UI cannot mutate recovery offsets.
#[derive(Clone, Debug)]
pub struct Row {
    record: std::sync::Arc<TaskRecord>,
    speed: i64,
}
impl Row {
    pub fn id(&self) -> i64 {
        self.record.id
    }
    pub fn revision(&self) -> (i64, i64) {
        (self.record.generation, self.record.sequence)
    }
    pub fn state(&self) -> TaskState {
        self.record.state
    }
    pub fn name(&self) -> &str {
        if self.record.name.is_empty() {
            self.record
                .url
                .split(['?', '#'])
                .next()
                .unwrap_or_default()
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or("download")
        } else {
            &self.record.name
        }
    }
    pub fn url(&self) -> &str {
        &self.record.url
    }
    pub fn path(&self) -> &str {
        self.record
            .path
            .as_deref()
            .unwrap_or(&self.record.directory)
    }
    pub fn total(&self) -> Option<i64> {
        self.record.segments.total()
    }
    pub fn downloaded(&self) -> i64 {
        self.record.segments.downloaded()
    }
    pub fn percent(&self) -> Option<f64> {
        self.record.segments.percent(self.state())
    }
    pub fn speed(&self) -> i64 {
        self.speed
    }
    pub fn error(&self) -> Option<&str> {
        self.record.error.as_deref()
    }
    pub fn target(&self) -> Option<&std::path::Path> {
        self.record.path.as_deref().map(std::path::Path::new)
    }
    pub fn local(&self) -> LocalFile {
        self.record.local
    }
    pub fn can_open(&self) -> bool {
        self.local() == LocalFile::Normal && self.state() == Completed && self.target().is_some()
    }
    pub fn can_retry_now(&self) -> bool {
        self.state() == WaitingRetry
    }
    pub fn can_delete_file(&self) -> bool {
        cfg!(windows)
            && self.can_remove()
            && self.target().is_some()
            && self.record.identity.is_some()
            && self.local() == LocalFile::Normal
    }
    pub fn can_remove(&self) -> bool {
        self.state() != Pausing
    }
    pub fn can_pause(&self) -> bool {
        matches!(self.state(), Queued | Probing | Downloading | WaitingRetry)
    }
    pub fn can_resume(&self) -> bool {
        matches!(self.state(), Paused | Failed)
    }
    pub fn needs_restart(&self) -> bool {
        self.local() != LocalFile::Normal || scheduler::requires_restart(&self.record)
    }
    pub fn resumable(&self) -> bool {
        self.record.validator.is_some()
    }
    pub fn validator(&self) -> Option<&str> {
        self.record.validator.as_deref()
    }
    pub fn segments(&self) -> &[Segment] {
        self.record.segments.rows()
    }
    pub fn retries(&self) -> u8 {
        self.record.retries
    }
    pub fn created_at(&self) -> i64 {
        self.record.created_at
    }
    pub fn route(&self) -> Option<&RouteTrace> {
        self.record.route.as_ref()
    }
    pub fn route_override(&self) -> RouteOverride {
        self.record.route_override
    }
}

#[derive(Debug)]
pub enum Update {
    Removed(i64),
    Loaded(Vec<Row>),
    Changed { row: Row, created: bool },
    Error(Fault),
}

pub struct Feed {
    activation: std::sync::Arc<tokio::sync::Notify>,
    events: tokio::sync::mpsc::UnboundedReceiver<Event>,
    samples: HashMap<i64, (i64, i64, Instant)>,
}
impl Feed {
    fn row(&mut self, record: TaskRecord) -> Row {
        let now = Instant::now();
        let mut speed = 0;
        if record.state == Downloading {
            let bytes = record.segments.downloaded();
            if let Some((generation, prev, start)) = self
                .samples
                .insert(record.id, (record.generation, bytes, now))
                && generation == record.generation
                && bytes > prev
            {
                speed = ((bytes - prev) as f64 / now.duration_since(start).as_secs_f64()) as i64;
            }
        } else {
            self.samples.remove(&record.id);
        }
        Row {
            record: record.into(),
            speed,
        }
    }
    pub async fn receive(&mut self) -> Option<Update> {
        let event = self.events.recv().await?;
        let created = matches!(event, Event::Created(_));
        Some(match event {
            Event::Removed(id) => {
                self.samples.remove(&id);
                Update::Removed(id)
            }
            Event::Loaded(records) => {
                Update::Loaded(records.into_iter().map(|r| self.row(r)).collect())
            }
            Event::Created(t) | Event::Changed(t) => Update::Changed {
                row: self.row(t),
                created,
            },
            Event::Error(e) => Update::Error(e),
        })
    }
}

#[test]
fn command_availability_ignores_pausing() {
    let mut record = TaskRecord::queued(1, 0, String::new(), String::new(), String::new());
    for state in [
        Queued,
        Probing,
        Downloading,
        Pausing,
        Paused,
        WaitingRetry,
        Failed,
        Completed,
        Canceled,
        Verifying,
    ] {
        record.state = state;
        let row = Row {
            record: record.clone().into(),
            speed: 0,
        };
        assert_eq!(
            row.can_pause(),
            matches!(state, Queued | Probing | Downloading | WaitingRetry)
        );
        assert_eq!(row.can_retry_now(), state == WaitingRetry);
        assert!(!row.can_open());
        assert_eq!(row.can_remove(), state != Pausing);
        assert_eq!(row.can_resume(), matches!(state, Paused | Failed));
    }
}
