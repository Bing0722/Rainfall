//! Manual Windows smoke test. A paused local download in an isolated task library.
//! Resume it, pause mid-stream, then resume again. The fixture never uses APPDATA.
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};
const SIZE: usize = 16 * 1024 * 1024;

fn serve(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(&stream);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let mut range = None;
    for line in reader.lines() {
        let line = line?.to_ascii_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("range: bytes=") {
            range = value
                .split_once('-')
                .and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)));
        }
    }
    let (start, end) = range.unwrap_or((0, SIZE - 1));
    if end >= SIZE || start > end {
        return Ok(());
    }
    let status = if range.is_some() {
        "206 Partial Content"
    } else {
        "200 OK"
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nETag: \"rainfall-1\"\r\nConnection: close\r\n",
        end - start + 1
    )?;
    if range.is_some() {
        write!(stream, "Content-Range: bytes {start}-{end}/{SIZE}\r\n")?
    }
    write!(stream, "\r\n")?;
    if request.starts_with("HEAD") {
        return Ok(());
    }
    let mut offset = start;
    while offset <= end {
        let block = [(offset / 65536) as u8; 65536];
        let n = (end - offset + 1).min(block.len() - offset % block.len());
        stream.write_all(&block[..n])?;
        offset += n;
        if range.is_none() {
            thread::sleep(Duration::from_millis(120))
        }
    }
    Ok(())
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/sample.bin", listener.local_addr().unwrap());
    let dir = std::env::temp_dir().join(format!("rainfall-smoke-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    println!("URL {url}\nDirectory {}", dir.display());
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || {
                let _ = serve(stream);
            });
        }
    });
    let (session, control, feed) = rainfall::start(Some(dir.clone()));
    control
        .create(&url, dir.to_str().unwrap(), "sample.bin", false)
        .unwrap();
    rainfall_ui::run(control, feed);
    assert!(session.shutdown());
}
