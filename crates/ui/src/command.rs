//! Centralized command availability matrix shared by toolbar, shortcuts,
//! context menus, overflow menus, inspector drawer, and system tray.

use super::{Row, TaskList, TaskState, copy as t};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowCommand {
    Pause,
    Resume,
    Retry,
    Open,
    Reveal,
    CopyUrl,
    Details,
    Remove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RowAvailability {
    pub pause: bool,
    pub resume: bool,
    pub retry: bool,
    pub open: bool,
    pub reveal: bool,
    pub copy_url: bool,
    pub details: bool,
    pub remove: bool,
    pub delete_file: bool,
    pub set_route: bool,
    pub configure: bool,
    pub resume_label: &'static str,
}

impl RowAvailability {
    pub fn evaluate(ready: bool, row: Option<&Row>) -> Self {
        let Some(row) = row.filter(|_| ready) else {
            return Self {
                pause: false,
                resume: false,
                retry: false,
                open: false,
                reveal: false,
                copy_url: false,
                details: false,
                remove: false,
                delete_file: false,
                configure: false,
                set_route: false,
                resume_label: t::RESUME,
            };
        };
        let resume = row.can_resume();
        let resume_label = if resume && row.needs_restart() {
            t::RESTART
        } else {
            t::RESUME
        };
        Self {
            pause: row.can_pause(),
            resume,
            retry: row.can_retry_now(),
            open: row.can_open(),
            // 即使文件尚未落盘或已被移走，只要保存目录非空仍允许打开所在文件夹。
            reveal: row.target().is_some() || !row.path().is_empty(),
            copy_url: !row.url().is_empty(),
            details: true,
            remove: row.can_remove(),
            delete_file: row.can_delete_file(),
            // 仅在尚未传输或已停驻状态允许切换单任务路线覆盖（与 scheduler 裁决一致）。
            configure: row.state() != TaskState::Completed,
            set_route: matches!(
                row.state(),
                TaskState::Queued | TaskState::Paused | TaskState::Failed
            ),
            resume_label,
        }
    }

    pub fn enabled(self, cmd: RowCommand) -> bool {
        match cmd {
            RowCommand::Pause => self.pause,
            RowCommand::Resume => self.resume,
            RowCommand::Retry => self.retry,
            RowCommand::Open => self.open,
            RowCommand::Reveal => self.reveal,
            RowCommand::CopyUrl => self.copy_url,
            RowCommand::Details => self.details,
            RowCommand::Remove => self.remove,
        }
    }
}

/// Batch command availability evaluated strictly over currently visible rows
/// so hidden filtered-out rows are never mutated (`docs/05` §3.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ListAvailability {
    pub pause_all: bool,
    pub resume_all: bool,
    pub clear_completed: bool,
    pub pausable_count: usize,
    pub resumable_count: usize,
    pub completed_count: usize,
}

impl ListAvailability {
    pub fn evaluate(ready: bool, list: &TaskList) -> Self {
        if !ready {
            return Self::default();
        }
        let mut out = Self::default();
        for row in list.visible_rows() {
            if row.can_pause() {
                out.pausable_count += 1;
            }
            if row.state() == TaskState::Paused && !row.needs_restart() {
                out.resumable_count += 1;
            }
            if row.state() == TaskState::Completed && row.can_remove() {
                out.completed_count += 1;
            }
        }
        out.pause_all = out.pausable_count > 0;
        out.resume_all = out.resumable_count > 0;
        out.clear_completed = out.completed_count > 0;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unready_shell_disables_all_row_and_batch_commands() {
        let row_av = RowAvailability::evaluate(false, None);
        assert!(!row_av.pause && !row_av.resume && !row_av.remove && !row_av.details);
        let list = TaskList::default();
        let list_av = ListAvailability::evaluate(false, &list);
        assert!(!list_av.pause_all && !list_av.resume_all && !list_av.clear_completed);
    }
}
