use rainfall_engine::scheduler::{
    Event, Fault, Spec, TaskRecord, TaskState::*, TaskStore, channels,
};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};
use tokio::time::timeout;

const PART: usize = 8 * 1024 * 1024;
const SIZE: usize = 4 * PART;
const PREFIX: usize = 256 * 1024;

#[derive(Default)]
struct Store(Vec<TaskRecord>);
impl TaskStore for Store {
    fn load(&mut self) -> Result<Vec<TaskRecord>, Fault> {
        Ok(self.0.clone())
    }
    fn save(&mut self, tasks: &[TaskRecord]) -> Result<(), Fault> {
        self.0 = tasks.to_vec();
        Ok(())
    }
    fn clean_exit(&mut self, _: i64) -> Result<(), Fault> {
        Ok(())
    }
}

fn source() -> Vec<u8> {
    (0..SIZE)
        .map(|i| (i ^ (i >> 8) ^ (i >> 16) ^ (i >> 23)) as u8)
        .collect()
}

fn accept(listener: &TcpListener) -> (TcpStream, String) {
    let (socket, _) = listener.accept().unwrap();
    let headers = BufReader::new(&socket)
        .lines()
        .map(Result::unwrap)
        .take_while(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
    assert!(headers.contains("accept-encoding: identity"));
    (socket, headers)
}

fn head(socket: &mut TcpStream) {
    write!(
        socket,
        "HTTP/1.1 200 OK\r\nContent-Length: {SIZE}\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
}

fn partial(socket: &mut TcpStream, start: usize, end: usize) {
    write!(socket,"HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{}/{SIZE}\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n",end-start,end-1).unwrap();
}

fn probe(listener: &TcpListener) {
    let (mut s, h) = accept(listener);
    assert!(h.starts_with("head "));
    head(&mut s);
    drop(s);
    let (mut s, h) = accept(listener);
    assert!(h.contains("range: bytes=0-0"));
    partial(&mut s, 0, 1);
    let _ = s.write_all(&[0]);
}

fn range(listener: &TcpListener) -> (TcpStream, usize, usize) {
    let (s, h) = accept(listener);
    assert!(h.contains("if-range: \"v1\""));
    let (start, last) = h
        .lines()
        .find_map(|l| l.strip_prefix("range: bytes="))
        .unwrap()
        .split_once('-')
        .unwrap();
    (
        s,
        start.parse().unwrap(),
        last.parse::<usize>().unwrap() + 1,
    )
}

fn setup(name: &str) -> (TcpListener, Spec) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let dir = std::env::temp_dir().join(format!(
        "rainfall-{name}-{}-{}",
        std::process::id(),
        listener.local_addr().unwrap().port()
    ));
    fs::create_dir(&dir).unwrap();
    let url = format!("http://{}/sample", listener.local_addr().unwrap());
    (
        listener,
        Spec {
            url,
            directory: dir.display().to_string(),
            name: "sample.bin".into(),
            immediate: true,
        },
    )
}

async fn next(events: &mut tokio::sync::mpsc::UnboundedReceiver<Event>) -> TaskRecord {
    loop {
        match timeout(Duration::from_secs(20), events.recv())
            .await
            .unwrap()
            .unwrap()
        {
            Event::Changed(t) => {
                assert_ne!(t.state, Failed, "{t:?}");
                return t;
            }
            Event::Error(e) => panic!("{e}"),
            _ => {}
        }
    }
}

fn verify(t: TaskRecord, bytes: Vec<u8>) {
    assert_eq!(t.segments.downloaded(), SIZE as i64);
    let path = t.path.unwrap();
    assert_eq!(fs::read(&path).unwrap(), bytes);
    fs::remove_file(path).unwrap();
    fs::remove_dir(t.directory).unwrap();
}

#[tokio::test]
async fn four_readers_pause_then_restore_only_unfinished_ranges() {
    restore_ranges(false).await;
}

#[tokio::test]
async fn renewed_signed_url_resumes_only_unfinished_ranges() {
    restore_ranges(true).await;
}

async fn restore_ranges(renew: bool) {
    let (listener, spec) = setup("checkpoint");
    let server = thread::spawn(move || {
        let bytes = source();
        probe(&listener);
        // No response until all four conditional requests are in flight.
        let mut sockets: Vec<_> = (0..4).map(|_| range(&listener)).collect();
        sockets.sort_by_key(|r| r.1);
        for (i, (s, start, end)) in sockets.iter_mut().enumerate() {
            assert_eq!((*start, *end), (i * PART, (i + 1) * PART));
            partial(s, *start, *end);
            let n = if i == 1 { PART } else { PREFIX };
            s.write_all(&bytes[*start..*start + n]).unwrap();
        }
        if renew {
            // 换链后首个探测必须使用新地址，不能被持久化路线覆盖回失效链接。
            let (mut s, h) = accept(&listener);
            assert!(h.starts_with("head /sample?renewed=1 "));
            head(&mut s);
            drop(s);
            let (mut s, h) = accept(&listener);
            assert!(h.starts_with("get /sample?renewed=1 "));
            partial(&mut s, 0, 1);
            s.write_all(&[0]).unwrap();
        } else {
            probe(&listener);
        }
        drop(sockets);
        let mut starts = Vec::new();
        for _ in 0..3 {
            let (mut s, start, end) = range(&listener);
            starts.push(start);
            assert_eq!(end, start - PREFIX + PART);
            partial(&mut s, start, end);
            s.write_all(&bytes[start..end]).unwrap();
        }
        starts.sort();
        assert_eq!(starts, [PREFIX, 2 * PART + PREFIX, 3 * PART + PREFIX]);
        bytes
    });
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    handle.create(spec).unwrap();
    let paused = loop {
        let t = next(&mut events).await;
        if t.state == Downloading && t.segments.downloaded() == (PART + 3 * PREFIX) as i64 {
            handle.pause(t.id).unwrap()
        }
        if t.state == Paused {
            break t;
        }
    };
    handle.shutdown();
    job.await.unwrap();
    let (handle, inbox, mut events) = channels();
    if renew {
        handle
            .replace_url(
                paused.id,
                (paused.generation, paused.sequence),
                &format!("{}?renewed=1", paused.url),
            )
            .unwrap();
    }
    handle.resume(paused.id, false).unwrap();
    let job = tokio::spawn(inbox.run_with_limit(Ok(Store(vec![paused])), 1));
    loop {
        let t = next(&mut events).await;
        if t.state == Completed {
            assert_eq!(t.segments.rows().len(), 4);
            verify(t, server.join().unwrap());
            break;
        }
    }
    handle.shutdown();
    job.await.unwrap();
}

#[tokio::test]
async fn retry_only_missing_suffix() {
    let (listener, spec) = setup("gap");
    let server = thread::spawn(move || {
        let bytes = source();
        probe(&listener);
        let mut requests = Vec::new();
        for i in 0..5 {
            if i == 4 {
                probe(&listener)
            }
            let (mut s, start, end) = range(&listener);
            requests.push((start, end));
            partial(&mut s, start, end);
            let until = if start == 2 * PART {
                start + PREFIX
            } else {
                end
            };
            s.write_all(&bytes[start..until]).unwrap();
        }
        requests.sort();
        assert_eq!(
            requests,
            [
                (0, PART),
                (PART, 2 * PART),
                (2 * PART, 3 * PART),
                (2 * PART + PREFIX, 3 * PART),
                (3 * PART, SIZE)
            ]
        );
        bytes
    });
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    handle.create(spec).unwrap();
    loop {
        let t = next(&mut events).await;
        if t.state == Completed {
            verify(t, server.join().unwrap());
            break;
        }
    }
    handle.shutdown();
    job.await.unwrap();
}

#[tokio::test]
async fn repeated_416_reprobes_once_and_stops_stalled_siblings() {
    let (listener, spec) = setup("416");
    let server = thread::spawn(move || {
        probe(&listener);
        let mut sockets: Vec<_> = (0..4).map(|_| range(&listener)).collect();
        let (mut socket, start, end) = sockets.pop().unwrap();
        let reject = |s: &mut TcpStream| {
            write!(s,"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{SIZE}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap()
        };
        reject(&mut socket);
        probe(&listener);
        let (mut s, a, b) = range(&listener);
        assert_eq!((a, b), (start, end));
        reject(&mut s);
        // All original producers must exit even though the other headers never arrived.
        for (mut sibling, _, _) in sockets {
            use std::io::Read;
            sibling
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            match sibling.read(&mut [0]) {
                Ok(0) => {}
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {}
                other => panic!("unexpected socket state: {other:?}"),
            }
        }
    });
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run(Ok(Store::default())));
    handle.create(spec).unwrap();
    loop {
        if let Event::Changed(t) = timeout(Duration::from_secs(10), events.recv())
            .await
            .unwrap()
            .unwrap()
        {
            assert_ne!(t.state, Completed);
            if t.state == Failed {
                assert_eq!(t.error.as_deref(), Some("restart"));
                assert_eq!(t.segments.downloaded(), 0);
                fs::remove_file(t.path.unwrap()).unwrap();
                fs::remove_dir(t.directory).unwrap();
                break;
            }
        }
    }
    handle.shutdown();
    job.await.unwrap();
    server.join().unwrap();
}

fn send_body(socket: &mut TcpStream, data: &[u8], paced: bool) {
    if !paced {
        socket.write_all(data).unwrap();
        return;
    }
    let start = std::time::Instant::now();
    for (i, block) in data.chunks(PREFIX).enumerate() {
        let deadline = start + Duration::from_secs_f64((i + 1) as f64 / 128.0);
        thread::sleep(deadline.saturating_duration_since(std::time::Instant::now()));
        socket.write_all(block).unwrap();
    }
}

fn bench_server(listener: TcpListener, bytes: Vec<u8>, paced: bool) {
    for round in 0..10 {
        probe(&listener);
        if round % 2 == 0 {
            let (mut socket, h) = accept(&listener);
            assert!(!h.contains("range:"));
            head(&mut socket);
            send_body(&mut socket, &bytes, paced);
        } else {
            thread::scope(|scope| {
                for _ in 0..4 {
                    let (mut socket, start, end) = range(&listener);
                    let data = &bytes[start..end];
                    scope.spawn(move || {
                        partial(&mut socket, start, end);
                        send_body(&mut socket, data, paced);
                    });
                }
            });
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "ten timed downloads, optionally against a dedicated LAN server"]
async fn throughput() {
    compare(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "ten paced loopback downloads"]
async fn paced_comparison() {
    compare(true).await;
}

async fn compare(paced: bool) {
    use sha2::{Digest, Sha256};
    use std::time::Instant;
    let (listener, mut spec) = setup("benchmark");
    let external = if paced {
        None
    } else {
        std::env::var("RAINFALL_BENCH_URL").ok()
    };
    let (digest, server) = if let Some(url) = external {
        spec.url = url;
        let digest = std::env::var("RAINFALL_BENCH_SHA256")
            .unwrap()
            .to_ascii_lowercase();
        assert_eq!(digest.len(), 64);
        (
            digest
                .as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u8::from_str_radix(std::str::from_utf8(b).unwrap(), 16).unwrap())
                .collect::<Vec<_>>(),
            None,
        )
    } else {
        assert!(paced || std::env::var_os("RAINFALL_BENCH_SHA256").is_none());
        let bytes = source();
        (
            Sha256::digest(&bytes).to_vec(),
            Some(thread::spawn(move || bench_server(listener, bytes, paced))),
        )
    };
    let mut rates = [Vec::new(), Vec::new()];
    let mut identity = None;
    for round in 0..5 {
        for (index, limit) in [1, 4].into_iter().enumerate() {
            let (handle, inbox, mut events) = channels();
            let job = tokio::spawn(inbox.run_with_limit(Ok(Store::default()), limit));
            assert!(matches!(events.recv().await, Some(Event::Loaded(_))));
            let start = Instant::now();
            handle.create(spec.clone()).unwrap();
            let task = loop {
                let t = next(&mut events).await;
                if t.state == Completed {
                    break t;
                }
            };
            let elapsed = start.elapsed().as_secs_f64();
            handle.shutdown();
            job.await.unwrap();
            assert_eq!(task.segments.rows().len(), limit as usize);
            let size = task.segments.downloaded();
            let key = (task.final_url.unwrap(), task.validator.unwrap(), size);
            assert!(
                identity.get_or_insert(key.clone()) == &key,
                "source changed"
            );
            let path = task.path.unwrap();
            let mut file = fs::File::open(&path).unwrap();
            let mut hash = Sha256::new();
            use std::io::Read;
            assert_eq!(file.metadata().unwrap().len(), size as u64);
            let mut buf = vec![0; PREFIX];
            loop {
                let n = file.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                hash.update(&buf[..n]);
            }
            drop(file);
            fs::remove_file(path).unwrap();
            assert_eq!(hash.finalize().to_vec(), digest);
            let rate = size as f64 * 8.0 / elapsed / 1e6;
            rates[index].push(rate);
            println!(
                "round={} segments={limit} bytes={size} seconds={elapsed:.4} Mbit/s={rate:.2}",
                round + 1
            );
        }
    }
    fs::remove_dir(spec.directory).unwrap();
    for samples in &mut rates {
        samples.sort_by(f64::total_cmp)
    }
    let [one, four] = rates.map(|s| s[2]);
    println!(
        "median Mbit/s single={one:.2} four={four:.2} ratio={:.3}",
        four / one
    );
    if let Some(server) = server {
        server.join().unwrap()
    } else {
        assert!(four >= 850.0, "below 85% of 1 Gbit/s")
    }
}

#[tokio::test]
async fn dynamic_windows_keep_two_checkpoint_rows() {
    let (listener, spec) = setup("windows");
    let server = thread::spawn(move || {
        let bytes = source();
        probe(&listener);
        let mut requests = Vec::new();
        for _ in 0..4 {
            let (mut s, start, end) = range(&listener);
            requests.push((start, end));
            partial(&mut s, start, end);
            s.write_all(&bytes[start..end]).unwrap();
        }
        requests.sort();
        assert_eq!(
            requests,
            (0..4)
                .map(|i| (i * PART, (i + 1) * PART))
                .collect::<Vec<_>>()
        );
        bytes
    });
    let (handle, inbox, mut events) = channels();
    let job = tokio::spawn(inbox.run_with_limit(Ok(Store::default()), 2));
    handle.create(spec).unwrap();
    loop {
        let t = next(&mut events).await;
        if t.state == Completed {
            assert_eq!(t.segments.rows().len(), 2);
            let stats = handle.transfer_stats(t.id, t.generation).unwrap();
            assert_eq!(stats.written, SIZE as i64);
            assert_eq!(stats.requests, 4);
            assert!((1..=2).contains(&stats.peak));
            assert!(stats.average > 0 && !stats.network.is_zero() && !stats.writer.is_zero());
            verify(t, server.join().unwrap());
            break;
        }
    }
    handle.shutdown();
    job.await.unwrap();
}
