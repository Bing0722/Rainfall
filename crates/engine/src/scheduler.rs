//! One scheduler owns all transitions and the store. Workers may only return
//! observations for the run they were given. A stop never aborts an active write.
mod retry;
use crate::{
    target::{self, TargetError},
    transfer::{HttpClient, Prepared, TransferError, TransferReport, routing::NetworkPolicy},
    writer::{Position, Run, WriteError},
};
use TaskState::*;
pub use rainfall_domain::{
    LocalFile, Priority, RouteOverride, RouteTrace, RouteTransport, Segment, TaskRecord, TaskState,
};
use rainfall_domain::{SegmentMap, TaskStateMachine};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use thiserror::Error;
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::{self, JoinSet},
    time,
};

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum Fault {
    #[error("storage operation failed")]
    Storage,
    #[error("database requires a newer version")]
    Newer,
    #[error("migration failed")]
    Migration,
    #[error("database is busy")]
    Busy,
    #[error("file changed or missing")]
    FileChanged,
    #[error("file could not be deleted")]
    DeleteFile,
    #[error("worker unavailable")]
    Worker,
    #[error("invalid download request")]
    Invalid,
    #[error("queue is full")]
    Full,
}

pub trait TaskStore: Send + 'static {
    fn load(&mut self) -> Result<Vec<TaskRecord>, Fault>;
    fn save(&mut self, tasks: &[TaskRecord]) -> Result<(), Fault>;
    fn remove(&mut self, _: &TaskRecord) -> Result<(), Fault> {
        Err(Fault::Storage)
    }
    fn clean_exit(&mut self, now: i64) -> Result<(), Fault>;
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub url: String,
    pub directory: String,
    pub name: String,
    pub immediate: bool,
}

impl Spec {
    pub fn valid(&self) -> bool {
        std::path::Path::new(&self.directory).is_absolute() && download_url(&self.url).is_some()
    }
}

fn download_url(raw: &str) -> Option<reqwest::Url> {
    reqwest::Url::parse(raw).ok().filter(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.username().is_empty()
            && url.password().is_none()
            && url.has_host()
    })
}

/// 仅替换请求入口和预期目标，后续仍由 prepare 复核远端证据并重新打开本地文件。
fn replace_source(t: &mut TaskRecord, mut url: reqwest::Url) {
    url.set_fragment(None);
    let same_object_path = t
        .final_url
        .as_deref()
        .and_then(download_url)
        .is_some_and(|old| old.origin() == url.origin() && old.path() == url.path());
    let strong = t
        .validator
        .as_deref()
        .is_some_and(|tag| tag.starts_with('"') && tag.ends_with('"'));
    if t.path.is_none() {
        // 尚未占位的任务可能保留上一次空间预检的长度，新地址必须重新估计。
        t.segments = SegmentMap::unknown();
    }
    t.url = url.to_string();
    t.route = None;
    if t.path.is_some() && strong && same_object_path {
        t.final_url = Some(t.url.clone());
    } else {
        // 跨资源的 ETag 即使字面相同也无权拼接。移除预期目标使普通继续命令失效。
        t.final_url = None;
        t.validator = None;
    }
    if t.error.as_deref() != Some("changed") {
        t.error = None;
    }
}

#[derive(Debug)]
enum Command {
    ReplaceUrl(i64, (i64, i64), reqwest::Url),
    Priority(i64, Priority),
    Create(Spec, Priority, RouteOverride),
    Remove(i64, Option<i64>),
    Parallel(u8),
    Connections(u8),
    Retries(u8),
    Rate(Option<i64>, i64),
    Network(Box<NetworkPolicy>),
    Route(i64, RouteOverride),
    Resume(i64, bool),
}

#[derive(Debug)]
pub enum Event {
    Loaded(Vec<TaskRecord>),
    Removed(i64),
    Created(TaskRecord),
    Changed(TaskRecord),
    Error(Fault),
}

#[derive(Clone)]
pub struct Handle {
    stats: crate::metrics::Registry,
    space: watch::Receiver<Arc<Vec<crate::space::Warning>>>,
    commands: mpsc::Sender<Command>,
    pause: mpsc::Sender<i64>,
    quit: watch::Sender<bool>,
}

fn send<T>(tx: &mpsc::Sender<T>, cmd: T) -> Result<(), Fault> {
    tx.try_send(cmd).map_err(|e| match e {
        mpsc::error::TrySendError::Full(_) => Fault::Full,
        mpsc::error::TrySendError::Closed(_) => Fault::Worker,
    })
}

impl Handle {
    pub fn transfer_stats(&self, id: i64, generation: i64) -> Option<crate::TransferStats> {
        self.stats.snapshot(id, generation)
    }
    pub fn space_warnings(&self) -> Arc<Vec<crate::space::Warning>> {
        self.space.borrow().clone()
    }
    pub fn create(&self, spec: Spec) -> Result<(), Fault> {
        self.create_with_route(spec, Priority::Normal, RouteOverride::Auto)
    }
    pub fn create_with_priority(&self, spec: Spec, priority: Priority) -> Result<(), Fault> {
        self.create_with_route(spec, priority, RouteOverride::Auto)
    }
    pub fn create_with_route(
        &self,
        spec: Spec,
        priority: Priority,
        route_override: RouteOverride,
    ) -> Result<(), Fault> {
        if !spec.valid() {
            return Err(Fault::Invalid);
        }
        send(
            &self.commands,
            Command::Create(spec, priority, route_override),
        )
    }
    pub fn set_network_policy(&self, policy: NetworkPolicy) -> Result<(), Fault> {
        if policy.validate().is_err() {
            return Err(Fault::Invalid);
        }
        send(&self.commands, Command::Network(Box::new(policy)))
    }
    pub fn set_route_override(&self, id: i64, route_override: RouteOverride) -> Result<(), Fault> {
        send(&self.commands, Command::Route(id, route_override))
    }
    pub fn replace_url(&self, id: i64, revision: (i64, i64), raw: &str) -> Result<(), Fault> {
        let url = download_url(raw.trim()).ok_or(Fault::Invalid)?;
        send(&self.commands, Command::ReplaceUrl(id, revision, url))
    }
    pub fn set_priority(&self, id: i64, priority: Priority) -> Result<(), Fault> {
        send(&self.commands, Command::Priority(id, priority))
    }
    pub fn set_rate(&self, id: Option<i64>, rate: i64) -> Result<(), Fault> {
        if rate < 0 {
            return Err(Fault::Invalid);
        }
        send(&self.commands, Command::Rate(id, rate))
    }
    pub fn set_retries(&self, count: u8) -> Result<(), Fault> {
        send(&self.commands, Command::Retries(count))
    }
    pub fn set_connections(&self, count: u8) -> Result<(), Fault> {
        if !(1..=6).contains(&count) {
            return Err(Fault::Invalid);
        }
        send(&self.commands, Command::Connections(count))
    }
    pub fn set_parallel(&self, count: u8) -> Result<(), Fault> {
        if !(1..=10).contains(&count) {
            return Err(Fault::Invalid);
        }
        send(&self.commands, Command::Parallel(count))
    }
    pub fn remove(&self, id: i64) -> Result<(), Fault> {
        send(&self.commands, Command::Remove(id, None))
    }
    pub fn delete_file(&self, id: i64, generation: i64) -> Result<(), Fault> {
        send(&self.commands, Command::Remove(id, Some(generation)))
    }
    pub fn pause(&self, id: i64) -> Result<(), Fault> {
        send(&self.pause, id)
    }
    pub fn resume(&self, id: i64, restart: bool) -> Result<(), Fault> {
        send(&self.commands, Command::Resume(id, restart))
    }
    pub fn shutdown(&self) {
        self.quit.send_replace(true);
    }
}

pub struct Inbox {
    stats: crate::metrics::Registry,
    space: watch::Sender<Arc<Vec<crate::space::Warning>>>,
    commands: mpsc::Receiver<Command>,
    pause: mpsc::Receiver<i64>,
    quit: watch::Receiver<bool>,
    events: mpsc::UnboundedSender<Event>,
}

pub fn channels() -> (Handle, Inbox, mpsc::UnboundedReceiver<Event>) {
    let stats = crate::metrics::Registry::default();
    let (space_tx, space) = watch::channel(Arc::default());
    let (commands, rx) = mpsc::channel(64);
    let (pause, control) = mpsc::channel(32);
    let (quit, shutdown) = watch::channel(false);
    let (events, out) = mpsc::unbounded_channel();
    (
        Handle {
            stats: stats.clone(),
            space,
            commands,
            pause,
            quit,
        },
        Inbox {
            stats,
            space: space_tx,
            commands: rx,
            pause: control,
            quit: shutdown,
            events,
        },
        out,
    )
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn transition(t: &mut TaskRecord, to: TaskState) {
    if TaskStateMachine::can_transition(t.state, to) {
        t.state = to;
        if to == Probing {
            t.local = LocalFile::Normal;
        }
    } else {
        tracing::warn!(name:"invalid_transition",target:"app.engine.sched",task_id=t.id,generation=t.generation,from=format!("{:?}",t.state).as_str(),to=format!("{to:?}").as_str());
        debug_assert!(false, "invalid transition {:?} -> {to:?}", t.state);
    }
}

fn stamp(t: &mut TaskRecord) {
    t.sequence += 1;
    t.updated_at = now();
}

pub fn requires_restart(t: &TaskRecord) -> bool {
    t.path.is_some()
        && (t.validator.is_none()
            || t.final_url.is_none()
            || t.segments
                .total()
                .is_none_or(|n| n <= t.segments.downloaded())
            || matches!(t.error.as_deref(), Some("changed" | "restart")))
}

struct Active {
    stop: Option<oneshot::Sender<()>>,
    progress: Option<watch::Receiver<Vec<Option<Position>>>>,
    last: u64,
    dirty: bool,
}

enum Fact {
    Ready(Box<(TaskRecord, File, Prepared)>),
    Drained(TransferReport),
    Transfer(TransferError),
    Failed(&'static str, Option<SegmentMap>),
    Interrupted,
}

struct Scheduler<S> {
    store: S,
    inbox: Inbox,
    tasks: BTreeMap<i64, TaskRecord>,
    active: HashMap<i64, Active>,
    workers: JoinSet<(Run, Fact)>,
    pending_removal: HashMap<i64, Option<i64>>,
    last_id: i64,
    parallel: usize,
    retry_limit: u8,
    budgets: HashMap<i64, retry::Budget>,
    limit: u8,
    client: Arc<HttpClient>,
}

impl Inbox {
    /// Run on the dedicated scheduler thread, never on the GPUI executor.
    pub async fn run(self, store: Result<impl TaskStore, Fault>) {
        self.run_with_limit(store, 4).await
    }

    /// Limit simultaneous requests per task without repartitioning restored maps.
    pub async fn run_with_limit(self, store: Result<impl TaskStore, Fault>, limit: u8) {
        self.run_configured(store, limit, 3, 5, 0).await
    }

    /// Apply restored limits before scheduling any queued work.
    pub async fn run_configured(
        self,
        store: Result<impl TaskStore, Fault>,
        limit: u8,
        parallel: usize,
        retry_limit: u8,
        rate: i64,
    ) {
        self.run_configured_with_network(
            store,
            limit,
            parallel,
            retry_limit,
            rate,
            NetworkPolicy::default(),
        )
        .await
    }

    /// 在调度首个任务前同时注入持久化的分流与镜像策略（ADR-031）。
    pub async fn run_configured_with_network(
        self,
        store: Result<impl TaskStore, Fault>,
        limit: u8,
        parallel: usize,
        retry_limit: u8,
        rate: i64,
        policy: NetworkPolicy,
    ) {
        let events = self.events.clone();
        let result = async {
            let effective_policy = if policy.validate().is_ok() {
                policy
            } else {
                NetworkPolicy::default()
            };
            let mut scheduler = Scheduler {
                store: store?,
                inbox: self,
                tasks: BTreeMap::new(),
                active: HashMap::new(),
                workers: JoinSet::new(),
                pending_removal: Default::default(),
                last_id: 0,
                parallel: parallel.clamp(1, 10),
                retry_limit,
                budgets: HashMap::new(),
                limit,
                client: Arc::new(
                    HttpClient::with_policy(effective_policy).map_err(|_| Fault::Worker)?,
                ),
            };
            scheduler.client.limiter().set(None, rate.max(0));
            scheduler.restore()?;
            scheduler.drive().await
        }
        .await;
        if let Err(error) = result {
            tracing::error!(name:"scheduler_stopped",target:"app.engine.sched", "");
            let _ = events.send(Event::Error(error));
        }
    }
}

impl<S: TaskStore> Scheduler<S> {
    fn restore(&mut self) -> Result<(), Fault> {
        let mut changed = Vec::new();
        for mut t in self.store.load()? {
            if matches!(t.state, Probing | Downloading) {
                transition(&mut t, Pausing)
            }
            if matches!(t.state, Pausing | WaitingRetry) {
                transition(&mut t, Paused);
                stamp(&mut t);
                changed.push(t.clone());
            }
            self.client.limiter().set(Some(t.id), t.rate_limit);
            self.last_id = self.last_id.max(t.id);
            self.tasks.insert(t.id, t);
        }
        if !changed.is_empty() {
            self.store.save(&changed)?
        }
        tracing::info!(name:"recovered",target:"app.engine.sched",tasks=self.tasks.len());
        let _ = self
            .inbox
            .events
            .send(Event::Loaded(self.tasks.values().cloned().collect()));
        Ok(())
    }

    fn commit(&mut self, mut t: TaskRecord, created: bool) -> Result<(), Fault> {
        stamp(&mut t);
        self.store.save(std::slice::from_ref(&t))?;
        // 只有持久化成功后才确认状态，尤其不能提前记录已暂停。
        if t.state == Failed {
            tracing::error!(name:"task_failed",target:"app.engine.sched",task_id=t.id,generation=t.generation,sequence=t.sequence,reason=t.error.as_deref().unwrap_or("unknown").rsplit(':').next().unwrap_or("unknown"));
        } else {
            tracing::info!(name:"task_committed",target:"app.engine.sched",task_id=t.id,generation=t.generation,sequence=t.sequence,created,state=format!("{:?}",t.state).as_str(),bytes=t.segments.downloaded());
        }
        if let Some(active) = self.active.get_mut(&t.id) {
            active.dirty = false;
        }
        self.tasks.insert(t.id, t.clone());
        let _ = self.inbox.events.send(if created {
            Event::Created(t)
        } else {
            Event::Changed(t)
        });
        Ok(())
    }

    async fn remove(&mut self, id: i64, delete_generation: Option<i64>) -> Result<(), Fault> {
        let Some(t) = self.tasks.get(&id) else {
            return Ok(());
        };
        if delete_generation.is_some_and(|g| g != t.generation || t.path.is_none()) {
            let _ = self.inbox.events.send(Event::Error(Fault::FileChanged));
            return Ok(());
        }
        if self.active.contains_key(&id) {
            self.pending_removal.entry(id).or_insert(delete_generation);
            return self.pause(id);
        }
        if delete_generation.is_some() {
            let copy = t.clone();
            let result = task::spawn_blocking(move || target::delete_verified(&copy)).await;
            let fault = match result {
                Ok(Ok(())) => None,
                Ok(Err(TargetError::Changed)) => Some(Fault::FileChanged),
                Ok(Err(TargetError::Io(e))) if e.kind() == std::io::ErrorKind::NotFound => {
                    Some(Fault::FileChanged)
                }
                _ => Some(Fault::DeleteFile),
            };
            if let Some(fault) = fault {
                let _ = self.inbox.events.send(Event::Error(fault));
                return Ok(());
            }
        }
        if let Err(e) = self.store.remove(t) {
            let _ = self.inbox.events.send(Event::Error(e));
            return Ok(());
        }
        self.client.limiter().set(Some(id), 0);
        tracing::info!(name:"task_removed",target:"app.engine.sched",task_id=id,generation=t.generation);
        self.tasks.remove(&id);
        self.inbox.stats.remove(id);
        self.budgets.remove(&id);
        let _ = self.inbox.events.send(Event::Removed(id));
        Ok(())
    }
    async fn command(&mut self, cmd: Command) -> Result<(), Fault> {
        match cmd {
            Command::Remove(id, generation) => self.remove(id, generation).await,
            Command::ReplaceUrl(id, revision, url) => {
                let Some(mut t) = self
                    .tasks
                    .get(&id)
                    .filter(|t| {
                        matches!(t.state, Paused | Failed)
                            && (t.generation, t.sequence) == revision
                            && !self.active.contains_key(&id)
                    })
                    .cloned()
                else {
                    let _ = self.inbox.events.send(Event::Error(Fault::Invalid));
                    return Ok(());
                };
                replace_source(&mut t, url);
                self.commit(t, false)
            }
            Command::Priority(id, priority) => {
                // 只更新队列排序依据，不中断活动连接或重置退避时间。
                if let Some(mut t) = self.tasks.get(&id).cloned()
                    && t.state != Completed
                    && t.priority != priority
                {
                    t.priority = priority;
                    self.commit(t, false)?;
                }
                Ok(())
            }
            Command::Rate(id, rate) => {
                if let Some(key) = id {
                    let Some(mut t) = self.tasks.get(&key).cloned() else {
                        return Ok(());
                    };
                    // 持久化失败时保留旧配额，保证界面与实际桶上限一致。
                    t.rate_limit = rate;
                    self.commit(t, false)?;
                }
                self.client.limiter().set(id, rate);
                Ok(())
            }
            Command::Retries(count) => {
                self.retry_limit = count;
                Ok(())
            }
            Command::Connections(count) => {
                self.limit = count;
                Ok(())
            }
            Command::Parallel(count) => {
                self.parallel = usize::from(count);
                Ok(())
            }
            Command::Network(policy) => {
                if self.client.set_network_policy(*policy).is_err() {
                    let _ = self.inbox.events.send(Event::Error(Fault::Invalid));
                }
                Ok(())
            }
            Command::Route(id, route_override) => {
                let Some(mut t) = self.tasks.get(&id).cloned() else {
                    return Ok(());
                };
                if matches!(t.state, Queued | Paused | Failed) {
                    t.route_override = route_override;
                    // 仅在尚未落盘（0 字节）时清空旧路线，以便下次探测应用新覆盖策略；
                    // 已有本地断点文件时保留 source_url 锁源不跨源混写。
                    if t.path.is_none() {
                        t.route = None;
                    }
                    self.commit(t, false)?;
                }
                Ok(())
            }
            Command::Create(spec, priority, route_override) => {
                self.last_id = self.last_id.checked_add(1).ok_or(Fault::Storage)?;
                let id = self.last_id;
                let mut t = TaskRecord::queued(id, now(), spec.url, spec.directory, spec.name);
                t.priority = priority;
                t.route_override = route_override;
                if !spec.immediate {
                    transition(&mut t, Paused)
                }
                self.commit(t, true)
            }
            Command::Resume(id, restart) => {
                let Some(mut t) = self.tasks.get(&id).cloned() else {
                    return Ok(());
                };
                if t.state == WaitingRetry && !restart {
                    if let Some(b) = self.budgets.get_mut(&id) {
                        b.due = None
                    }
                    t.error = None;
                    transition(&mut t, Queued);
                    return self.commit(t, false);
                }
                if !matches!(t.state, Paused | Failed) {
                    return Ok(());
                }
                if requires_restart(&t) && !restart {
                    let _ = self.inbox.events.send(Event::Error(Fault::Invalid));
                    return Ok(());
                }
                if restart {
                    t.generation += 1;
                    t.local = LocalFile::Normal;
                    t.path = None;
                    t.identity = None;
                    t.final_url = None;
                    t.validator = None;
                    t.route = None;
                    t.segments = SegmentMap::unknown();
                }
                t.error = None;
                t.retries = 0;
                self.budgets.remove(&id);
                transition(&mut t, Queued);
                self.commit(t, false)
            }
        }
    }

    fn pause(&mut self, id: i64) -> Result<(), Fault> {
        let Some(mut t) = self.tasks.get(&id).cloned() else {
            return Ok(());
        };
        match t.state {
            Queued | WaitingRetry => {
                self.budgets.remove(&id);
                transition(&mut t, Paused)
            }
            Downloading | Probing => {
                transition(&mut t, Pausing);
                if let Some(stop) = self.active.get_mut(&id).and_then(|a| a.stop.take()) {
                    let _ = stop.send(());
                }
            }
            _ => return Ok(()),
        }
        self.commit(t, false)
    }

    fn schedule(&mut self) -> Result<(), Fault> {
        let now = time::Instant::now();
        let ready: Vec<_> = self
            .budgets
            .iter_mut()
            .filter_map(|(&id, b)| b.due.take_if(|d| *d <= now).map(|_| id))
            .collect();
        for id in ready {
            if let Some(mut t) = self
                .tasks
                .get(&id)
                .filter(|t| t.state == WaitingRetry)
                .cloned()
            {
                transition(&mut t, Queued);
                t.error = None;
                self.commit(t, false)?;
            }
        }
        while self.active.len() < self.parallel {
            let Some(mut t) = self
                .tasks
                .values()
                .filter(|t| t.state == Queued)
                .min_by_key(|t| (std::cmp::Reverse(t.priority), t.created_at, t.id))
                .cloned()
            else {
                break;
            };
            t.generation += 1;
            transition(&mut t, Probing);
            self.commit(t.clone(), false)?;
            let run = Run {
                task_id: t.id,
                generation: t.generation,
            };
            let (stop, rx) = oneshot::channel();
            self.active.insert(
                t.id,
                Active {
                    stop: Some(stop),
                    progress: None,
                    last: 0,
                    dirty: false,
                },
            );
            tracing::debug!(name:"scheduled",target:"app.engine.sched",task_id=t.id,generation=t.generation,active=self.active.len());
            let client = self.client.clone();
            let limit = self.limit;
            self.workers
                .spawn(async move { (run, prepare(client, t, rx, limit).await) });
        }
        Ok(())
    }

    fn observe(&mut self, flush: bool) -> Result<(), Fault> {
        let mut batch = Vec::new();
        for (&id, active) in &mut self.active {
            let t = self.tasks.get_mut(&id).ok_or(Fault::Worker)?;
            if let Some(rx) = &mut active.progress {
                // 快照按段排列，序号按写入顺序递增。例如两段依次读到 12、11，
                // 若上次只处理到 10，两条都要接收，不能用刚看到的 12 过滤掉 11。
                let previous = active.last;
                for pos in rx.borrow_and_update().iter().flatten() {
                    if pos.run.task_id == id
                        && pos.run.generation == t.generation
                        && pos.sequence > previous
                    {
                        t.segments
                            .acknowledge(pos.segment, pos.offset)
                            .map_err(|_| Fault::Worker)?;
                        active.last = active.last.max(pos.sequence);
                    }
                }
                if active.last > previous {
                    stamp(t);
                    active.dirty = true;
                    let _ = self.inbox.events.send(Event::Changed(t.clone()));
                }
            }
            if flush && active.dirty {
                active.dirty = false;
                batch.push(t.clone());
            }
        }
        if !batch.is_empty() {
            self.store.save(&batch)?
        }
        Ok(())
    }

    async fn fact(&mut self, run: Run, fact: Fact) -> Result<(), Fault> {
        let id = run.task_id;
        let Some(mut t) = self
            .tasks
            .get(&id)
            .filter(|t| t.generation == run.generation)
            .cloned()
        else {
            return Ok(());
        };
        self.active.remove(&id);
        let removal = self.pending_removal.remove(&id);
        let stopping = t.state == Pausing;
        let mut error = None;
        let mut retry_stop = None;
        let mut transfer = None;
        match fact {
            Fact::Ready(prepared) => {
                let (info, file, response) = *prepared;
                t.path = info.path;
                t.name = info.name;
                t.identity = info.identity;
                t.final_url = info.final_url;
                t.segments = info.segments;
                t.validator = info.validator;
                t.route = info.route;
                tracing::info!(name:"probe_completed",target:"app.probe",task_id=id,generation=t.generation,bytes=t.segments.total(),segments=t.segments.rows().len(),resumable=t.validator.is_some());
                if !stopping {
                    let count = t.segments.rows().len();
                    let checkpoint = t.clone();
                    transition(&mut t, Downloading);
                    self.commit(t, false)?;
                    let (stop, rx) = oneshot::channel();
                    let (tx, progress) = watch::channel(vec![None; count]);
                    self.active.insert(
                        id,
                        Active {
                            stop: Some(stop),
                            progress: Some(progress),
                            last: 0,
                            dirty: false,
                        },
                    );
                    let meter = self.inbox.stats.start(run);
                    self.workers.spawn(async move {
                        let result = response
                            .save_controlled(run, file, checkpoint, meter.clone(), rx, |pos| {
                                tx.send_modify(|rows| rows[pos.segment] = Some(pos));
                            })
                            .await;
                        meter.finish();
                        (
                            run,
                            match result {
                                Ok(report) => Fact::Drained(report),
                                Err(e) => Fact::Transfer(e),
                            },
                        )
                    });
                    return Ok(());
                }
            }
            Fact::Drained(report) => {
                // 暂停请求发出后，已入队的块仍可能写完。最终段表比上次采样更完整，
                // 必须用它和终态一起提交，否则下次续传会重复下载这些块。
                t.segments = report.segments;
                let copy = t.clone();
                match task::spawn_blocking(move || target::checkpoint(&copy))
                    .await
                    .map_err(|_| Fault::Worker)?
                {
                    Ok(key) => t.identity = Some(key),
                    Err(_) => error = Some("changed"),
                }
                match report.outcome {
                    Err(TransferError::Interrupted) if stopping => {}
                    Err(e) => transfer = Some(e),
                    Ok(()) => {}
                }
            }
            Fact::Transfer(e) => transfer = Some(e),
            Fact::Failed(code, estimate) => {
                // 仅接收新任务的零进度计划，恢复失败时绝不替换旧断点。
                if let Some(plan) = estimate
                    && t.path.is_none()
                    && plan.downloaded() == 0
                {
                    t.segments = plan;
                }
                error = Some(code);
            }
            Fact::Interrupted => {}
        }
        if let Some(code) = error {
            tracing::error!(name:"target_failed",target:"app.engine.disk",task_id=id,generation=t.generation,reason=code);
        }
        if let Some(e) = transfer
            && error.is_none()
        {
            error = Some(reason(&e));
            match &e {
                TransferError::Write(_) => {
                    tracing::error!(name:"write_failed",target:"app.engine.disk",task_id=id,generation=t.generation,reason=reason(&e))
                }
                TransferError::Restart => {
                    tracing::warn!(name:"restart_required",target:"app.engine.resume",task_id=id,generation=t.generation)
                }
                _ => {
                    let status = e.status_code();
                    tracing::warn!(name:"transfer_failed",target:"app.engine.net",task_id=id,generation=t.generation,reason=reason(&e),status);
                }
            }
            if !stopping && e.transient() && !requires_restart(&t) {
                match self.budgets.entry(id).or_default().delay(
                    &e,
                    t.retries,
                    self.retry_limit,
                    time::Instant::now(),
                    t.state == Downloading,
                ) {
                    Ok(delay) => {
                        t.retries += 1;
                        t.error = error.map(str::to_owned);
                        transition(&mut t, WaitingRetry);
                        tracing::warn!(name:"retry_planned",target:"app.engine.sched",task_id=id,generation=t.generation,attempt=t.retries,delay_ms=delay.as_millis() as u64,reason=reason(&e));
                        return self.commit(t, false);
                    }
                    Err(cause) => {
                        tracing::warn!(name:"retry_stopped",target:"app.engine.sched",task_id=id,generation=t.generation,reason=cause);
                        retry_stop = Some(cause)
                    }
                }
            }
        }
        self.budgets.remove(&id);
        // 将停止策略与最后的传输原因一起交给呈现层，避免重试耗尽掩盖故障。
        t.error = error.map(|code| match retry_stop {
            Some(stop) => format!("{stop}:{code}"),
            None => code.to_owned(),
        });
        transition(
            &mut t,
            if error.is_some() {
                Failed
            } else if stopping {
                Paused
            } else {
                Completed
            },
        );
        self.commit(t, false)?;
        if let Some(generation) = removal {
            return self.remove(id, generation).await;
        }
        Ok(())
    }

    fn inspect_files(&self, scans: &mut JoinSet<Vec<(i64, i64, i64, LocalFile)>>) {
        let rows: Vec<_> = self
            .tasks
            .values()
            .filter(|t| {
                t.path.is_some() && matches!(t.state, Completed | Paused | Failed | Canceled)
            })
            .cloned()
            .collect();
        if !rows.is_empty() {
            scans.spawn_blocking(move || {
                rows.into_iter()
                    .filter_map(|t| {
                        let status = target::inspect(&t);
                        (status != t.local).then_some((t.id, t.generation, t.sequence, status))
                    })
                    .collect()
            });
        }
    }

    async fn drive(&mut self) -> Result<(), Fault> {
        let mut scans = JoinSet::new();
        let mut capacity = JoinSet::new();
        let mut scan = time::interval(Duration::from_secs(3));
        scan.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        let mut tick = time::interval(Duration::from_millis(100));
        tick.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        let mut saved = time::Instant::now();
        let mut last = time::Instant::now();
        let mut closing = false;
        loop {
            if !closing {
                self.schedule()?
            } else if self.active.is_empty() {
                return self.store.clean_exit(now());
            }
            tokio::select! {
                biased;
                _=self.inbox.quit.changed(),if !closing=>{
                    closing=true;
                    for id in self.active.keys().copied().collect::<Vec<_>>(){self.pause(id)?}
                }
                Some(id)=self.inbox.pause.recv(),if !closing=>self.pause(id)?,
                Some(result)=self.workers.join_next(),if !self.workers.is_empty()=>{
                    let (run,fact)=result.map_err(|_|Fault::Worker)?;
                    self.fact(run,fact).await?;
                }
                _=tick.tick()=>{
                    let now=time::Instant::now();
                    self.client.limiter().tick(now-last);
                    last=now;
                    let flush=saved.elapsed()>=Duration::from_secs(2);
                    self.observe(flush)?;
                    if flush{saved=time::Instant::now();}
                }
                _=scan.tick(),if !closing=>{
                    if scans.is_empty(){self.inspect_files(&mut scans);}
                    // 单独限制为一次在途查询，慢盘不能拖住暂停、检查点或本地身份复核。
                    if capacity.is_empty(){
                        let rows:Vec<_>=self.tasks.values().filter(|t|crate::space::included(t)).cloned().collect();
                        if rows.is_empty(){
                            if !self.inbox.space.borrow().is_empty(){self.inbox.space.send_replace(Arc::default());}
                        }else{
                            capacity.spawn_blocking(move ||crate::space::scan(rows));
                        }
                    }
                }
                Some(result)=capacity.join_next(),if !capacity.is_empty()=>{
                    if let Ok(warnings)=result{
                        self.inbox.space.send_replace(Arc::new(warnings));
                    }
                }
                Some(Ok(changes)) = scans.join_next(), if !scans.is_empty() => {
                    for (id, generation, sequence, status) in changes {
                        if let Some(t) = self.tasks.get_mut(&id)
                            && (t.generation, t.sequence) == (generation, sequence)
                        {
                            t.local = status;
                            t.sequence += 1;
                            let _ = self.inbox.events.send(Event::Changed(t.clone()));
                        }
                    }
                }
                Some(cmd)=self.inbox.commands.recv(),if !closing=>self.command(cmd).await?,
            }
        }
    }
}

fn reason(error: &TransferError) -> &'static str {
    match error {
        TransferError::Restart => "restart",
        TransferError::Write(WriteError::NoSpace) => "space",
        TransferError::Write(_) => "disk",
        TransferError::Status(s) => match s.as_u16() {
            401 => "auth",
            403 => "forbidden",
            429 => "throttled",
            500..=599 => "server",
            404 | 410 => "missing",
            407 => "proxy",
            _ => "http",
        },
        TransferError::Timeout => "timeout",
        TransferError::Throttled(_) => "throttled",
        TransferError::TooManyRedirects | TransferError::InvalidUrl => "redirect",
        TransferError::Gaps(_) | TransferError::Incomplete => "incomplete",
        TransferError::InvalidResponse => "response",
        TransferError::Network(e) if e.is_connect() => "connect",
        _ => "network",
    }
}

async fn prepare(
    client: Arc<HttpClient>,
    mut t: TaskRecord,
    stop: oneshot::Receiver<()>,
    limit: u8,
) -> Fact {
    let (response, disposition, tail) = tokio::select! {
        biased;
        _=stop=>return Fact::Interrupted,
        result=client.prepare(&mut t,limit)=>match result{Ok(response)=>response,Err(e)=>return Fact::Transfer(e)},
    };
    let estimate = t.path.is_none().then(|| t.segments.clone());
    match task::spawn_blocking(move || {
        let file = if t.path.is_some() {
            target::reopen(&t)
        } else {
            target::reserve(&mut t, &disposition, &tail)
        };
        file.map(|file| {
            target::begin_write(&mut t);
            (t, file)
        })
    })
    .await
    {
        Ok(Ok((task, file))) => Fact::Ready(Box::new((task, file, response))),
        Ok(Err(TargetError::Changed)) => Fact::Failed("changed", estimate),
        Ok(Err(TargetError::NoSpace)) => Fact::Failed("space", estimate),
        Ok(Err(TargetError::Io(e))) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            Fact::Failed("permission", estimate)
        }
        Ok(Err(TargetError::Io(e))) if e.kind() == std::io::ErrorKind::StorageFull => {
            Fact::Failed("space", estimate)
        }
        _ => Fact::Failed("disk", estimate),
    }
}

#[cfg(test)]
mod tests;
