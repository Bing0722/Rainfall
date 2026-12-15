//! Local adapter: neither library depends on the other's implementation.
use rainfall_app::{Controller, Feed, Session};
use rainfall_engine::scheduler::{Fault, TaskRecord, TaskStore};
use rainfall_storage::{StorageError, TaskRepository};
use std::path::PathBuf;

struct Repository(TaskRepository);
fn fault(error: StorageError) -> Fault {
    match error {
        StorageError::Newer => Fault::Newer,
        StorageError::Migration(_) => Fault::Migration,
        StorageError::Busy => Fault::Busy,
        _ => Fault::Storage,
    }
}
impl TaskStore for Repository {
    fn load(&mut self) -> Result<Vec<TaskRecord>, Fault> {
        self.0.load().map_err(fault)
    }
    fn save(&mut self, tasks: &[TaskRecord]) -> Result<(), Fault> {
        self.0.save(tasks).map_err(fault)
    }
    fn remove(&mut self, t: &TaskRecord) -> Result<(), Fault> {
        self.0.remove(t).map_err(fault)
    }
    fn clean_exit(&mut self, now: i64) -> Result<(), Fault> {
        self.0.clean_exit(now).map_err(fault)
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
        std::fs::create_dir_all(&directory).map_err(|_| Fault::Storage)?;
        if let Some(path) = downloads {
            std::fs::create_dir_all(path).map_err(|_| Fault::Storage)?;
        }
        TaskRepository::open_directory(&directory)
            .map(Repository)
            .map_err(fault)
    })
}
