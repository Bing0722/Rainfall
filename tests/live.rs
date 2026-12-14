//! Opt-in public network acceptance. Never use the user's task database.
use rainfall_app::{Row, TaskState::*, Update};
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::Path,
    time::{Duration, Instant},
};

fn checkpoint(dir: &Path, row: &Row) -> Vec<i64> {
    let db = Connection::open_with_flags(dir.join("tasks.db"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap();
    let mut stmt=db.prepare("SELECT start, committed, end FROM segments JOIN tasks ON tasks.id=segments.task_id WHERE tasks.id=? AND state=? ORDER BY segment_id").unwrap();
    let mut next = 0;
    let offsets = stmt
        .query_map((row.id(), format!("{:?}", row.state())), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })
        .unwrap()
        .map(|r| {
            let (start, pos, end) = r.unwrap();
            assert_eq!(next, start);
            assert!((start..=end).contains(&pos));
            next = end;
            pos - start
        })
        .collect::<Vec<_>>();
    assert_eq!(Some(next), row.total());
    assert_eq!(offsets.iter().sum::<i64>(), row.downloaded());
    println!("segment bytes {offsets:?}");
    offsets
}

#[tokio::test]
#[ignore = "requires a public range-capable download and publisher SHA-256"]
async fn live() {
    let url = env::var("RAINFALL_LIVE_URL").unwrap();
    let digest = env::var("RAINFALL_LIVE_SHA256")
        .unwrap()
        .to_ascii_lowercase();
    assert!(digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()));
    let count = env::var("RAINFALL_LIVE_CONNECTIONS").map_or(4, |v| v.parse::<u8>().unwrap());
    assert!((1..=6).contains(&count));
    let pid = std::process::id();
    let dir = env::temp_dir().join(format!("rainfall-live-{pid}"));
    fs::create_dir(&dir).unwrap();
    println!("pid={pid} {dir:?}");
    let start = Instant::now();
    let mut saved = vec![];
    let mut floor = 0;
    for round in 0..=2 {
        let (session, c, mut feed) = rainfall::start(Some(dir.clone()));
        let Update::Loaded(rows) = feed.receive().await.unwrap() else {
            panic!("load failed")
        };
        c.set_connections(count).unwrap();
        if round < 2 {
            c.set_rate(None, 4 * 1024 * 1024).unwrap();
        }
        if round == 0 {
            assert!(rows.is_empty());
            c.create(&url, dir.to_str().unwrap(), "payload.bin", true)
                .unwrap();
        } else {
            assert_eq!(rows.len(), 1);
            let row = &rows[0];
            assert_eq!(row.state(), Paused);
            assert_eq!(checkpoint(&dir, row), saved);
            c.resume(row.id(), false).unwrap();
        }
        let mut last = None;
        let mut requested = false;
        loop {
            let event = tokio::time::timeout(Duration::from_secs(150), feed.receive())
                .await
                .unwrap()
                .unwrap();
            let row = match event {
                Update::Changed { row, .. } => row,
                Update::Error(e) => panic!("{e:?}"),
                _ => panic!(),
            };
            if last != Some(row.state()) {
                println!(
                    "{:.2}s {:?} {} / {:?} resumable={} {:?}",
                    start.elapsed().as_secs_f64(),
                    row.state(),
                    row.downloaded(),
                    row.total(),
                    row.resumable(),
                    row.error()
                );
                last = Some(row.state());
            }
            assert_ne!(row.state(), Failed);
            assert!(row.downloaded() >= floor);
            if round < 2
                && row.state() == Downloading
                && !requested
                && row.downloaded() >= floor + 2 * 1024 * 1024
            {
                assert!(row.resumable());
                c.pause(row.id()).unwrap();
                requested = true;
            }
            if matches!(row.state(), Paused | Completed) {
                assert_eq!(row.state(), if round < 2 { Paused } else { Completed });
                let offsets = checkpoint(&dir, &row);
                assert!(
                    saved.is_empty()
                        || (saved.len() == offsets.len()
                            && saved.iter().zip(&offsets).all(|(a, b)| a <= b))
                );
                saved = offsets;
                floor = row.downloaded();
                assert!(session.shutdown());
                break;
            }
        }
    }
    let mut file = fs::File::open(dir.join("payload.bin")).unwrap();
    assert_eq!(file.metadata().unwrap().len(), floor as u64);
    let mut hash = Sha256::new();
    use io::Read;
    let mut buf = vec![0; 262144];
    loop {
        let n = file.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    drop(file);
    let actual = hash
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    println!("SHA256 {actual}");
    assert_eq!(actual, digest);
    fs::remove_dir_all(dir).unwrap();
}
