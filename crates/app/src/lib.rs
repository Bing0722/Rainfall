//! The runtime and SQLite owner live off the window thread.
pub mod brand;
pub mod desktop;
#[cfg(windows)]
pub mod instance;
pub mod logging;
mod releases;
mod settings;
pub mod updater;
use TaskState::*;
use directories::{BaseDirs, UserDirs};
pub use rainfall_engine::TransferStats;
use rainfall_engine::scheduler::{self, Event, Handle, Spec, TaskRecord, TaskStore};
pub use rainfall_engine::scheduler::{
    Fault, LocalFile, Priority, RouteOverride, RouteTrace, RouteTransport, Segment, TaskState,
};
pub use rainfall_engine::space::Warning as SpaceWarning;
pub use rainfall_engine::transfer::routing::{
    BUILTIN_DIRECT_MIRRORS, BUILTIN_PROXY_GITHUB, BUILTIN_PROXY_HUGGINGFACE, MirrorKind,
    MirrorRule, NetworkPolicy, ProxyMode, SplitMode, format_rule_list, parse_rule_list,
    validate_proxy_url,
};
pub use releases::{REPOSITORY, Release, ReleaseInfo};
pub use settings::{Preferences, RATES, REFRESH_INTERVALS};
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
pub use updater::{UpdateFailure, cleanup_stale_updates};

/// 实时速率滑动统计窗口（2.5 秒），用于平滑 100 ms 快照批与 256 KiB 块落盘突发抖动（ADR-032）。
const SPEED_WINDOW: Duration = Duration::from_millis(2_500);
/// 起步最短分母保护（0.25 秒），防止首块几十毫秒到达时算出虚假峰值。
const SPEED_MIN_DT: f64 = 0.25;
/// 连续时间指数平滑（EWMA）时间常数，确保不同事件到达节拍下平滑阻尼一致。
const SPEED_EWMA_TAU: f64 = 0.70;
/// 无新字节推进超过该阈值后开始在刷新节拍上平滑衰减速率。
const SPEED_STALL_GRACE: Duration = Duration::from_millis(1_200);
/// 样本合并最小间隔，避免同一毫秒级批连发塞满滑动队列。
const SPEED_SAMPLE_MIN_GAP: Duration = Duration::from_millis(40);

/// 单任务滑动时间窗 + 时间归一化 EWMA 速率估算器（ADR-032）。
#[derive(Clone, Debug)]
struct SpeedTracker {
    generation: i64,
    samples: VecDeque<(Instant, i64)>,
    last_progress_at: Instant,
    last_eval_at: Instant,
    smoothed: f64,
}

impl SpeedTracker {
    fn new(generation: i64, bytes: i64, now: Instant) -> Self {
        let mut samples = VecDeque::with_capacity(64);
        samples.push_back((now, bytes));
        Self {
            generation,
            samples,
            last_progress_at: now,
            last_eval_at: now,
            smoothed: 0.0,
        }
    }

    /// 吸收最新落盘字节偏移并返回平滑后的瞬时速率（B/s）。
    fn observe(&mut self, generation: i64, bytes: i64, now: Instant) -> i64 {
        let last_bytes = self.samples.back().map_or(0, |&(_, b)| b);
        if generation != self.generation || bytes < last_bytes {
            *self = Self::new(generation, bytes, now);
            return 0;
        }
        if bytes > last_bytes {
            self.last_progress_at = now;
            if let Some(back) = self.samples.back_mut()
                && now.duration_since(back.0) < SPEED_SAMPLE_MIN_GAP
            {
                back.0 = now;
                back.1 = bytes;
            } else {
                self.samples.push_back((now, bytes));
            }
        }
        self.evaluate(bytes, now)
    }

    /// 在长时间无新事件时按当前单调时钟平滑衰减停滞速率。
    fn decay(&mut self, bytes: i64, now: Instant) -> Option<i64> {
        if now.duration_since(self.last_progress_at) < SPEED_STALL_GRACE {
            return None;
        }
        let prev = self.smoothed.round().max(0.0) as i64;
        let next = self.evaluate(bytes, now);
        (next != prev).then_some(next)
    }

    fn evaluate(&mut self, latest_bytes: i64, now: Instant) -> i64 {
        // 保留一个贴近窗口左边界的锚点样本，避免最旧样本出队时分母突跳。
        while self.samples.len() > 2 && now.duration_since(self.samples[1].0) >= SPEED_WINDOW {
            self.samples.pop_front();
        }
        let (t0, b0) = self.samples.front().copied().unwrap_or((now, latest_bytes));
        let stalled = now.duration_since(self.last_progress_at);
        let raw_rate = if stalled >= SPEED_WINDOW {
            0.0
        } else {
            let span = now.duration_since(t0).as_secs_f64().max(SPEED_MIN_DT);
            ((latest_bytes - b0).max(0) as f64) / span
        };

        let dt = now.duration_since(self.last_eval_at).as_secs_f64().max(0.0);
        self.last_eval_at = now;
        if self.smoothed <= 0.0 && raw_rate > 0.0 {
            self.smoothed = raw_rate;
        } else if dt > 0.0 {
            let alpha = 1.0 - (-dt / SPEED_EWMA_TAU).exp();
            self.smoothed += alpha * (raw_rate - self.smoothed);
        }
        if stalled >= SPEED_WINDOW && self.smoothed < 32.0 {
            self.smoothed = 0.0;
        }
        self.smoothed.round().max(0.0) as i64
    }
}

#[derive(Clone)]
pub struct Controller {
    handle: Handle,
    settings: settings::Settings,
    releases: releases::Releases,
    pending_install: std::sync::Arc<std::sync::Mutex<Option<updater::PendingInstall>>>,
    downloads: String,
    portable: bool,
}
impl Controller {
    /// 读取最近一轮全队列快照，窗口关闭或过滤时仍由引擎继续监测。
    /// 旧行不能展示下一代的速度，重启后没有采样时隐藏统计。
    pub fn transfer_stats(&self, row: &Row) -> Option<TransferStats> {
        self.handle.transfer_stats(row.id(), row.revision().0)
    }
    pub fn space_warnings(&self) -> std::sync::Arc<Vec<SpaceWarning>> {
        self.handle.space_warnings()
    }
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
    /// 预览和入队共用目录选择逻辑，手动目录始终原样优先。
    pub fn destination(&self, url: &str, directory: &str, name: &str) -> String {
        let prefs = self.preferences();
        destination(
            prefs.directory.as_deref().unwrap_or(&self.downloads),
            prefs.classify,
            url,
            directory,
            name,
        )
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
        self.create_configured(
            url,
            directory,
            name,
            immediate,
            route_override,
            Priority::Normal,
        )
    }
    pub fn replace_url(&self, row: &Row, url: &str) -> Result<(), Fault> {
        self.handle.replace_url(row.id(), row.revision(), url)
    }
    pub fn set_priority(&self, id: i64, priority: Priority) -> Result<(), Fault> {
        self.handle.set_priority(id, priority)
    }
    pub fn create_configured(
        &self,
        url: &str,
        directory: &str,
        name: &str,
        immediate: bool,
        route_override: RouteOverride,
        priority: Priority,
    ) -> Result<(), Fault> {
        let directory = self.destination(url, directory, name);
        self.handle.create_with_route(
            Spec {
                url: url.trim().to_owned(),
                name: name.trim().to_owned(),
                directory,
                immediate,
            },
            priority,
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
    let updates_dir = directory
        .as_deref()
        .map(|d| d.join("updates"))
        .unwrap_or_else(|| std::env::temp_dir().join("Rainfall-updates"));
    let (settings, writer) = settings::Settings::open(directory);
    let p = settings.snapshot();
    let (releases, worker) = releases::Releases::channel(settings.clone(), updates_dir);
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
            pending_install: std::sync::Arc::default(),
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
    /// 必须在后台线程调用。校验期间文件可能被移动，返回结果前再核对一次路径身份。
    pub fn verify_sha256(&self, expected: &str) -> Result<bool, Fault> {
        let expected = updater::normalize_sha256_hex(expected).ok_or(Fault::Invalid)?;
        if !self.can_open() {
            return Err(Fault::FileChanged);
        }
        let file =
            rainfall_engine::target::open_verified(&self.record).map_err(|_| Fault::FileChanged)?;
        let actual = updater::sha256_reader(file).map_err(|_| Fault::FileChanged)?;
        rainfall_engine::target::verify(&self.record).map_err(|_| Fault::FileChanged)?;
        Ok(actual == expected)
    }
    pub fn priority(&self) -> Priority {
        self.record.priority
    }
    pub fn rate_limit(&self) -> i64 {
        self.record.rate_limit
    }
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
    /// 仅更新展示速率，不触碰持久化偏移或修订号。
    pub fn with_speed(&self, speed: i64) -> Self {
        Self {
            record: self.record.clone(),
            speed: speed.max(0),
        }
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
    /// 完成后文件复查只更新内存序号，末次提交时间即完成时间。
    pub fn completed_at(&self) -> Option<i64> {
        (self.state() == Completed).then_some(self.record.updated_at)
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
    Changed {
        row: Row,
        created: bool,
    },
    /// 停滞下载任务的平滑速率衰减更新：`(task_id, generation, smoothed_speed)`。
    Speeds(Vec<(i64, i64, i64)>),
    Error(Fault),
}

pub struct Feed {
    activation: std::sync::Arc<tokio::sync::Notify>,
    events: tokio::sync::mpsc::UnboundedReceiver<Event>,
    samples: HashMap<i64, SpeedTracker>,
}
impl Feed {
    fn row(&mut self, record: TaskRecord) -> Row {
        let now = Instant::now();
        let speed = if record.state == Downloading {
            let bytes = record.segments.downloaded();
            self.samples
                .entry(record.id)
                .and_modify(|tracker| {
                    let _ = tracker.observe(record.generation, bytes, now);
                })
                .or_insert_with(|| SpeedTracker::new(record.generation, bytes, now))
                .smoothed
                .round()
                .max(0.0) as i64
        } else {
            self.samples.remove(&record.id);
            0
        };
        Row {
            record: record.into(),
            speed,
        }
    }
    pub(crate) fn decay_stalled<'a>(
        &mut self,
        rows: impl Iterator<Item = &'a Row>,
        now: Instant,
    ) -> Vec<(i64, i64, i64)> {
        let mut updates = Vec::new();
        for row in rows {
            if row.state() != Downloading {
                continue;
            }
            let Some(tracker) = self.samples.get_mut(&row.id()) else {
                continue;
            };
            if tracker.generation != row.revision().0 {
                continue;
            }
            if let Some(next_speed) = tracker.decay(row.downloaded(), now)
                && next_speed != row.speed()
            {
                updates.push((row.id(), tracker.generation, next_speed));
            }
        }
        updates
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

#[test]
fn speed_tracker_smooths_bursty_chunks_and_decays_cleanly_on_stall() {
    let start = Instant::now();
    let mut tracker = SpeedTracker::new(1, 0, start);
    let mut bytes = 0_i64;
    let mut readings = Vec::new();
    // 模拟 10 MB/s 平均吞吐，但以 256 KiB 块不均匀突发到达且夹杂零增量刷新事件。
    for step in 1..=40_u64 {
        let at = start + Duration::from_millis(step * 100);
        if step % 3 != 0 {
            bytes += 1_500_000;
        }
        readings.push(tracker.observe(1, bytes, at));
    }
    // 稳定后（后半段）不应因零增量事件瞬间跌到 0，且波动收敛在合理区间内。
    let tail = &readings[20..];
    assert!(tail.iter().all(|&s| s > 6_000_000 && s < 14_000_000));
    let min = *tail.iter().min().unwrap();
    let max = *tail.iter().max().unwrap();
    assert!(
        (max - min) < 3_500_000,
        "jitter too wide: min={min} max={max}"
    );

    // 停滞期间应逐步平滑衰减并最终归零。
    let last_at = start + Duration::from_millis(4_000);
    let mid_decay = tracker.decay(bytes, last_at + Duration::from_millis(2_000));
    assert!(mid_decay.is_some_and(|s| s < readings[39]));
    let mut settled = mid_decay.unwrap();
    for sec in 3..=12_u64 {
        if let Some(next) = tracker.decay(bytes, last_at + Duration::from_secs(sec)) {
            assert!(next <= settled);
            settled = next;
        }
    }
    assert_eq!(settled, 0);

    // 代次切换应重置样本而不混用旧代字节。
    assert_eq!(
        tracker.observe(2, 500, last_at + Duration::from_secs(13)),
        0
    );
}

/// 片段不会发往服务器。查询参数可能选择不同资源，不能为匹配签名链接而删除。
pub fn download_key(raw: &str) -> String {
    let Ok(mut url) = reqwest::Url::parse(raw.trim()) else {
        return raw.trim().to_owned();
    };
    url.set_fragment(None);
    url.to_string()
}

#[test]
fn duplicate_key_preserves_resource_selectors() {
    let key = download_key("HTTPS://EXAMPLE.org:443/File?id=1#part");
    assert_eq!(key, download_key("https://example.org/File?id=1"));
    assert_ne!(key, download_key("https://example.org/File?id=2"));
    assert_ne!(key, download_key("https://example.org/file?id=1"));
}

/// 目录名是固定白名单，远端文件名只参与扩展名匹配，不能注入路径。
fn destination(base: &str, enabled: bool, url: &str, directory: &str, name: &str) -> String {
    if !directory.trim().is_empty() {
        return directory.trim().to_owned();
    }
    if !enabled || base.is_empty() {
        return base.to_owned();
    }
    let leaf = rainfall_engine::target::suggested_name(url, name);
    let ext = std::path::Path::new(&leaf)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let category = match ext.as_str() {
        "pdf" | "doc" | "docx" | "ppt" | "pptx" | "xls" | "xlsx" | "csv" | "txt" | "md"
        | "epub" | "rtf" | "odt" => "文档",
        "png" | "jpg" | "jpeg" | "webp" | "avif" | "gif" | "bmp" | "svg" | "heic" | "tiff" => {
            "图片"
        }
        "flac" | "wav" | "mp3" | "ogg" | "opus" | "m4a" | "aac" => "音频",
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "flv" | "wmv" => "视频",
        "zip" | "7z" | "rar" | "gz" | "tar" | "xz" | "zst" | "tgz" | "bz2" => "压缩包",
        "exe" | "msi" | "msix" | "apk" | "dmg" | "deb" | "rpm" | "iso" => "软件",
        "gguf" | "safetensors" | "onnx" | "ckpt" | "pt" | "pth" => "模型",
        _ => return base.to_owned(),
    };
    PathBuf::from(base).join(category).display().to_string()
}

#[test]
fn classification_obeys_manual_name_and_directory() {
    let url = "https://example.org/book%2EPDF?file=a.zip#b.png";
    let pick = |manual, name| destination("base", true, url, manual, name);
    assert_eq!(pick("manual", "a.jpg"), "manual");
    assert_eq!(
        PathBuf::from(pick("", "")),
        PathBuf::from("base").join("文档")
    );
    assert_eq!(
        PathBuf::from(pick("", "a.JPG")),
        PathBuf::from("base").join("图片")
    );
    assert_eq!(pick("", "unknown.part"), "base");
    assert_eq!(destination("base", false, url, "", ""), "base");
    assert_eq!(
        destination("base", true, "https://example.org/get?file=x.mp4", "", ""),
        "base"
    );
}
