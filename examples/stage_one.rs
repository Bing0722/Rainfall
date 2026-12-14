//! Manual Windows smoke test. A paused local download in an isolated task library.
//! Resume it, pause mid-stream, then resume again. The fixture never uses APPDATA.
mod support;
use std::{net::TcpListener, thread};
const SIZE: usize = 16 * 1024 * 1024;
fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/sample.bin", listener.local_addr().unwrap());
    let dir = std::env::temp_dir().join(format!("rainfall-smoke-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    println!("URL {url}\nDirectory {}", dir.display());
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || {
                let _ = support::serve(stream, SIZE, None);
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
