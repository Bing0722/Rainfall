use std::{
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    thread,
    time::{Duration, Instant},
};
pub fn serve(
    mut stream: TcpStream,
    size: usize,
    bytes_per_second: Option<u64>,
) -> std::io::Result<()> {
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
    let (start, end) = range.unwrap_or((0, size - 1));
    if end >= size || start > end {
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
        write!(stream, "Content-Range: bytes {start}-{end}/{size}\r\n")?
    }
    write!(stream, "\r\n")?;
    if request.starts_with("HEAD") {
        return Ok(());
    }
    let clock = Instant::now();
    let mut offset = start;
    while offset <= end {
        let block = [(offset / 65536) as u8; 65536];
        let n = (end - offset + 1).min(block.len() - offset % block.len());
        stream.write_all(&block[..n])?;
        offset += n;
        if let Some(rate) = bytes_per_second {
            let elapsed = Duration::from_secs_f64((offset - start) as f64 / rate as f64);
            thread::sleep(elapsed.saturating_sub(clock.elapsed()));
        } else if range.is_none() {
            thread::sleep(Duration::from_millis(120))
        }
    }
    Ok(())
}
