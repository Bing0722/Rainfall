//! A single consumer survives the last window. Native handlers only enqueue intent.
use super::*;
use tokio::sync::mpsc as queue;

pub enum Action {
    Refresh,
    Show,
    Exit,
    Update(Update),
}

#[derive(Default)]
struct Snapshot {
    rows: HashMap<i64, Row>,
    written: i64,
    just_completed: Option<Row>,
    removed: std::collections::HashSet<i64>,
    loaded: bool,
    fault: Option<Fault>,
}
impl Snapshot {
    fn apply(&mut self, event: &Update) -> bool {
        match event {
            Update::Removed(id) => {
                self.rows.remove(id);
                self.removed.insert(*id);
            }
            Update::Loaded(rows) => {
                self.rows = rows.iter().map(|r| (r.id(), r.clone())).collect();
                self.loaded = true;
                self.fault = None;
            }
            Update::Changed { row, .. } => {
                if self.removed.contains(&row.id()) {
                    return false;
                }
                if self
                    .rows
                    .get(&row.id())
                    .is_some_and(|r| r.revision() >= row.revision())
                {
                    return false;
                }
                if let Some(previous) = self.rows.insert(row.id(), row.clone())
                    && previous.revision().0 == row.revision().0
                {
                    // 只在调度器提交完成的边沿触发，重建视图和文件复查都不能重放。
                    if previous.state() != Completed && row.state() == Completed {
                        self.just_completed = Some(row.clone());
                    }
                    let delta = (row.downloaded() - previous.downloaded()).max(0);
                    self.written = self.written.saturating_add(delta);
                }
            }
            Update::Speeds(updates) => {
                let mut changed = false;
                for &(id, generation, speed) in updates {
                    if let Some(row) = self.rows.get_mut(&id)
                        && row.revision().0 == generation
                        && row.state() == Downloading
                        && row.speed() != speed
                    {
                        *row = row.with_speed(speed);
                        changed = true;
                    }
                }
                return changed;
            }
            Update::Error(f) => self.fault = Some(*f),
        }
        true
    }
    fn has_work(&self) -> bool {
        self.rows.values().any(|r| {
            matches!(
                r.state(),
                Queued | Probing | Downloading | Pausing | WaitingRetry | Verifying
            )
        })
    }
    fn snapshot(&self) -> Vec<Update> {
        let mut result = Vec::new();
        if self.loaded {
            result.push(Update::Loaded(self.rows.values().cloned().collect()))
        }
        if let Some(e) = self.fault {
            result.push(Update::Error(e))
        }
        result
    }
}

pub struct Desktop {
    feed: Feed,
    closed: bool,
    snapshot: Snapshot,
    commands: queue::UnboundedReceiver<Action>,
    #[cfg(windows)]
    tray: Option<native::Tray>,
}

impl Desktop {
    pub fn new(feed: Feed, labels: [&str; 3], color: [u8; 3]) -> Self {
        let (tx, commands) = queue::unbounded_channel();
        #[cfg(windows)]
        let tray = native::Tray::new(tx, labels, color);
        #[cfg(not(windows))]
        let _ = (tx, labels, color);
        Self {
            feed,
            closed: false,
            snapshot: Snapshot::default(),
            commands,
            #[cfg(windows)]
            tray,
        }
    }
    /// Cumulative confirmed bytes for this session. Loading, restarting and
    /// removing tasks must never add old offsets or retract recorded traffic.
    pub fn written_bytes(&self) -> i64 {
        self.snapshot.written
    }

    /// 主事件循环在接收每次更新后消费一次，与窗口和界面冻结状态无关。
    pub fn take_completion(&mut self) -> Option<(Row, bool)> {
        self.snapshot
            .just_completed
            .take()
            .map(|row| (row, !self.snapshot.has_work()))
    }

    pub fn has_tray(&self) -> bool {
        #[cfg(windows)]
        {
            self.tray.is_some()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
    #[cfg(feature = "desktop-test")]
    pub fn simulate_restore_menu(&self) {
        #[cfg(windows)]
        (self.tray.as_ref().expect("tray unavailable").restore)();
        #[cfg(not(windows))]
        panic!("requires Windows tray");
    }
    pub fn snapshot(&self) -> Vec<Update> {
        self.snapshot.snapshot()
    }
    pub async fn next_action(&mut self, timer: impl std::future::Future<Output = ()>) -> Action {
        tokio::pin!(timer);
        let activation = self.feed.activation.clone();
        loop {
            tokio::select! {
                _ = activation.notified() => return Action::Show,
                Some(cmd)=self.commands.recv(),if self.has_tray()=>return cmd,
                event=self.feed.receive(),if !self.closed=>{
                    let update = match event {
                        Some(update) => update,
                        None => {
                            self.closed = true;
                            // Startup errors are terminal. EOF carries no additional diagnosis.
                            if !self.snapshot.loaded && self.snapshot.fault.is_some() {
                                continue;
                            }
                            Update::Error(Fault::Worker)
                        }
                    };
                    if self.snapshot.apply(&update){
                        #[cfg(windows)]
                        if let Some(tray)=&mut self.tray{tray.refresh(&self.snapshot)}
                        return Action::Update(update)
                    }
                },
                _=&mut timer=>{
                    #[cfg(windows)]
                    if let Some(tray)=&mut self.tray{tray.refresh(&self.snapshot)}
                    let decayed = self.feed.decay_stalled(self.snapshot.rows.values(), Instant::now());
                    if !decayed.is_empty() {
                        let update = Update::Speeds(decayed);
                        if self.snapshot.apply(&update) {
                            return Action::Update(update);
                        }
                    }
                    return Action::Refresh
                },
            }
        }
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
        menu::{Menu, MenuEvent, MenuItem},
    };

    const TRAY_SIZE: u32 = 64;
    const IDLE_PROGRESS_SENTINEL: u8 = u8::MAX;

    fn icon(progress: Option<f64>) -> Option<Icon> {
        let pixels = crate::brand::render_tray_icon_rgba(TRAY_SIZE, progress);
        Icon::from_rgba(pixels, TRAY_SIZE, TRAY_SIZE).ok()
    }
    pub(super) struct Tray {
        #[cfg(feature = "desktop-test")]
        pub(super) restore: Box<dyn Fn()>,
        icon: TrayIcon,
        last: Instant,
        progress: Option<u8>,
    }
    impl Tray {
        pub fn new(
            tx: queue::UnboundedSender<Action>,
            [title, show, exit]: [&str; 3],
            _color: [u8; 3],
        ) -> Option<Self> {
            let menu = Menu::new();
            let show = MenuItem::new(show, true, None);
            let exit = MenuItem::new(exit, true, None);
            menu.append_items(&[&show, &exit]).ok()?;
            let icon = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_icon(icon(None)?)
                .with_tooltip(title)
                .build()
                .ok()?;
            let (show, exit) = (show.id().clone(), exit.id().clone());
            let click = tx.clone();
            #[cfg(feature = "desktop-test")]
            let restore_id = show.clone();
            let handler = std::sync::Arc::new(move |event: MenuEvent| {
                if event.id == show {
                    let _ = tx.send(Action::Show);
                }
                if event.id == exit {
                    let _ = tx.send(Action::Exit);
                }
            });
            MenuEvent::set_event_handler(Some(handler.clone()));
            TrayIconEvent::set_event_handler(Some(move |event| {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    let _ = click.send(Action::Show);
                }
            }));
            Some(Self {
                #[cfg(feature = "desktop-test")]
                restore: Box::new(move || {
                    handler(MenuEvent {
                        id: restore_id.clone(),
                    })
                }),
                icon,
                last: Instant::now(),
                progress: Some(IDLE_PROGRESS_SENTINEL),
            })
        }
        pub fn refresh(&mut self, snapshot: &Snapshot) {
            if self.last.elapsed() < Duration::from_secs(1) {
                return;
            }
            self.last = Instant::now();
            let (mut done, mut size) = (0_i128, 0_i128);
            for row in snapshot.rows.values().filter(|r| r.state() == Downloading) {
                if let Some(total) = row.total() {
                    done += i128::from(row.downloaded());
                    size += i128::from(total);
                }
            }
            let (progress, key) = if size <= 0 {
                (None, IDLE_PROGRESS_SENTINEL)
            } else {
                let ratio = (done as f64 / size as f64).clamp(0.0, 1.0);
                (Some(ratio), (ratio * 100.).round().clamp(0.0, 100.0) as u8)
            };
            if self.progress == Some(key) {
                return;
            }
            self.progress = Some(key);
            if let Some(image) = icon(progress) {
                let _ = self.icon.set_icon(Some(image));
            }
        }
    }
}

#[test]
fn completion_only_fires_on_transition() {
    let mut snapshot = Snapshot::default();
    let make = |id, state, sequence| {
        let mut t = TaskRecord::queued(id, 0, String::new(), String::new(), String::new());
        t.state = state;
        t.sequence = sequence;
        Row {
            record: t.into(),
            speed: 0,
        }
    };
    snapshot.apply(&Update::Loaded(vec![
        make(1, Completed, 1),
        make(2, Downloading, 1),
        make(3, WaitingRetry, 1),
    ]));
    assert!(snapshot.just_completed.is_none());
    let change = |sequence| Update::Changed {
        row: make(2, Completed, sequence),
        created: false,
    };
    assert!(snapshot.apply(&change(2)));
    assert_eq!(snapshot.just_completed.take().unwrap().id(), 2);
    assert!(snapshot.has_work());
    snapshot.apply(&Update::Removed(3));
    assert!(!snapshot.has_work());
    assert!(snapshot.apply(&change(3)));
    assert!(snapshot.just_completed.is_none());
    assert!(!snapshot.apply(&change(2)));
}

#[test]
fn restored_window_gets_latest_generation_before_deltas() {
    let mut snapshot = Snapshot::default();
    let change = |generation, sequence, bytes| {
        let mut t = TaskRecord::queued(1, 0, String::new(), String::new(), String::new());
        t.generation = generation;
        t.sequence = sequence;
        t.segments.acknowledge(0, bytes).unwrap();
        Update::Changed {
            row: Row {
                record: t.into(),
                speed: 0,
            },
            created: false,
        }
    };
    snapshot.apply(&Update::Loaded(vec![]));
    assert!(snapshot.apply(&change(2, 2, 45)));
    assert!(!snapshot.apply(&change(1, 9, 77)));
    assert!(!snapshot.apply(&change(2, 1, 23)));
    let initial = snapshot.snapshot();
    assert!(snapshot.apply(&change(2, 3, 85)));
    assert!(matches!(&initial[..],[Update::Loaded(rows)] if rows[0].downloaded()==45));
    assert!(matches!(&snapshot.snapshot()[..],[Update::Loaded(rows)] if rows[0].downloaded()==85));
    assert_eq!(snapshot.written, 40);
    assert!(snapshot.apply(&change(3, 1, 85)));
    assert!(snapshot.apply(&change(3, 2, 92)));
    snapshot.apply(&Update::Removed(1));
    assert_eq!(snapshot.written, 47);
    assert!(!snapshot.apply(&change(4, 1, 100)));
    assert!(snapshot.rows.is_empty());
}

/// Synthetic display events only. There is no scheduler or repository behind this controller.
#[cfg(feature = "desktop-test")]
pub fn fixture() -> (Controller, Feed) {
    let (handle, _, _) = scheduler::channels();
    let (tx, events) = queue::unbounded_channel();
    std::thread::spawn(move || {
        let mut rows: Vec<_> = (1..=1020)
            .map(|id| {
                let mut t = TaskRecord::queued(
                    id,
                    id,
                    String::new(),
                    String::new(),
                    format!("Rainfall-{id:04}.bin"),
                );
                t.state = if id <= 20 { Downloading } else { Completed };
                t.segments = rainfall_engine::SegmentPlanner::default()
                    .plan(Some(1_000_000_000), false, false)
                    .unwrap();
                if id > 20 {
                    t.segments.acknowledge(0, 1_000_000_000).unwrap()
                }
                t
            })
            .collect();
        if tx.send(Event::Loaded(rows.clone())).is_err() {
            return;
        }
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if tx.is_closed() {
                return;
            }
            for t in &mut rows[..20] {
                t.sequence += 1;
                t.segments
                    .acknowledge(0, (t.sequence * 2500).min(1_000_000_000))
                    .unwrap();
                if tx.send(Event::Changed(t.clone())).is_err() {
                    return;
                }
            }
        }
    });
    let settings = crate::settings::Settings::open(None).0;
    let updates_dir = std::env::temp_dir().join("Rainfall-fixture-updates");
    (
        Controller {
            handle,
            releases: crate::releases::Releases::channel(settings.clone(), updates_dir).0,
            pending_install: std::sync::Arc::default(),
            downloads: String::new(),
            settings,
            portable: false,
        },
        Feed {
            activation: Default::default(),
            events,
            samples: HashMap::new(),
        },
    )
}

#[tokio::test]
async fn channel_close_preserves_startup_error_only() {
    for error in [
        Some(Fault::Busy),
        Some(Fault::Migration),
        Some(Fault::Newer),
        Some(Fault::Storage),
        None,
    ] {
        let (tx, events) = queue::unbounded_channel();
        let mut desktop = Desktop {
            feed: Feed {
                activation: Default::default(),
                events,
                samples: HashMap::new(),
            },
            closed: false,
            snapshot: Snapshot::default(),
            commands: queue::unbounded_channel().1,
            #[cfg(windows)]
            tray: None,
        };
        if let Some(fault) = error {
            tx.send(Event::Error(fault)).unwrap();
            assert!(
                matches!(desktop.next_action(std::future::pending()).await,Action::Update(Update::Error(e)) if e==fault)
            );
        }
        drop(tx);
        let action = desktop
            .next_action(tokio::time::sleep(Duration::from_millis(10)))
            .await;
        if error.is_some() {
            assert!(matches!(action, Action::Refresh));
        } else {
            assert!(matches!(
                action,
                Action::Update(Update::Error(Fault::Worker))
            ));
        }
        assert!(desktop.closed);
        assert!(
            matches!(desktop.snapshot().as_slice(),[Update::Error(e)] if *e==error.unwrap_or(Fault::Worker))
        );
    }
}
