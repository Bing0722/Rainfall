use super::{Row, TaskState, Update, t};
use std::collections::BTreeMap;

/// Stable domain IDs decouple selection and updates from virtual row coordinates.
#[derive(Default)]
pub struct TaskList {
    rows: BTreeMap<i64, Row>,
    visible: Vec<i64>,
    removed: std::collections::HashSet<i64>,
    pub(super) query: String,
}

impl TaskList {
    pub fn row(&self, index: usize) -> Option<&Row> {
        self.rows.get(self.visible.get(index)?)
    }
    pub(super) fn by_id(&self, id: i64) -> Option<&Row> {
        self.rows.get(&id)
    }
    pub fn position(&self, id: i64) -> Option<usize> {
        self.visible.iter().position(|&key| key == id)
    }
    pub fn status(&self, index: usize) -> Option<&'static str> {
        self.row(index).map(|row| t::state(row.state()))
    }
    pub(super) fn count(&self) -> usize {
        self.visible.len()
    }
    pub fn filter(&mut self, query: String) {
        self.query = query.trim().to_lowercase();
        self.rebuild();
    }
    fn rebuild(&mut self) {
        self.visible = self
            .rows
            .values()
            .filter(|r| self.query.is_empty() || r.name().to_lowercase().contains(&self.query))
            .map(Row::id)
            .collect();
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
            Update::Loaded(rows) => self.rows = rows.into_iter().map(|r| (r.id(), r)).collect(),
            Update::Removed(id) => {
                self.rows.remove(&id);
                self.removed.insert(id);
            }
            Update::Changed { row, .. } => {
                if self.removed.contains(&row.id()) {
                    return;
                }
                let old = self.rows.get(&row.id());
                if old.is_some_and(|r| r.revision() >= row.revision()) {
                    return;
                }
                let reorder =
                    old.is_none_or(|r| r.state() != row.state() || r.name() != row.name());
                self.rows.insert(row.id(), row);
                if !reorder {
                    return;
                }
            }
            Update::Error(_) => return,
        }
        self.rebuild();
    }

    pub(super) fn summary(&self) -> (usize, usize, i64) {
        self.rows
            .values()
            .fold((0, 0, 0), |(active, waiting, speed), row| {
                (
                    active
                        + usize::from(matches!(
                            row.state(),
                            TaskState::Probing | TaskState::Downloading
                        )),
                    waiting + usize::from(row.state() == TaskState::Queued),
                    speed.saturating_add(row.speed()),
                )
            })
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
        let seconds = (total - row.downloaded()) / row.speed();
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

#[test]
fn large_byte_counts() {
    assert_eq!(bytes(50_000_000_001), "50.0 GB");
    assert_eq!(rate(0), "0 B/s");
}
