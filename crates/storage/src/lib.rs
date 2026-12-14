//! The scheduler thread owns the only connection for its lifetime.
use rainfall_domain::{Segment, SegmentMap, TaskRecord, TaskState};
use rusqlite::{Connection, params};
use std::{fs::File, path::Path};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database created by a newer version")]
    Newer,
    #[error("migration failed")]
    Migration(#[source] rusqlite::Error),
    #[error("database already in use")]
    Busy,
    #[error("checkpoint out of order")]
    Stale,
    #[error("invalid checkpoint")]
    Invalid,
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
type Result<T> = std::result::Result<T, StorageError>;

pub struct TaskRepository {
    db: Connection,
    _lock: File,
    pub was_dirty: bool,
}

const STATES: [TaskState; 10] = {
    use TaskState::*;
    [
        Queued,
        Probing,
        Downloading,
        Pausing,
        Paused,
        WaitingRetry,
        Verifying,
        Failed,
        Completed,
        Canceled,
    ]
};

impl TaskRepository {
    /// A different application used the same basename and user_version. Check
    /// its schema read-only, before acquiring a writable SQLite connection.
    pub fn open_directory(directory: &Path) -> Result<Self> {
        let path = directory.join("tasks.db");
        let isolated = directory.join("rust").join("tasks.db");
        if isolated.try_exists()? {
            return Self::open(&isolated);
        }
        if path.try_exists()? {
            let db =
                Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            if version > 1 {
                return Err(StorageError::Newer);
            }
            if version == 1 {
                let mut query = db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?;
                let names = query
                    .query_map([], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                if names == ["segment", "task", "task_event"] {
                    std::fs::create_dir_all(directory.join("rust"))?;
                    return Self::open(&isolated);
                }
                if names != ["runtime", "segments", "tasks"] {
                    return Err(StorageError::Invalid);
                }
            }
        }
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("db.lock"))?;
        lock.try_lock().map_err(|_| StorageError::Busy)?;
        let mut db = Connection::open(path)?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > 1 {
            return Err(StorageError::Newer);
        }
        if version == 0 {
            if path.metadata()?.len() > 0 {
                let mut backup = path.with_extension("db.v0.bak");
                let mut index = 0;
                while backup.try_exists()? {
                    index += 1;
                    backup = path.with_extension(format!("db.v0.{index}.bak"));
                }
                db.execute(
                    "VACUUM INTO ?1",
                    [backup.to_str().ok_or(StorageError::Invalid)?],
                )
                .map_err(StorageError::Migration)?;
            }
            Self::initialize(&mut db).map_err(StorageError::Migration)?;
        }
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=3000;")?;
        let was_dirty = db.query_row("SELECT dirty FROM runtime WHERE id=1", [], |r| r.get(0))?;
        db.execute("UPDATE runtime SET dirty=1 WHERE id=1", [])?;
        Ok(Self {
            db,
            _lock: lock,
            was_dirty,
        })
    }

    fn initialize(db: &mut Connection) -> rusqlite::Result<()> {
        let tx = db.transaction()?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.commit()
    }

    pub fn remove(&mut self, t: &TaskRecord) -> Result<()> {
        let tx = self.db.transaction()?;
        if tx.execute(
            "DELETE FROM tasks WHERE id=?1 AND generation=?2 AND sequence<=?3",
            params![t.id, t.generation, t.sequence],
        )? != 1
        {
            return Err(StorageError::Stale);
        }
        tx.commit()?;
        Ok(())
    }

    pub fn clean_exit(&mut self, now: i64) -> Result<()> {
        self.db.execute(
            "UPDATE runtime SET dirty=0, clean_exit=?1 WHERE id=1",
            [now],
        )?;
        Ok(())
    }

    pub fn save(&mut self, tasks: &[TaskRecord]) -> Result<()> {
        let tx = self.db.transaction()?;
        for t in tasks {
            let changed=tx.execute("INSERT INTO tasks(id,generation,sequence,state,created_at,updated_at,url,final_url,directory,name,path,identity,validator,total,error,priority,retries)
                VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)
                ON CONFLICT(id) DO UPDATE SET generation=?2,sequence=?3,state=?4,updated_at=?6,final_url=?8,name=?10,path=?11,identity=?12,validator=?13,total=?14,error=?15,priority=?16,retries=?17
                WHERE (tasks.generation,tasks.sequence)<(?2,?3)",
                params![t.id,t.generation,t.sequence,format!("{:?}",t.state),t.created_at,t.updated_at,t.url,t.final_url,t.directory,t.name,t.path,t.identity,t.validator,t.segments.total(),t.error,t.priority as i8,t.retries])?;
            if changed != 1 {
                return Err(StorageError::Stale);
            }
            tx.execute("DELETE FROM segments WHERE task_id=?1", [t.id])?;
            for (i, s) in t.segments.rows().iter().enumerate() {
                tx.execute("INSERT INTO segments(task_id,segment_id,start,end,committed) VALUES(?1,?2,?3,?4,?5)",params![t.id,i as i64,s.start,s.end,s.committed_offset])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load(&self) -> Result<Vec<TaskRecord>> {
        let mut query = self
            .db
            .prepare("SELECT * FROM tasks ORDER BY created_at,id")?;
        let mut segments = self.db.prepare(
            "SELECT start,end,committed FROM segments WHERE task_id=?1 ORDER BY segment_id",
        )?;
        let mut rows = query.query([])?;
        let mut tasks = Vec::new();
        while let Some(row) = rows.next()? {
            let id: i64 = row.get("id")?;
            let state: String = row.get("state")?;
            let state = STATES
                .into_iter()
                .find(|s| format!("{s:?}") == state)
                .ok_or(StorageError::Invalid)?;
            let ranges = segments
                .query_map([id], |r| {
                    Ok(Segment {
                        start: r.get(0)?,
                        end: r.get(1)?,
                        committed_offset: r.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let map = SegmentMap::restore(row.get("total")?, ranges)
                .map_err(|_| StorageError::Invalid)?;
            tasks.push(TaskRecord {
                id,
                state,
                retries: row.get("retries")?,
                priority: match row.get::<_, i8>("priority")? {
                    -1 => rainfall_domain::Priority::Low,
                    0 => rainfall_domain::Priority::Normal,
                    1 => rainfall_domain::Priority::High,
                    _ => return Err(StorageError::Invalid),
                },
                segments: map,
                generation: row.get("generation")?,
                sequence: row.get("sequence")?,
                created_at: row.get("created_at")?,
                updated_at: row.get("updated_at")?,
                url: row.get("url")?,
                final_url: row.get("final_url")?,
                directory: row.get("directory")?,
                name: row.get("name")?,
                path: row.get("path")?,
                local: Default::default(),
                identity: row.get("identity")?,
                validator: row.get("validator")?,
                error: row.get("error")?,
            });
        }
        Ok(tasks)
    }
}
#[cfg(test)]
mod tests;
