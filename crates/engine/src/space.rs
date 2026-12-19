//! 全队列容量估算。只读磁盘，不能据此移动断点、修改状态或替代实际写入检查。
use crate::{scheduler::requires_restart, target};
use rainfall_domain::{TaskRecord, TaskState::*};
use std::{collections::BTreeMap, io, path::Path};

const UNKNOWN_RESERVE: i64 = 512 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub directory: String,
    pub available: Option<i64>,
    pub required: i64,
    pub unknown: usize,
}

impl Warning {
    fn include(&mut self, bytes: Option<i64>) {
        if let Some(n) = bytes {
            self.required = self.required.saturating_add(n)
        } else {
            self.unknown += 1
        }
    }
    fn at_risk(&self) -> bool {
        self.available.is_none_or(|free| {
            target::insufficient(free, self.required)
                || (self.unknown > 0 && free < UNKNOWN_RESERVE)
        })
    }
}

/// 未创建的分类目录沿父级查找，权限错误不能当作目录不存在。
fn volume(directory: &str) -> io::Result<(u64, i64)> {
    let mut dir = Path::new(directory);
    while !dir.try_exists()? {
        dir = dir.parent().ok_or(io::ErrorKind::NotFound)?;
    }
    #[cfg(windows)]
    let key = {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
        let file = std::fs::File::options()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(dir)?;
        winapi_util::file::information(&file)?.volume_serial_number()
    };
    #[cfg(unix)]
    let key = {
        use std::os::unix::fs::MetadataExt;
        dir.metadata()?.dev()
    };
    let free = i64::try_from(fs2::available_space(dir)?).unwrap_or(i64::MAX);
    Ok((key, free))
}

pub(crate) fn included(t: &TaskRecord) -> bool {
    !matches!(t.state, Completed | Canceled | Verifying)
}

fn demand(t: &TaskRecord) -> Option<i64> {
    let total = t.segments.total()?;
    // 另存会保留旧文件；身份不符时也不能把其已占用的空间抵扣给新任务。
    if matches!(t.state, Paused | Failed) && requires_restart(t) {
        return Some(total);
    }
    let allocated = target::open_verified(t)
        .ok()
        .and_then(|file| fs2::FileExt::allocated_size(&file).ok())
        .and_then(|n| i64::try_from(n).ok())
        .unwrap_or(0);
    Some(total.saturating_sub(allocated).max(0))
}

pub(crate) fn scan(tasks: Vec<TaskRecord>) -> Vec<Warning> {
    let mut dirs = BTreeMap::new();
    let entries = tasks.iter().map(|t| {
        let info = *dirs
            .entry(&t.directory)
            .or_insert_with(|| volume(&t.directory).ok());
        (t.directory.as_str(), info, demand(t))
    });
    aggregate(entries)
}

fn aggregate<'a>(
    entries: impl Iterator<Item = (&'a str, Option<(u64, i64)>, Option<i64>)>,
) -> Vec<Warning> {
    let mut groups = BTreeMap::new();
    for (dir, info, bytes) in entries {
        // 查询失败时按目录单列，不能把不可用磁盘并到另一个正常卷。
        let key = info.map(|(id, _)| id).ok_or(dir);
        let group = groups.entry(key).or_insert_with(|| Warning {
            directory: dir.into(),
            available: info.map(|(_, free)| free),
            required: 0,
            unknown: 0,
        });
        group.available = group.available.min(info.map(|(_, free)| free));
        group.include(bytes);
    }
    groups.into_values().filter(Warning::at_risk).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups_by_volume_and_preserves_margin() {
        let a = Some((1, 104));
        let risks = aggregate(
            [
                ("a", a, Some(50)),
                ("b", a, Some(50)),
                ("c", Some((2, 105)), Some(100)),
            ]
            .into_iter(),
        );
        assert_eq!(risks.len(), 1);
        assert_eq!(risks[0].required, 100);
    }
    #[test]
    fn unknown_unavailable_and_overflow() {
        let risks = aggregate(
            [
                ("a", Some((1, UNKNOWN_RESERVE - 1)), None),
                ("b", Some((2, UNKNOWN_RESERVE)), None),
                ("c", None, None),
                ("d", Some((3, i64::MAX)), Some(i64::MAX)),
                ("d", Some((3, i64::MAX)), Some(5)),
            ]
            .into_iter(),
        );
        assert_eq!(risks.len(), 3);
        assert!(risks.iter().any(|r| r.available.is_none()));
        assert!(risks.iter().any(|r| r.required == i64::MAX));
    }
    #[test]
    fn missing_child_uses_parent_volume_without_creating_it() {
        let root = std::env::temp_dir();
        let child = root.join(format!("rainfall-uncreated-{}", std::process::id()));
        assert_eq!(
            volume(root.to_str().unwrap()).unwrap().0,
            volume(child.to_str().unwrap()).unwrap().0
        );
        assert!(!child.exists());
    }
}
