use super::*;
fn path(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rainfall-db-{label}-{}-{:?}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    dir.join("tasks.db")
}
fn cleanup(path: &Path) {
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(path.with_extension("db.lock")).unwrap();
    std::fs::remove_dir(path.parent().unwrap()).unwrap();
}
#[test]
fn atomic_roundtrip_stale_rejection_and_dirty_exit() {
    let path = path("roundtrip");
    let mut db = TaskRepository::open(&path).unwrap();
    assert!(!db.was_dirty);
    assert!(matches!(
        TaskRepository::open(&path),
        Err(StorageError::Busy)
    ));
    let mut t = TaskRecord::queued(1, 0, "http://localhost/".into(), "D:/".into(), "a".into());
    t.generation = 2;
    t.segments.acknowledge(0, 3).unwrap();
    db.save(&[t.clone()]).unwrap();
    let mut next = t.clone();
    next.sequence = 1;
    next.segments.acknowledge(0, 4).unwrap();
    let mut stale = t.clone();
    stale.generation = 1;
    stale.sequence = 9;
    assert!(matches!(db.save(&[next, stale]), Err(StorageError::Stale)));
    assert!(db.save(&[t.clone()]).is_err());
    drop(db);
    let mut db = TaskRepository::open(&path).unwrap();
    assert!(db.was_dirty);
    assert_eq!(db.load().unwrap(), [t]);
    db.clean_exit(1).unwrap();
    drop(db);
    assert!(!TaskRepository::open(&path).unwrap().was_dirty);
    cleanup(&path);
}
#[test]
fn refuses_downgrade_and_rolls_back_migration() {
    for v in [0, 2] {
        let path = path("schema");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(&format!(
            "CREATE TABLE segments (sentinel); PRAGMA user_version={v};"
        ))
        .unwrap();
        drop(db);
        let error = TaskRepository::open(&path).err().unwrap();
        if v == 0 {
            assert!(matches!(error, StorageError::Migration(_)));
            std::fs::remove_file(path.with_extension("db.v0.bak")).unwrap();
        } else {
            assert!(matches!(error, StorageError::Newer));
        }
        let db = Connection::open(&path).unwrap();
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            v
        );
        assert!(db.prepare("SELECT * FROM tasks").is_err());
        assert!(db.prepare("SELECT sentinel FROM segments").is_ok());
        drop(db);
        cleanup(&path);
    }
}
