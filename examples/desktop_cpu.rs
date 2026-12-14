//! Run with scripts/desktop-cpu.ps1 from a fresh measurement directory.
mod support;
use std::{
    fs,
    io::Read,
    net::TcpListener,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const SIZE: usize = 1 << 30;

fn wait_for(marker: &str) {
    let start = Instant::now();
    while !Path::new(marker).exists() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "missing {marker}"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap();
    if mode == "limited" || mode == "unlimited" {
        let rate = (mode == "limited").then_some(31_250_000);
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        fs::write("port", server.local_addr().unwrap().port().to_string()).unwrap();
        for stream in server.incoming().flatten() {
            thread::spawn(move || {
                let _ = support::serve(stream, SIZE, rate);
            });
        }
        return;
    }
    assert_eq!(mode, "client");
    let dir = std::env::current_dir().unwrap().join("fixture");
    fs::create_dir(&dir).unwrap();
    let (session, control, feed) = rainfall::start(Some(dir.clone()));
    let submit = control.clone();
    let folder = dir.clone();
    let worker = thread::spawn(move || {
        let port: u16 = fs::read_to_string("port").unwrap().parse().unwrap();
        wait_for("go");
        submit
            .create(
                &format!("http://127.0.0.1:{port}/sample.bin"),
                folder.to_str().unwrap(),
                "sample.bin",
                true,
            )
            .unwrap();
    });
    rainfall_ui::run_transfer_probe(control, feed);
    fs::write("done", []).unwrap();
    wait_for("verify");
    worker.join().unwrap();
    assert!(session.shutdown());
    let tasks = rainfall_storage::TaskRepository::open_directory(&dir)
        .unwrap()
        .load()
        .unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].state, rainfall_app::TaskState::Completed);
    assert_eq!(tasks[0].segments.rows().len(), 4);
    let path = dir.join("sample.bin");
    let mut file = fs::File::open(&path).unwrap();
    assert_eq!(file.metadata().unwrap().len(), SIZE as u64);
    let mut buf = [0; 65536];
    for i in 0..SIZE / buf.len() {
        file.read_exact(&mut buf).unwrap();
        assert!(buf.iter().all(|b| *b == i as u8), "bad block {i}");
    }
    drop(file);
    fs::remove_file(path).unwrap();
}
