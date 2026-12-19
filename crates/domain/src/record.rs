use crate::{RouteOverride, RouteTrace, SegmentMap, TaskState};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i8)]
pub enum Priority {
    Low = -1,
    #[default]
    Normal = 0,
    High = 1,
}

/// A transient observation of the saved path, independent of transfer state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LocalFile {
    #[default]
    Normal,
    Missing,
    Modified,
    Unavailable,
}

/// One atomic checkpoint. Only the scheduler changes the state, generation or
/// sequence. A missing path means no destination has been reserved yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRecord {
    pub id: i64,
    pub generation: i64,
    pub sequence: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub retries: u8,
    pub priority: Priority,
    pub rate_limit: i64,
    pub state: TaskState,
    pub url: String,
    pub final_url: Option<String>,
    pub directory: String,
    pub name: String,
    pub path: Option<String>,
    pub local: LocalFile,
    pub identity: Option<String>,
    pub validator: Option<String>,
    pub segments: SegmentMap,
    pub error: Option<String>,
    /// 单任务级路线覆盖策略（默认遵循全局分流与镜像规则）。
    pub route_override: RouteOverride,
    /// 最近一次探测/传输确认的实际路线追踪（含镜像入口 URL，用于续传锁源与界面展示）。
    pub route: Option<RouteTrace>,
}

impl TaskRecord {
    pub fn queued(id: i64, now: i64, url: String, directory: String, name: String) -> Self {
        Self {
            id,
            generation: 0,
            sequence: 0,
            created_at: now,
            updated_at: now,
            retries: 0,
            priority: Priority::Normal,
            rate_limit: 0,
            state: TaskState::Queued,
            url,
            directory,
            name,
            final_url: None,
            path: None,
            local: LocalFile::Normal,
            identity: None,
            validator: None,
            segments: SegmentMap::unknown(),
            error: None,
            route_override: RouteOverride::Auto,
            route: None,
        }
    }

    /// 返回当前任务已锁定的请求入口地址：若走镜像且已建立追踪则沿用该镜像地址，否则返回原始地址。
    pub fn active_source_url(&self) -> &str {
        self.route
            .as_ref()
            .and_then(|r| r.source_url.as_deref())
            .unwrap_or(&self.url)
    }
}

#[test]
fn queued_has_no_file_or_known_length() {
    let record = TaskRecord::queued(1, 0, String::new(), String::new(), String::new());
    assert_eq!(record.priority, Priority::Normal);
    assert_eq!(record.path, None);
    assert_eq!(record.segments.total(), None);
    assert_eq!(record.segments.downloaded(), 0);
}
