//! 独立测试进程隔离全局订阅器与 panic 钩子。
#[test]
fn panic_payload_stays_out_of_file() {
    let root = std::env::temp_dir().join(format!("rainfall-panic-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let guard = rainfall_app::logging::init(Some(&root)).unwrap();
    assert!(
        std::thread::spawn(|| panic!("private-test-payload"))
            .join()
            .is_err()
    );
    drop(guard);
    let logs = std::fs::read_dir(root.join("logs"))
        .unwrap()
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect::<String>();
    std::fs::remove_dir_all(root).unwrap();
    assert!(logs.contains("event=panic") && logs.contains("thread_id=") && logs.contains("line="));
    assert!(!logs.contains("private-test-payload"));
}
