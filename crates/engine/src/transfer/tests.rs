use super::*;
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    thread,
};
use tokio::runtime::Runtime;

const RUN: Run = Run {
    task_id: 7,
    generation: 3,
};

fn serve<T: Send + 'static>(
    script: impl FnOnce(TcpListener) -> T + Send + 'static,
) -> (String, thread::JoinHandle<T>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/file", listener.local_addr().unwrap());
    (url, thread::spawn(move || script(listener)))
}

fn accept(listener: &TcpListener) -> TcpStream {
    let (stream, _) = listener.accept().unwrap();
    let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
    assert!(lines.next().unwrap().starts_with("GET /file HTTP/"));
    let headers: Vec<_> = lines
        .take_while(|line| !line.is_empty())
        .map(|line| line.to_ascii_lowercase())
        .collect();
    assert!(headers.iter().any(|h| h == "accept-encoding: identity"));
    assert!(!headers.iter().any(|h| h.starts_with("range:")));
    stream
}

fn client() -> HttpClient {
    HttpClient::build(Client::builder().no_proxy()).unwrap()
}

fn download(url: &str, name: &str, expected: Option<i64>) -> (TransferReport, Vec<u8>) {
    let path = std::env::temp_dir().join(format!("rainfall-{}-{name}.bin", std::process::id()));
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    let result = Runtime::new().unwrap().block_on(async {
        let response = client().open_full(url).await.unwrap();
        assert_eq!(response.total(), expected);
        let registry = crate::metrics::Registry::default();
        let meter = registry.start(RUN);
        let (_stop, rx) = tokio::sync::oneshot::channel();
        let report = response
            .save_metered(RUN, file.try_clone().unwrap(), rx, |_| {}, &meter)
            .await
            .unwrap();
        let stats = registry.snapshot(RUN.task_id, RUN.generation).unwrap();
        assert_eq!(stats.requests, 1);
        assert_eq!(stats.peak, 1);
        assert_eq!(stats.written, report.segments.downloaded());
        report
    });
    use std::io::Seek;
    file.rewind().unwrap();
    let mut hash = Sha256::new();
    let mut buffer = vec![0; MAX_BLOCK];
    loop {
        let n = file.read(&mut buffer).unwrap();
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    drop(file);
    std::fs::remove_file(path).unwrap();
    assert_eq!(result.run, RUN);
    (result, hash.finalize().to_vec())
}

#[test]
fn full_get_matches_100_mib_source() {
    const SIZE: i64 = 100 * 1024 * 1024;
    let (url, server) = serve(|listener| {
        let mut socket = accept(&listener);
        write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: {SIZE}\r\n\r\n").unwrap();
        let mut hash = Sha256::new();
        let mut block = vec![0; MAX_BLOCK];
        for index in 0..SIZE / MAX_BLOCK as i64 {
            block.fill(index as u8);
            block[..8].copy_from_slice(&index.to_le_bytes());
            hash.update(&block);
            socket.write_all(&block).unwrap();
        }
        hash.finalize().to_vec()
    });
    let (report, hash) = download(&url, "http-large", Some(SIZE));
    report.outcome.unwrap();
    assert_eq!(report.segments.downloaded(), SIZE);
    assert_eq!(hash, server.join().unwrap());
}

#[test]
fn clean_eof_seals_length_and_preserves_raw_bytes() {
    for (headers, body, expected, bytes) in [
        (
            "Transfer-Encoding: chunked",
            "2\r\nab\r\n1\r\nc\r\n0\r\n\r\n",
            None,
            "abc",
        ),
        ("Content-Length: 0", "", Some(0), ""),
        (
            "Content-Encoding: gzip\r\nContent-Length: 3",
            "raw",
            Some(3),
            "raw",
        ),
    ] {
        let (url, server) = serve(move |listener| {
            write!(
                accept(&listener),
                "HTTP/1.1 200 OK\r\n{headers}\r\n\r\n{body}"
            )
            .unwrap();
        });
        let (report, hash) = download(&url, "http-clean", expected);
        server.join().unwrap();
        report.outcome.unwrap();
        assert_eq!(report.segments.total(), Some(bytes.len() as i64));
        assert_eq!(hash, Sha256::digest(bytes).to_vec());
    }
}

#[test]
fn broken_stream_does_not_seal_or_overreport() {
    for (headers, body, expected) in [
        ("Transfer-Encoding: chunked", "3\r\nabc\r\n", None),
        ("Content-Length: 10", "abc", Some(10)),
    ] {
        let (url, server) = serve(move |listener| {
            write!(
                accept(&listener),
                "HTTP/1.1 200 OK\r\n{headers}\r\n\r\n{body}"
            )
            .unwrap();
        });
        let (report, hash) = download(&url, "http-broken", expected);
        server.join().unwrap();
        assert!(matches!(report.outcome, Err(TransferError::Network(_))));
        assert_eq!(report.segments.total(), expected);
        assert_eq!(report.segments.downloaded(), 3);
        assert_eq!(hash, Sha256::digest(b"abc").to_vec());
    }
}

#[test]
fn rejects_unsafe_urls_and_unexpected_ranges() {
    Runtime::new().unwrap().block_on(async {
        let client = client();
        for address in ["file:///a", "ftp://localhost", "http://user:pw@localhost"] {
            assert!(matches!(
                client.open_full(address).await,
                Err(TransferError::InvalidUrl)
            ));
        }
        for status in ["206 Partial Content", "200 OK"] {
            let (url, server) = serve(move |listener| {
                write!(
                    accept(&listener),
                    "HTTP/1.1 {status}\r\nContent-Range: bytes 0-0/2\r\nContent-Length: 1\r\n\r\nx"
                )
                .unwrap();
            });
            assert!(matches!(
                client.open_full(&url).await,
                Err(TransferError::InvalidResponse
                    | TransferError::Status(StatusCode::PARTIAL_CONTENT))
            ));
            server.join().unwrap();
        }
    });
}

#[test]
fn follows_at_most_three_redirects() {
    Runtime::new().unwrap().block_on(async {
        for success in [true, false] {
            let (url, server) = serve(move |listener| {
                for step in 0..=3 {
                    let mut socket = accept(&listener);
                    if step == 3 && success {
                        write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
                    } else {
                        write!(socket, "HTTP/1.1 302 Found\r\nLocation: /file\r\nConnection: close\r\nContent-Length: 0\r\n\r\n").unwrap();
                    }
                }
            });
            let result = client().open_full(&url).await;
            if success { assert_eq!(result.unwrap().final_url().as_str(), url); }
            else { assert!(matches!(result, Err(TransferError::TooManyRedirects))); }
            server.join().unwrap();
        }
    });
}

#[test]
fn resume_rejects_full_wrong_range_changed_tag_and_416() {
    for (status, span, tag) in [
        (200, "1-2/3", "a"),
        (206, "0-1/3", "a"),
        (206, "1-2/4", "a"),
        (206, "1-2/3", "b"),
        (416, "*/3", "a"),
        (206, "1-2/3", "a"),
    ] {
        let (url, server) = serve(move |listener| {
            for step in 0..if status == 416 { 5 } else { 3 } {
                let (mut stream, _) = listener.accept().unwrap();
                let lines = BufReader::new(&stream)
                    .lines()
                    .map(Result::unwrap)
                    .take_while(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_lowercase();
                let head = match step {
                    0 | 3 => {
                        assert!(lines.starts_with("head "));
                        "200 OK\r\nContent-Length: 3".to_string()
                    }
                    1 | 4 => {
                        assert!(lines.contains("range: bytes=0-0"));
                        "206 Partial\r\nContent-Length: 1\r\nContent-Range: bytes 0-0/3\r\nETag: \"a\"".to_string()
                    }
                    _ => {
                        assert!(lines.contains("range: bytes=1-2"));
                        assert!(lines.contains("if-range: \"a\""));
                        format!(
                            "{status} Test\r\nContent-Length: 2\r\nContent-Range: bytes {span}\r\nETag: \"{tag}\""
                        )
                    }
                };
                write!(stream, "HTTP/1.1 {head}\r\nConnection: close\r\n\r\n").unwrap();
            }
        });
        let result = Runtime::new().unwrap().block_on(client().open_single(
            &url,
            Some(Resume {
                final_url: &url,
                offset: 1,
                total: 3,
                validator: "\"a\"",
            }),
        ));
        server.join().unwrap();
        if (status, span, tag) == (206, "1-2/3", "a") {
            assert_eq!(result.unwrap().offset, 1)
        } else {
            assert!(matches!(result, Err(TransferError::Restart)))
        }
    }
}

#[tokio::test]
async fn retry_after_serializes_the_host_through_body_consumption() {
    let (url, server) = serve(|listener| {
        let mut first = accept(&listener);
        write!(
            first,
            "HTTP/1.1 429 Busy\r\nRetry-After: 1\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
        )
        .unwrap();
        for _ in 0..2 {
            let mut s = accept(&listener);
            write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: close\r\n\r\na"
            )
            .unwrap();
        }
    });
    let client = client();
    assert!(
        matches!(client.open_full(&url).await,Err(TransferError::Throttled(d)) if d==Duration::from_secs(1))
    );
    assert!(matches!(
        client.open_full(&url).await,
        Err(TransferError::Throttled(_))
    ));
    tokio::time::sleep(Duration::from_millis(1050)).await;
    let first = client.open_full(&url).await.unwrap();
    assert!(
        timeout(Duration::from_millis(100), client.open_full(&url))
            .await
            .is_err()
    );
    drop(first);
    client.open_full(&url).await.unwrap();
    server.join().unwrap();
}

#[tokio::test]
async fn mirror_rewrite_and_zero_byte_fallback_record_route_trace() {
    use routing::{MirrorKind, MirrorRule};

    // 1. 镜像返回 503 时，0 字节探测期必须自动回退原站并在 RouteTrace 标明 mirror_fallback。
    let (mirror_url, mirror_srv) = serve(|listener| {
        for _ in 0..2 {
            let Ok((mut s, _)) = listener.accept() else {
                break;
            };
            let mut req = BufReader::new(&s);
            let mut line = String::new();
            let _ = req.read_line(&mut line);
            for l in req.lines().map_while(Result::ok) {
                if l.is_empty() {
                    break;
                }
            }
            let _ = write!(
                s,
                "HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
        }
    });
    let (origin_url, origin_srv) = serve(|listener| {
        for _ in 0..3 {
            let Ok((mut s, _)) = listener.accept() else {
                break;
            };
            let mut req = BufReader::new(&s);
            let mut first = String::new();
            let _ = req.read_line(&mut first);
            let mut has_range = false;
            for l in req.lines().map_while(Result::ok) {
                if l.is_empty() {
                    break;
                }
                if l.to_ascii_lowercase().starts_with("range:") {
                    has_range = true;
                }
            }
            if first.starts_with("HEAD ") {
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n"
                );
            } else if has_range {
                let _ = write!(
                    s,
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-0/4\r\nContent-Length: 1\r\nETag: \"v1\"\r\nConnection: close\r\n\r\na"
                );
            } else {
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nabcd"
                );
                break;
            }
        }
    });

    let mirror_parsed = Url::parse(&mirror_url).unwrap();
    let mirror_target = format!(
        "http://{}:{}",
        mirror_parsed.host_str().unwrap(),
        mirror_parsed.port().unwrap()
    );
    let policy = NetworkPolicy {
        proxy_mode: ProxyMode::Direct,
        mirrors: vec![MirrorRule {
            name: "测试镜像".into(),
            enabled: true,
            match_hosts: vec!["127.0.0.1".into()],
            path_prefixes: Vec::new(),
            kind: MirrorKind::ReplaceHost,
            target: mirror_target,
        }],
        ..NetworkPolicy::default()
    };
    let client = HttpClient::with_policy(policy).unwrap();
    let mut task = rainfall_domain::TaskRecord::queued(
        1,
        0,
        origin_url.clone(),
        "D:/".into(),
        "fallback.bin".into(),
    );
    let (_prepared, _, _) = client.prepare(&mut task, 4).await.unwrap();
    let trace = task.route.expect("回退原站后应记录完整路线追踪");
    assert!(trace.mirror_fallback);
    assert_eq!(trace.mirror_name, None);
    assert_eq!(trace.source_url, None);
    assert_eq!(trace.transport, RouteTransport::Direct);
    origin_srv.join().unwrap();
    mirror_srv.join().unwrap();

    // 2. 镜像正常响应时直接命中镜像并锁定 source_url。
    let (ok_mirror_url, ok_mirror_srv) = serve(|listener| {
        for _ in 0..3 {
            let Ok((mut s, _)) = listener.accept() else {
                break;
            };
            let mut req = BufReader::new(&s);
            let mut first = String::new();
            let _ = req.read_line(&mut first);
            let mut has_range = false;
            for l in req.lines().map_while(Result::ok) {
                if l.is_empty() {
                    break;
                }
                if l.to_ascii_lowercase().starts_with("range:") {
                    has_range = true;
                }
            }
            if first.starts_with("HEAD ") {
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nETag: \"m1\"\r\nConnection: close\r\n\r\n"
                );
            } else if has_range {
                let _ = write!(
                    s,
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-0/4\r\nContent-Length: 1\r\nETag: \"m1\"\r\nConnection: close\r\n\r\nz"
                );
            } else {
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nETag: \"m1\"\r\nConnection: close\r\n\r\nzxyz"
                );
                break;
            }
        }
    });
    let ok_parsed = Url::parse(&ok_mirror_url).unwrap();
    let ok_target = format!(
        "http://{}:{}",
        ok_parsed.host_str().unwrap(),
        ok_parsed.port().unwrap()
    );
    client
        .set_network_policy(NetworkPolicy {
            proxy_mode: ProxyMode::Direct,
            mirrors: vec![MirrorRule {
                name: "高速镜像".into(),
                enabled: true,
                match_hosts: vec!["127.0.0.1".into()],
                path_prefixes: Vec::new(),
                kind: MirrorKind::ReplaceHost,
                target: ok_target,
            }],
            ..NetworkPolicy::default()
        })
        .unwrap();
    let mut task2 = rainfall_domain::TaskRecord::queued(
        2,
        0,
        "http://127.0.0.1:9/file".into(),
        "D:/".into(),
        "mirrored.bin".into(),
    );
    let (_prepared2, _, _) = client.prepare(&mut task2, 4).await.unwrap();
    let trace2 = task2.route.expect("命中镜像应记录路线追踪");
    assert!(!trace2.mirror_fallback);
    assert_eq!(trace2.mirror_name.as_deref(), Some("高速镜像"));
    assert_eq!(trace2.source_url.as_deref(), Some(ok_mirror_url.as_str()));
    ok_mirror_srv.join().unwrap();
}
