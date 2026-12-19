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
    t.retries = 3;
    t.rate_limit = 12345;
    t.priority = rainfall_domain::Priority::High;
    t.route_override = RouteOverride::Proxy;
    t.route = Some(RouteTrace {
        transport: rainfall_domain::RouteTransport::ManualProxy,
        mirror_name: Some("HuggingFace 镜像".into()),
        source_url: Some("https://hf-mirror.com/model.bin".into()),
        effective_host: Some("hf-mirror.com".into()),
        proxy_endpoint: Some("127.0.0.1:7897".into()),
        reason: "任务强制代理".into(),
        mirror_fallback: false,
    });
    t.segments.acknowledge(0, 3).unwrap();
    db.save(&[t.clone()]).unwrap();
    t.sequence += 1;
    t.url = "https://example.org/new".into();
    db.save(std::slice::from_ref(&t)).unwrap();
    let mut next = t.clone();
    next.sequence += 1;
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
    for v in [0, 4] {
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

#[test]
fn upgrades_v1_database_with_backup_and_preserves_tasks() {
    let path = path("v1-upgrade");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE tasks (
            id INTEGER PRIMARY KEY,
            generation INTEGER NOT NULL,
            sequence INTEGER NOT NULL,
            state TEXT NOT NULL,
            priority INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
            url TEXT NOT NULL, final_url TEXT, directory TEXT NOT NULL, name TEXT NOT NULL,
            path TEXT, identity TEXT, validator TEXT,
            total INTEGER, error TEXT,
            retries INTEGER NOT NULL DEFAULT 0, digest TEXT
        );
        CREATE TABLE segments (
            task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            segment_id INTEGER NOT NULL,
            start INTEGER NOT NULL, end INTEGER, committed INTEGER NOT NULL,
            failures INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY(task_id, segment_id)
        );
        CREATE TABLE runtime(id INTEGER PRIMARY KEY CHECK(id=1), dirty INTEGER NOT NULL, clean_exit INTEGER);
        INSERT INTO runtime VALUES(1, 0, NULL);
        INSERT INTO tasks(id, generation, sequence, state, priority, created_at, updated_at, url, directory, name, total, retries)
            VALUES(1, 1, 2, 'Paused', 0, 10, 20, 'https://example.org/a.bin', 'D:/', 'a.bin', 100, 0);
        INSERT INTO segments(task_id, segment_id, start, end, committed) VALUES(1, 0, 0, 100, 40);
        PRAGMA user_version=1;",
    )
    .unwrap();
    drop(db);

    let store = TaskRepository::open(&path).unwrap();
    let backup = path.with_extension("db.v1.bak");
    assert!(backup.exists(), "升级 v1 前必须先生成一致备份快照");
    let tasks = store.load().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].url, "https://example.org/a.bin");
    assert_eq!(tasks[0].segments.downloaded(), 40);
    assert_eq!(tasks[0].route_override, RouteOverride::Auto);
    assert_eq!(tasks[0].route, None);
    assert_eq!(tasks[0].rate_limit, 0);
    drop(store);
    std::fs::remove_file(backup).unwrap();
    cleanup(&path);
}

#[test]
fn isolates_known_foreign_schema_and_keeps_using_new_store() {
    let original = path("foreign");
    let directory = original.parent().unwrap();
    let db = Connection::open(&original).unwrap();
    db.execute_batch("PRAGMA user_version=1; CREATE TABLE task(id TEXT); CREATE TABLE segment(id TEXT); CREATE TABLE task_event(id TEXT); INSERT INTO task VALUES ('original');").unwrap();
    drop(db);
    let bytes = std::fs::read(&original).unwrap();
    let mut store = TaskRepository::open_directory(directory).unwrap();
    let task = TaskRecord::queued(1, 0, String::new(), String::new(), "new".into());
    store.save(std::slice::from_ref(&task)).unwrap();
    drop(store);
    assert_eq!(bytes, std::fs::read(&original).unwrap());
    assert!(!original.with_extension("db.lock").exists());
    std::fs::remove_file(&original).unwrap();
    let store = TaskRepository::open_directory(directory).unwrap();
    assert_eq!(store.load().unwrap(), [task]);
    drop(store);
    cleanup(&directory.join("rust/tasks.db"));
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn unknown_or_newer_database_is_not_bypassed() {
    for version in [1, 4] {
        let original = path("unknown");
        let directory = original.parent().unwrap();
        Connection::open(&original)
            .unwrap()
            .execute_batch(&format!(
                "PRAGMA user_version={version};CREATE TABLE unrelated(id);"
            ))
            .unwrap();
        let result = TaskRepository::open_directory(directory);
        if version == 4 {
            assert!(matches!(result, Err(StorageError::Newer)))
        } else {
            assert!(matches!(result, Err(StorageError::Invalid)))
        }
        assert!(!directory.join("rust").exists());
        std::fs::remove_file(&original).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}

#[test]
fn removal_is_generation_checked_and_cascades() {
    let path = path("remove");
    let mut db = TaskRepository::open(&path).unwrap();
    let mut t = TaskRecord::queued(1, 0, String::new(), String::new(), String::new());
    db.save(&[t.clone()]).unwrap();
    let old = t.clone();
    t.generation += 1;
    db.save(&[t.clone()]).unwrap();
    assert!(matches!(db.remove(&old), Err(StorageError::Stale)));
    db.remove(&t).unwrap();
    assert!(db.load().unwrap().is_empty());
    assert_eq!(
        db.db
            .query_row("SELECT count(*) FROM segments", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    drop(db);
    cleanup(&path)
}
