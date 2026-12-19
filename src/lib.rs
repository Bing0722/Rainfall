//! Local adapter: neither library depends on the other's implementation.
use rainfall_app::{Controller, Feed, Session};
use rainfall_engine::scheduler::{Fault, TaskRecord, TaskStore};
use rainfall_storage::{StorageError, TaskRepository};
use std::path::PathBuf;

struct Repository(TaskRepository);
// 在丢失错误分类前记录操作，禁止把原始数据库错误带到日志。
fn fault(operation: &'static str, error: StorageError) -> Fault {
    let (failure, reason) = match error {
        StorageError::Newer => (Fault::Newer, "newer"),
        StorageError::Migration(_) => (Fault::Migration, "migration"),
        StorageError::Busy => (Fault::Busy, "busy"),
        _ => (Fault::Storage, "storage"),
    };
    tracing::error!(name:"repository_failed",target:"app.storage",operation,reason);
    failure
}
impl TaskStore for Repository {
    fn load(&mut self) -> Result<Vec<TaskRecord>, Fault> {
        self.0.load().map_err(|e| fault("load", e))
    }
    fn save(&mut self, tasks: &[TaskRecord]) -> Result<(), Fault> {
        self.0.save(tasks).map_err(|e| fault("save", e))
    }
    fn remove(&mut self, t: &TaskRecord) -> Result<(), Fault> {
        self.0.remove(t).map_err(|e| fault("remove", e))
    }
    fn clean_exit(&mut self, now: i64) -> Result<(), Fault> {
        self.0.clean_exit(now).map_err(|e| fault("clean_exit", e))
    }
}

pub fn start(directory: Option<PathBuf>) -> (Session, Controller, Feed) {
    start_with_directories(directory, None)
}

pub fn start_lite(directory: PathBuf) -> (Session, Controller, Feed) {
    let downloads = directory.join("Downloads");
    start_with_directories(Some(directory), Some(downloads))
}

fn start_with_directories(
    directory: Option<PathBuf>,
    downloads: Option<PathBuf>,
) -> (Session, Controller, Feed) {
    rainfall_app::start_with_directories(directory.clone(), downloads.clone(), move || {
        let directory = directory.ok_or(Fault::Storage)?;
        std::fs::create_dir_all(&directory).map_err(|_| {
            tracing::error!(name:"directory_failed",target:"app.storage", "");
            Fault::Storage
        })?;
        if let Some(path) = downloads {
            std::fs::create_dir_all(path).map_err(|_| {
                tracing::error!(name:"directory_failed",target:"app.storage", "");
                Fault::Storage
            })?;
        }
        TaskRepository::open_directory(&directory)
            .map(Repository)
            .map_err(|e| fault("open", e))
    })
}
