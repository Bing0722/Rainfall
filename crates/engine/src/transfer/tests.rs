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
        response.save(RUN, file.try_clone().unwrap()).await.unwrap()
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
