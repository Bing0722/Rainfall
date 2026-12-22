use super::{Row, TaskState, Update, t};
use rainfall_app::LocalFile;
use std::collections::{BTreeMap, HashSet};

/// Status filter categories presented as segmented pills in the action subbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusFilter {
    #[default]
    All,
    Active,
    Waiting,
    Completed,
    Abnormal,
}

impl StatusFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Active,
        Self::Waiting,
        Self::Completed,
        Self::Abnormal,
    ];

    pub fn from_index(ix: usize) -> Self {
        Self::ALL.get(ix).copied().unwrap_or(Self::All)
    }

    pub fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Active => 1,
            Self::Waiting => 2,
            Self::Completed => 3,
            Self::Abnormal => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => t::FILTER_ALL,
            Self::Active => t::ACTIVE,
            Self::Waiting => t::QUEUED,
            Self::Completed => t::COMPLETED_LABEL,
            Self::Abnormal => t::ABNORMAL_LABEL,
        }
    }

    pub fn matches(self, row: &Row) -> bool {
        let abnormal = matches!(row.state(), TaskState::Failed | TaskState::Canceled)
            || row.local() != LocalFile::Normal
            || row.error().is_some();
        match self {
            Self::All => true,
            Self::Active => matches!(
                row.state(),
                TaskState::Probing
                    | TaskState::Downloading
                    | TaskState::Verifying
                    | TaskState::Pausing
            ),
            Self::Waiting => {
                !abnormal
                    && matches!(
                        row.state(),
                        TaskState::Queued | TaskState::Paused | TaskState::WaitingRetry
                    )
            }
            Self::Completed => row.state() == TaskState::Completed,
            Self::Abnormal => abnormal,
        }
    }
}

/// Aggregated queue facts driving the dual-card Hero Band, filter badges, and footer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct QueueSummary {
    pub counts: [usize; 5],
    pub active_transfers: usize,
    pub queued: usize,
    pub total_speed: i64,
    pub downloaded_bytes: i64,
    pub known_total_bytes: i64,
    pub completed_bytes: i64,
    pub active_bytes: i64,
    pub pending_bytes: i64,
    pub failed_bytes: i64,
    pub unknown_tasks: usize,
}

/// 按创建时间汇总任务库快照。状态分母不包括仍在等待、重试或已取消的任务。
#[derive(Default)]
pub(super) struct Outcomes {
    pub total: usize,
    pub completed: usize,
    pub failed: usize,
    pub bytes: i64,
}
impl Outcomes {
    fn add(&mut self, state: TaskState, bytes: i64) {
        self.total += 1;
        match state {
            TaskState::Completed => {
                self.completed += 1;
                self.bytes = self.bytes.saturating_add(bytes);
            }
            TaskState::Failed => self.failed += 1,
            _ => {}
        }
    }
    pub fn success(&self) -> Option<f64> {
        let attempts = self.completed + self.failed;
        (attempts > 0).then(|| self.completed as f64 * 100. / attempts as f64)
    }
}

fn history_matches(index: usize, completed: i64, local: LocalFile, now: i64) -> bool {
    match index {
        1..=3 => completed >= period_start(index, now),
        4 => completed < period_start(3, now),
        5 => local == LocalFile::Missing,
        _ => true,
    }
}
pub(super) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub(super) fn period_start(index: usize, now: i64) -> i64 {
    match index {
        1 => now - 86_400_000,
        2 => now - 7 * 86_400_000,
        3 => now - 30 * 86_400_000,
        _ => i64::MIN,
    }
}

/// Stable domain IDs decouple selection and updates from virtual row coordinates.
#[derive(Default)]
pub struct TaskList {
    rows: BTreeMap<i64, Row>,
    // 同一链接允许有多条记录，删除其中一条不能让其他记录失去匹配。
    keys: BTreeMap<i64, String>,
    visible: Vec<i64>,
    pub(super) marked: HashSet<i64>,
    removed: HashSet<i64>,
    pub(super) query: String,
    status_filter: StatusFilter,
    pub(super) history_filter: usize,
    freeze_sort: bool,
    dirty_order: bool,
}

impl TaskList {
    /// 按当前可见顺序补齐鼠标越过的行。任一端已被移除或过滤时放弃这段手势。
    pub(super) fn mark_span(&mut self, from: i64, to: i64) -> bool {
        let (Some(a), Some(b)) = (self.position(from), self.position(to)) else {
            return false;
        };
        self.marked.extend(&self.visible[a.min(b)..=a.max(b)]);
        true
    }

    pub(super) fn mark_all(&mut self, checked: bool) {
        self.marked.clear();
        if checked {
            self.marked.extend(self.visible.iter().copied());
        }
    }
    pub(super) fn marked_rows(&self) -> impl Iterator<Item = &Row> {
        self.visible_rows()
            .filter(|r| self.marked.contains(&r.id()) && self.matches(r))
    }
    pub fn row(&self, index: usize) -> Option<&Row> {
        self.rows.get(self.visible.get(index)?)
    }
    pub(super) fn by_id(&self, id: i64) -> Option<&Row> {
        self.rows.get(&id)
    }
    pub(super) fn contains_url(&self, url: &str) -> bool {
        let key = rainfall_app::download_key(url);
        self.keys.values().any(|k| k == &key)
    }
    pub(super) fn visible_rows(&self) -> impl Iterator<Item = &Row> {
        self.visible.iter().filter_map(|id| self.rows.get(id))
    }
    pub fn position(&self, id: i64) -> Option<usize> {
        self.visible.iter().position(|&key| key == id)
    }
    pub fn status(&self, index: usize) -> Option<&'static str> {
        self.row(index).map(t::status)
    }
    pub(super) fn count(&self) -> usize {
        self.visible.len()
    }
    pub(super) fn total_count(&self) -> usize {
        self.rows.len()
    }
    pub(super) fn status_filter(&self) -> StatusFilter {
        self.status_filter
    }
    pub(super) fn set_history_filter(&mut self, index: usize) {
        self.history_filter = index;
        self.rebuild()
    }
    pub(super) fn set_status_filter(&mut self, filter: StatusFilter) {
        if self.status_filter != filter {
            self.history_filter = 0;
            self.status_filter = filter;
            self.rebuild();
        }
    }
    pub(super) fn set_freeze_sort(&mut self, frozen: bool) -> bool {
        self.freeze_sort = frozen;
        if !frozen && self.dirty_order {
            self.rebuild();
            return true;
        }
        false
    }
    pub fn filter(&mut self, query: String) {
        self.query = query.trim().to_lowercase();
        self.rebuild();
    }
    fn matches(&self, row: &Row) -> bool {
        self.status_filter.matches(row)
            && (self.status_filter != StatusFilter::Completed
                || history_matches(
                    self.history_filter,
                    row.completed_at().unwrap_or_default(),
                    row.local(),
                    now_ms(),
                ))
            && (self.query.is_empty() || row.name().to_lowercase().contains(&self.query))
    }
    fn rebuild(&mut self) {
        self.dirty_order = false;
        self.visible = self
            .rows
            .values()
            .filter(|r| self.matches(r))
            .map(Row::id)
            .collect();
        // 过滤后的隐藏行不能在稍后切回时悄悄参与批量操作。
        if !self.marked.is_empty() {
            self.marked = self
                .visible
                .iter()
                .copied()
                .filter(|id| self.marked.contains(id))
                .collect();
        }
        if self.status_filter == StatusFilter::Completed {
            self.visible
                .sort_by_key(|id| std::cmp::Reverse((self.rows[id].completed_at(), *id)));
            return;
        }
        self.visible.sort_by_key(|id| {
            use TaskState::*;
            let order = match self.rows[id].state() {
                Downloading => 0,
                Probing => 1,
                Pausing => 2,
                WaitingRetry => 3,
                Queued => 4,
                Paused => 5,
                Verifying => 6,
                Failed => 7,
                Completed => 8,
                Canceled => 9,
            };
            (order, std::cmp::Reverse(*id))
        });
    }

    pub fn apply(&mut self, event: Update) {
        match event {
            Update::Loaded(rows) => {
                self.keys = rows
                    .iter()
                    .map(|r| (r.id(), rainfall_app::download_key(r.url())))
                    .collect();
                self.rows = rows.into_iter().map(|r| (r.id(), r)).collect();
            }
            Update::Removed(id) => {
                self.keys.remove(&id);
                self.rows.remove(&id);
                self.removed.insert(id);
            }
            Update::Changed { row, created } => {
                if self.removed.contains(&row.id()) {
                    return;
                }
                let old = self.rows.get(&row.id());
                if old.is_some_and(|r| r.revision() >= row.revision()) {
                    return;
                }
                if old.is_none_or(|r| r.url() != row.url()) {
                    self.keys
                        .insert(row.id(), rainfall_app::download_key(row.url()));
                }
                let reorder = created
                    || old.is_none_or(|r| {
                        r.state() != row.state()
                            || r.name() != row.name()
                            || r.local() != row.local()
                    });
                let existed_visible = !created && self.position(row.id()).is_some();
                if !self.matches(&row) {
                    self.marked.remove(&row.id());
                }
                self.rows.insert(row.id(), row);
                if !reorder {
                    return;
                }
                if self.freeze_sort && existed_visible {
                    self.dirty_order = true;
                    return;
                }
            }
            Update::Speeds(updates) => {
                for (id, generation, speed) in updates {
                    if let Some(row) = self.rows.get_mut(&id)
                        && row.revision().0 == generation
                        && row.state() == TaskState::Downloading
                    {
                        *row = row.with_speed(speed);
                    }
                }
                return;
            }
            Update::Error(_) => return,
        }
        self.rebuild();
    }

    pub(super) fn outcomes(&self, period: usize) -> Outcomes {
        let start = period_start(period, now_ms());
        let mut summary = Outcomes::default();
        for row in self.rows.values().filter(|row| row.created_at() >= start) {
            summary.add(row.state(), row.downloaded());
        }
        summary
    }
    pub(super) fn queue_summary(&self) -> QueueSummary {
        let mut s = QueueSummary::default();
        for row in self.rows.values() {
            for (ix, filter) in StatusFilter::ALL.into_iter().enumerate() {
                if filter.matches(row) {
                    s.counts[ix] += 1;
                }
            }
            if matches!(row.state(), TaskState::Probing | TaskState::Downloading) {
                s.active_transfers += 1;
            }
            if row.state() == TaskState::Queued {
                s.queued += 1;
            }
            s.total_speed = s.total_speed.saturating_add(row.speed());

            let done = row.downloaded().max(0);
            s.downloaded_bytes = s.downloaded_bytes.saturating_add(done);
            let abnormal = StatusFilter::Abnormal.matches(row);
            if abnormal {
                s.failed_bytes = s.failed_bytes.saturating_add(done);
            } else if row.state() == TaskState::Completed {
                s.completed_bytes = s.completed_bytes.saturating_add(done);
            } else {
                s.active_bytes = s.active_bytes.saturating_add(done);
            }

            match row.total() {
                Some(total) if total >= 0 => {
                    s.known_total_bytes = s.known_total_bytes.saturating_add(total);
                    if row.state() != TaskState::Completed && row.state() != TaskState::Canceled {
                        s.pending_bytes = s.pending_bytes.saturating_add((total - done).max(0));
                    }
                }
                _ => {
                    if row.state() != TaskState::Completed && row.state() != TaskState::Canceled {
                        s.unknown_tasks += 1;
                    }
                }
            }
        }
        s
    }

    pub(super) fn top_transfers(&self, limit: usize) -> Vec<Row> {
        let mut items: Vec<Row> = self
            .rows
            .values()
            .filter(|r| r.downloaded() > 0)
            .cloned()
            .collect();
        items.sort_by_key(|r| (std::cmp::Reverse(r.downloaded()), std::cmp::Reverse(r.id())));
        items.truncate(limit);
        items
    }

    pub(super) fn active_segment_count(&self) -> usize {
        self.rows
            .values()
            .filter(|r| r.state() == TaskState::Downloading)
            .map(|r| {
                r.segments()
                    .iter()
                    .filter(|s| s.end.is_none_or(|end| s.committed_offset < end))
                    .count()
                    .max(1)
            })
            .sum()
    }
}

pub(super) fn bytes(n: i64) -> String {
    for (unit, scale) in [
        ("TB", 1_000_000_000_000i64),
        ("GB", 1_000_000_000),
        ("MB", 1_000_000),
        ("KB", 1_000),
    ] {
        if n >= scale {
            return format!("{:.1} {unit}", n as f64 / scale as f64);
        }
    }
    format!("{n} B")
}
pub(super) fn rate(n: i64) -> String {
    format!("{}/s", bytes(n))
}
pub(super) fn eta(row: &Row) -> String {
    if let Some(total) = row.total()
        && row.speed() > 0
    {
        let seconds = (total - row.downloaded()).max(0) / row.speed();
        if seconds >= 3600 {
            return format!(
                "{}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            );
        }
        return format!("{}:{:02}", seconds / 60, seconds % 60);
    }
    t::UNKNOWN.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_adds_visible_ids_in_both_directions_without_toggling() {
        let mut list = TaskList {
            visible: vec![91, 4, 22, 7, 8],
            marked: HashSet::from([8]),
            ..Default::default()
        };
        assert!(list.mark_span(22, 22));
        assert!(list.mark_span(22, 91));
        assert!(list.mark_span(91, 4));
        assert_eq!(list.marked, HashSet::from([91, 4, 22, 8]));
        assert!(!list.mark_span(99, 7));
        assert!(!list.mark_span(7, 99));
        assert!(!list.marked.contains(&7));
    }

    #[test]
    fn select_all_uses_visible_ids_and_can_be_cleared() {
        let mut list = super::TaskList {
            visible: vec![91, 4, 22],
            ..Default::default()
        };
        list.mark_all(true);
        assert_eq!(list.marked.len(), 3);
        assert!(list.marked.contains(&91));
        list.mark_all(false);
        assert!(list.marked.is_empty());
    }
    #[test]
    fn outcomes_exclude_pending_and_count_empty_files() {
        let mut data = super::Outcomes::default();
        use super::TaskState::*;
        data.add(WaitingRetry, 123);
        assert_eq!(data.success(), None);
        data.add(Completed, 0);
        data.add(Failed, 500);
        assert_eq!(data.success(), Some(50.));
        assert_eq!(data.bytes, 0);
        data.add(Completed, i64::MAX);
        data.add(Completed, 123);
        assert_eq!(data.bytes, i64::MAX);
        assert_eq!(super::period_start(2, 7 * 86_400_000), 0);
    }
    #[test]
    fn history_boundaries_do_not_overlap() {
        use super::{LocalFile::*, history_matches};
        let now = 31 * 86_400_000;
        assert!(history_matches(3, 86_400_000, Normal, now));
        assert!(!history_matches(4, 86_400_000, Normal, now));
        assert!(history_matches(4, 86_399_999, Normal, now));
        assert!(!history_matches(5, 0, Unavailable, now));
        assert!(history_matches(5, 0, Missing, now));
    }
    #[test]
    fn large_byte_counts() {
        assert_eq!(bytes(50_000_000_001), "50.0 GB");
        assert_eq!(rate(0), "0 B/s");
    }

    #[test]
    fn status_filter_round_trips_indices() {
        for (ix, f) in StatusFilter::ALL.into_iter().enumerate() {
            assert_eq!(StatusFilter::from_index(ix), f);
            assert_eq!(f.index(), ix);
        }
        assert_eq!(StatusFilter::from_index(99), StatusFilter::All);
    }
}
