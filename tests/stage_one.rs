//! Runs the production store, controller and scheduler without initializing GPUI.
use rainfall_app::{Feed, Row, TaskState::*, Update};
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const SIZE: usize = 8 * 1024 * 1024;
const STEP: usize = 65536;
const CHILD: &str = "RAINFALL_TEST_PAUSE_DIR";

fn assert_persisted(dir: &Path, row: &Row) {
    let mut list = rainfall_ui::TaskList::default();
    list.apply(Update::Loaded(vec![row.clone()]));
    let label = match row.state() {
        Paused => "已暂停",
        Completed => "已完成",
        _ => panic!(),
    };
    assert_eq!(list.status(0), Some(label));
    list.filter("no-match".into());
    assert_eq!(list.position(row.id()), None);
    list.filter("SAMPLE".into());
    assert_eq!(list.row(0).unwrap().id(), row.id());
    let db = Connection::open_with_flags(dir.join("tasks.db"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap();
    let stored:(String,i64,i64,i64)=db.query_row("SELECT state,generation,sequence,committed FROM tasks JOIN segments ON tasks.id=segments.task_id WHERE tasks.id=?1",[row.id()], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).unwrap();
    let (generation, sequence) = row.revision();
    assert_eq!(
        stored,
        (
            format!("{:?}", row.state()),
            generation,
            sequence,
            row.downloaded()
        )
    );
}

async fn next(feed: &mut Feed) -> Update {
    tokio::time::timeout(Duration::from_secs(15), feed.receive())
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn pause_worker() {
    let Some(dir) = std::env::var_os(CHILD) else {
        return;
    };
    let dir = Path::new(&dir);
    let (_session, control, mut feed) = rainfall::start(Some(dir.to_owned()));
    assert!(matches!(next(&mut feed).await,Update::Loaded(rows) if rows.is_empty()));
    control
        .create(
            &std::env::var("RAINFALL_TEST_URL").unwrap(),
            dir.to_str().unwrap(),
            "sample.bin",
            true,
        )
        .unwrap();
    let mut states = Vec::new();
    loop {
        let event = next(&mut feed).await;
        let Update::Changed { row, .. } = event else {
            panic!("{event:?}")
        };
        assert_ne!(row.state(), Failed, "{row:?}");
        if states.last() != Some(&row.state()) {
            states.push(row.state());
        }
        if row.state() == Downloading && row.downloaded() > 0 {
            assert!(row.resumable());
            control.pause(row.id()).unwrap();
        }
        if row.state() == Paused {
            assert_eq!(states, [Queued, Probing, Downloading, Pausing, Paused]);
            assert_persisted(dir, &row);
            assert!((1..SIZE as i64).contains(&row.downloaded()));
            fs::write(dir.join("paused"), row.downloaded().to_string()).unwrap();
            // The parent terminates this process without running clean_exit.
            thread::sleep(Duration::from_secs(40));
            panic!("parent did not terminate paused child");
        }
    }
}

fn server(listener: TcpListener) -> (Vec<u8>, usize) {
    let bytes: Vec<u8> = (0..SIZE)
        .map(|n| (n.wrapping_mul(31) ^ (n / STEP)) as u8)
        .collect();
    let mut resumed = 0;
    for step in 0..6 {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let headers = BufReader::new(&socket)
            .lines()
            .map(Result::unwrap)
            .take_while(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
            .to_lowercase();
        assert!(headers.contains(concat!("user-agent: rainfall/", env!("CARGO_PKG_VERSION"))));
        assert!(headers.contains("accept-encoding: identity"));
        let mut reply = |status: &str, extra: &str, size: usize| {
            write!(socket,"HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\nETag: \"file-v1\"\r\n{extra}\r\n").unwrap();
        };
        match step {
            0 | 3 => {
                assert!(headers.starts_with("head "));
                reply("200 OK", "", SIZE);
            }
            1 | 4 => {
                assert!(headers.contains("range: bytes=0-0"));
                reply(
                    "206 Partial",
                    &format!("Content-Range: bytes 0-0/{SIZE}\r\n"),
                    1,
                );
            }
            2 => {
                assert!(!headers.contains("range:"));
                reply("200 OK", "", SIZE);
                for chunk in bytes.chunks(STEP) {
                    if socket.write_all(chunk).is_err() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            }
            _ => {
                assert!(headers.contains("if-range: \"file-v1\""));
                let range = headers
                    .split("range: bytes=")
                    .nth(1)
                    .unwrap()
                    .lines()
                    .next()
                    .unwrap();
                resumed = range.split('-').next().unwrap().parse().unwrap();
                assert_eq!(range, format!("{resumed}-{}", SIZE - 1));
                reply(
                    "206 Partial",
                    &format!("Content-Range: bytes {range}/{SIZE}\r\n"),
                    SIZE - resumed,
                );
                socket.write_all(&bytes[resumed..]).unwrap();
            }
        }
    }
    (Sha256::digest(bytes).to_vec(), resumed)
}

#[tokio::test]
async fn pause_kill_restart_resume_matches_source() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let dir = std::env::temp_dir().join(format!(
        "rainfall-resume-{}-{}",
        std::process::id(),
        listener.local_addr().unwrap().port()
    ));
    fs::create_dir(&dir).unwrap();
    let url = format!("http://{}/file", listener.local_addr().unwrap());
    let server = thread::spawn(move || server(listener));
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "pause_worker", "--nocapture"])
        .env(CHILD, &dir)
        .env("RAINFALL_TEST_URL", url)
        .spawn()
        .unwrap();
    let start = Instant::now();
    let offset = loop {
        if let Some(n) = fs::read_to_string(dir.join("paused"))
            .ok()
            .and_then(|s| s.parse::<i64>().ok())
        {
            break n;
        }
        if let Some(exit) = child.try_wait().unwrap() {
            panic!("child exited: {exit}")
        }
        if start.elapsed() > Duration::from_secs(25) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("pause timed out")
        }
        thread::sleep(Duration::from_millis(20));
    };
    child.kill().unwrap();
    child.wait().unwrap();
    let (session, control, mut feed) = rainfall::start(Some(dir.clone()));
    let Update::Loaded(rows) = next(&mut feed).await else {
        panic!()
    };
    let row = &rows[0];
    assert_eq!((row.state(), row.downloaded()), (Paused, offset));
    assert_persisted(&dir, row);
    control.resume(row.id(), false).unwrap();
    loop {
        let event = next(&mut feed).await;
        let Update::Changed { row, .. } = event else {
            panic!("{event:?}")
        };
        assert_ne!(row.state(), Failed, "{row:?}");
        if row.state() == Completed {
            assert_persisted(&dir, &row);
            assert_eq!(row.percent(), Some(100.));
            break;
        }
    }
    assert!(session.shutdown());
    let (digest, resumed) = server.join().unwrap();
    assert_eq!(resumed as i64, offset);
    assert_eq!(
        Sha256::digest(fs::read(dir.join("sample.bin")).unwrap()).to_vec(),
        digest
    );
    let db = Connection::open(dir.join("tasks.db")).unwrap();
    assert!(
        !db.query_row("SELECT dirty FROM runtime", [], |r| r.get::<_, bool>(0))
            .unwrap()
    );
    drop(db);
    for file in ["tasks.db", "tasks.db.lock", "sample.bin", "paused"] {
        fs::remove_file(dir.join(file)).unwrap()
    }
    fs::remove_dir(dir).unwrap();
}
