use super::*;
use std::sync::Mutex;

#[derive(Clone, Default)]
struct Store(Arc<Mutex<Vec<TaskRecord>>>, bool);
impl TaskStore for Store {
    fn load(&mut self) -> Result<Vec<TaskRecord>, Fault> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(&mut self, tasks: &[TaskRecord]) -> Result<(), Fault> {
        if self.1 && tasks.iter().any(|t| t.state == Paused) {
            return Err(Fault::Storage);
        }
        *self.0.lock().unwrap() = tasks.to_vec();
        Ok(())
    }
    fn remove(&mut self, t: &TaskRecord) -> Result<(), Fault> {
        self.0.lock().unwrap().retain(|row| row.id != t.id);
        Ok(())
    }
    fn clean_exit(&mut self, _: i64) -> Result<(), Fault> {
        Ok(())
    }
}
fn spec() -> Spec {
    Spec {
        url: "http://127.0.0.1/".into(),
        directory: std::env::temp_dir().display().to_string(),
        name: String::new(),
        immediate: false,
    }
}

#[tokio::test]
async fn crash_recovery_is_committed_before_initial_view() {
    let store = Store::default();
    let mut t = TaskRecord::queued(1, 0, spec().url, spec().directory, "a".into());
    transition(&mut t, Probing);
    transition(&mut t, Downloading);
    t.segments.acknowledge(0, 17).unwrap();
    store.0.lock().unwrap().push(t);
    let (handle, inbox, mut events) = channels();
    let work = tokio::spawn(inbox.run(Ok(store.clone())));
    let Some(Event::Loaded(rows)) = events.recv().await else {
        panic!()
    };
    assert_eq!(rows[0].state, Paused);
    assert_eq!(rows[0].segments.downloaded(), 17);
    assert_eq!(rows, *store.0.lock().unwrap());
    handle.shutdown();
    work.await.unwrap();
}

#[tokio::test]
async fn rejected_transaction_never_acknowledges_pause() {
    let store = Store(Arc::default(), true);
    let (handle, inbox, mut events) = channels();
    let work = tokio::spawn(inbox.run(Ok(store.clone())));
    handle.create(spec()).unwrap();
    assert!(matches!(events.recv().await, Some(Event::Loaded(_))));
    assert!(matches!(
        events.recv().await,
        Some(Event::Error(Fault::Storage))
    ));
    assert!(store.0.lock().unwrap().is_empty());
    work.await.unwrap();
}

#[test]
fn control_remains_available_under_load() {
    let (handle, _inbox, _events) = channels();
    for _ in 0..64 {
        handle.create(spec()).unwrap()
    }
    assert_eq!(handle.create(spec()), Err(Fault::Full));
    handle.pause(1).unwrap();
    handle.shutdown();
}

#[tokio::test]
async fn capped_queue_never_preempts_and_orders_by_priority_then_fifo() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    assert_eq!(handle.set_parallel(0), Err(Fault::Invalid));
    assert_eq!(handle.set_parallel(11), Err(Fault::Invalid));
    handle.set_parallel(2).unwrap();
    for priority in [
        Priority::Normal,
        Priority::Low,
        Priority::Low,
        Priority::High,
        Priority::High,
    ] {
        handle
            .create_with_priority(
                Spec {
                    url: format!("http://{}/", listener.local_addr().unwrap()),
                    immediate: true,
                    ..spec()
                },
                priority,
            )
            .unwrap();
    }
    let mut active = std::collections::BTreeSet::new();
    let mut order = Vec::new();
    loop {
        match time::timeout(Duration::from_secs(3), events.recv())
            .await
            .unwrap()
            .unwrap()
        {
            Event::Changed(t) if t.state == Probing => {
                active.insert(t.id);
                order.push(t.id);
                assert!(active.len() <= 2);
                if order.len() == 5 {
                    break;
                }
                if order.len() > 2 {
                    handle.pause(t.id).unwrap()
                }
            }
            Event::Created(t) if t.id == 5 => handle.pause(1).unwrap(),
            Event::Changed(t) if t.state == Paused => {
                active.remove(&t.id);
            }
            _ => {}
        }
    }
    assert_eq!(order, [1, 2, 4, 5, 3]);
    handle.shutdown();
    job.await.unwrap();
}

#[tokio::test]
async fn backoff_releases_slot_and_stops_at_budget() {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for path in ["first", "second", "first"] {
            for method in ["HEAD", "GET"] {
                let (mut s, _) = listener.accept().unwrap();
                let lines = BufReader::new(&s)
                    .lines()
                    .map(Result::unwrap)
                    .take_while(|s| !s.is_empty())
                    .collect::<Vec<_>>();
                assert!(lines[0].starts_with(&format!("{method} /{path} ")));
                let status = if path == "first" { 503 } else { 407 };
                write!(
                    s,
                    "HTTP/1.1 {status} Test\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
            }
        }
    });
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    handle.set_parallel(1).unwrap();
    handle.set_retries(1).unwrap();
    for path in ["first", "second"] {
        handle
            .create(Spec {
                url: format!("{url}/{path}"),
                immediate: true,
                ..spec()
            })
            .unwrap();
    }
    let mut states = Vec::new();
    loop {
        if let Event::Changed(t) = time::timeout(Duration::from_secs(4), events.recv())
            .await
            .unwrap()
            .unwrap()
        {
            states.push((t.id, t.state));
            if t.state == Failed {
                if t.id == 2 {
                    assert_eq!(t.error.as_deref(), Some("proxy"))
                } else {
                    assert_eq!(t.error.as_deref(), Some("exhausted:server"));
                    assert_eq!(t.retries, 1);
                    break;
                }
            }
        }
    }
    assert_eq!(
        states,
        [
            (1, Probing),
            (1, WaitingRetry),
            (2, Probing),
            (2, Failed),
            (1, Queued),
            (1, Probing),
            (1, Failed)
        ]
    );
    handle.shutdown();
    job.await.unwrap();
    server.join().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "60 seconds of real-time sampling after warmup"]
async fn sustained_megabyte_per_second() {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/test", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for i in 0..3 {
            let (mut s, _) = listener.accept().unwrap();
            let _ = BufReader::new(&s)
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .count();
            write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: 80000000\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            if i == 2 {
                let buf = vec![42; 64000];
                for _ in 0..1250 {
                    if s.write_all(&buf).is_err() {
                        break;
                    }
                }
            }
        }
    });
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    handle.set_rate(None, 1_000_000).unwrap();
    handle
        .create(Spec {
            url,
            immediate: true,
            name: "rainfall-rate-test.bin".into(),
            ..spec()
        })
        .unwrap();
    handle.set_rate(Some(1), 2_000_000).unwrap();
    let mut sample = None;
    loop {
        if let Event::Changed(t) = time::timeout(Duration::from_secs(5), events.recv())
            .await
            .unwrap()
            .unwrap()
        {
            assert_ne!(t.state, Failed);
            if t.state == Paused {
                std::fs::remove_file(t.path.unwrap()).unwrap();
                break;
            }
            if t.state != Downloading || t.segments.downloaded() < 2_000_000 {
                continue;
            }
            let bytes = t.segments.downloaded();
            let (start, base) = *sample.get_or_insert((time::Instant::now(), bytes));
            if start.elapsed() >= Duration::from_secs(60) {
                let rate = (bytes - base) as f64 / start.elapsed().as_secs_f64();
                println!(
                    "elapsed={:?} delta={} rate={rate:.1} B/s",
                    start.elapsed(),
                    bytes - base
                );
                assert!((900_000.0..=1_100_000.0).contains(&rate));
                handle.pause(t.id).unwrap();
            }
        }
    }
    handle.shutdown();
    job.await.unwrap();
    server.join().unwrap();
}

#[tokio::test]
async fn simultaneous_pause_and_remove_drains_without_reusing_id() {
    remove_while_active(false).await;
    #[cfg(windows)]
    remove_while_active(true).await;
}
async fn remove_while_active(delete: bool) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/sample", listener.local_addr().unwrap());
    let (release, wait) = std::sync::mpsc::channel();
    let server = std::thread::spawn(move || {
        for i in 0..3 {
            let (mut socket, _) = listener.accept().unwrap();
            let _ = BufReader::new(&socket)
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .count();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 10\r\n\r\n"
            )
            .unwrap();
            if i == 2 {
                socket.write_all(b"ok").unwrap();
                wait.recv_timeout(Duration::from_secs(10)).unwrap();
            }
        }
    });
    let store = Store::default();
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(store.clone())));
    handle
        .create(Spec {
            url,
            immediate: true,
            name: "pause-remove-test.bin".into(),
            ..spec()
        })
        .unwrap();
    let mut path = None;
    loop {
        match time::timeout(Duration::from_secs(5), events.recv())
            .await
            .unwrap()
            .unwrap()
        {
            Event::Changed(t) if t.state == Downloading && t.segments.downloaded() == 2 => {
                path = t.path;
                handle.pause(t.id).unwrap();
                if delete {
                    handle.delete_file(t.id, t.generation).unwrap()
                } else {
                    handle.remove(t.id).unwrap()
                }
            }
            Event::Removed(1) => {
                assert!(store.0.lock().unwrap().is_empty());
                let path = path.take().unwrap();
                if delete {
                    assert!(!std::path::Path::new(&path).exists())
                } else {
                    assert_eq!(&std::fs::read(&path).unwrap()[..2], b"ok");
                    std::fs::remove_file(path).unwrap();
                }
                release.send(()).unwrap();
                handle.create(spec()).unwrap();
            }
            Event::Created(t) if t.id == 2 => break,
            _ => {}
        }
    }
    handle.shutdown();
    job.await.unwrap();
    server.join().unwrap();
}

#[tokio::test]
async fn retry_now_requeues_without_resetting_budget() {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/retry", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        for _ in 0..4 {
            let (mut socket, _) = listener.accept().unwrap();
            let _ = BufReader::new(&socket)
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .count();
            write!(
                socket,
                "HTTP/1.1 503 Unavailable\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
            )
            .unwrap();
        }
    });
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    handle.set_retries(1).unwrap();
    handle
        .create(Spec {
            url,
            immediate: true,
            ..spec()
        })
        .unwrap();
    let mut waited = false;
    loop {
        let budget = if waited {
            Duration::from_millis(700)
        } else {
            Duration::from_secs(5)
        };
        if let Event::Changed(t) = time::timeout(budget, events.recv()).await.unwrap().unwrap() {
            match t.state {
                WaitingRetry => {
                    assert!(!waited);
                    waited = true;
                    handle.resume(t.id, false).unwrap();
                }
                Queued => {
                    assert!(waited);
                    assert_eq!(t.retries, 1);
                }
                Failed => {
                    assert!(waited);
                    assert_eq!(t.error.as_deref(), Some("exhausted:server"));
                    break;
                }
                _ => {}
            }
        }
    }
    handle.shutdown();
    job.await.unwrap();
    server.join().unwrap();
}

#[cfg(windows)]
#[tokio::test]
async fn delete_rechecks_identity_and_retains_failed_records() {
    let store = Store::default();
    let dir = std::env::temp_dir().join(format!("rainfall-delete-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut t = TaskRecord::queued(
        1,
        0,
        spec().url,
        dir.display().to_string(),
        "original.bin".into(),
    );
    transition(&mut t, Paused);
    drop(target::reserve(&mut t, "", "").unwrap());
    t.identity = Some(target::checkpoint(&t).unwrap());
    let path = t.path.clone().unwrap();
    let moved = dir.join("moved");
    store.0.lock().unwrap().push(t.clone());
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(store.clone())));
    assert!(matches!(events.recv().await, Some(Event::Loaded(_))));
    async fn outcome(events: &mut mpsc::UnboundedReceiver<Event>) -> Option<Event> {
        loop {
            let event = events.recv().await;
            if !matches!(event, Some(Event::Changed(_))) {
                return event;
            }
        }
    }
    handle.delete_file(1, t.generation + 1).unwrap();
    assert!(matches!(
        outcome(&mut events).await,
        Some(Event::Error(Fault::FileChanged))
    ));
    std::fs::rename(&path, &moved).unwrap();
    std::fs::write(&path, b"").unwrap();
    handle.delete_file(1, t.generation).unwrap();
    assert!(matches!(
        outcome(&mut events).await,
        Some(Event::Error(Fault::FileChanged))
    ));
    assert!(std::path::Path::new(&path).exists());
    assert_eq!(store.0.lock().unwrap().len(), 1);
    std::fs::remove_file(&path).unwrap();
    std::fs::rename(&moved, &path).unwrap();
    use std::os::windows::fs::OpenOptionsExt;
    let held = File::options()
        .read(true)
        .share_mode(1)
        .open(&path)
        .unwrap();
    handle.delete_file(1, t.generation).unwrap();
    assert!(matches!(
        outcome(&mut events).await,
        Some(Event::Error(Fault::DeleteFile))
    ));
    drop(held);
    handle.delete_file(1, t.generation).unwrap();
    assert!(matches!(
        outcome(&mut events).await,
        Some(Event::Removed(1))
    ));
    assert!(!std::path::Path::new(&path).exists());
    assert!(store.0.lock().unwrap().is_empty());
    handle.shutdown();
    job.await.unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[tokio::test]
async fn priority_change_preserves_paused_checkpoint() {
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    handle.create(spec()).unwrap();
    assert!(matches!(events.recv().await, Some(Event::Loaded(_))));
    let Some(Event::Created(t)) = events.recv().await else {
        panic!()
    };
    handle.set_priority(t.id, Priority::High).unwrap();
    let Some(Event::Changed(new)) = events.recv().await else {
        panic!()
    };
    assert_eq!(
        (new.priority, new.state, new.created_at, new.segments),
        (Priority::High, Paused, t.created_at, t.segments)
    );
    handle.shutdown();
    job.await.unwrap();
}

#[test]
fn replacement_does_not_transfer_trust_between_resources() {
    let mut t = TaskRecord::queued(1, 0, spec().url, spec().directory, "a".into());
    t.path = Some("a".into());
    t.final_url = Some("https://example.org/file?old".into());
    t.validator = Some("\"v1\"".into());
    for raw in [
        "https://other.org/file",
        "https://example.org/other",
        "http://example.org/file",
    ] {
        let mut candidate = t.clone();
        replace_source(&mut candidate, download_url(raw).unwrap());
        assert!(
            candidate.final_url.is_none()
                && candidate.validator.is_none()
                && requires_restart(&candidate)
        );
    }
    t.validator = Some("Wed, 21 Oct 2015 07:28:00 GMT".into());
    replace_source(
        &mut t,
        download_url("https://example.org/file?new").unwrap(),
    );
    assert!(t.final_url.is_none());
    assert!(download_url("https://user:pass@example.org/").is_none());
    assert!(download_url("file:///a").is_none());
}

#[test]
fn diagnosis_distinguishes_remote_failures() {
    for (status, code) in [
        (403, "forbidden"),
        (404, "missing"),
        (407, "proxy"),
        (429, "throttled"),
        (503, "server"),
    ] {
        assert_eq!(
            reason(&TransferError::Status(
                reqwest::StatusCode::from_u16(status).unwrap()
            )),
            code
        );
    }
    assert_eq!(reason(&TransferError::Gaps(vec![1])), "incomplete");
}

#[tokio::test]
async fn failed_preflight_warns_without_advancing_and_clears_after_removal() {
    use std::io::{BufRead, BufReader, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/large", server.local_addr().unwrap());
    // 只返回探测头；预检须在创建文件前拒绝远超可用容量的长度。
    const TOTAL: i64 = 1 << 60;
    let worker = std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut s, _) = server.accept().unwrap();
            let _ = BufReader::new(&s)
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .count();
            write!(s,"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-0/{TOTAL}\r\nContent-Length: 1\r\nETag: \"v1\"\r\nConnection: close\r\n\r\na").unwrap();
        }
    });
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    handle
        .create(Spec {
            url,
            immediate: true,
            ..spec()
        })
        .unwrap();
    time::timeout(Duration::from_secs(15), async {
        loop {
            if let Event::Changed(t) = events.recv().await.unwrap()
                && t.state == Failed
            {
                assert_eq!(t.error.as_deref(), Some("space"));
                assert_eq!(t.segments.downloaded(), 0);
                assert!(t.path.is_none());
                while handle.space_warnings().is_empty() {
                    time::sleep(Duration::from_millis(50)).await;
                }
                assert_eq!(handle.space_warnings()[0].required, TOTAL);
                handle.remove(t.id).unwrap();
                while !handle.space_warnings().is_empty() {
                    time::sleep(Duration::from_millis(50)).await;
                }
                break;
            }
        }
    })
    .await
    .unwrap();
    handle.shutdown();
    job.await.unwrap();
    worker.join().unwrap();
}
