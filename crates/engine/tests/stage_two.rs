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
        probe(&listener);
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
        for _ in 0..5 {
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
