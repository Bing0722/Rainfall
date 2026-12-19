use rainfall_app::Update;
use std::{fs, path::Path};

#[tokio::test]
async fn lite_keeps_settings_tasks_and_default_downloads_in_one_directory() {
    let root = std::env::temp_dir().join(format!("rainfall lite 中文 {}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let logs = rainfall_app::logging::init(Some(&root)).unwrap();
    let downloads = root.join("Downloads");
    let (session, controller, mut feed) = rainfall::start_lite(root.clone());
    assert!(matches!(feed.receive().await, Some(Update::Loaded(rows)) if rows.is_empty()));
    assert!(downloads.is_dir());
    assert_eq!(Path::new(&controller.downloads()), downloads);
    controller
        .create("https://example.invalid/test", "", "test", false)
        .unwrap();
    assert!(
        matches!(feed.receive().await, Some(Update::Changed {row, created:true})
        if Path::new(row.path()) == downloads)
    );
    controller.configure(|p| {
        p.theme = 2;
        p.directory = Some(root.display().to_string());
    });
    assert!(session.shutdown());
    assert!(root.join("tasks.db").is_file());
    assert!(root.join("settings.json").is_file());

    let (session, controller, mut feed) = rainfall::start_lite(root.clone());
    assert!(matches!(feed.receive().await, Some(Update::Loaded(rows)) if rows.len() == 1));
    assert_eq!(controller.preferences().theme, 2);
    assert_eq!(Path::new(&controller.downloads()), root);
    controller.configure(|p| p.directory = None);
    assert_eq!(Path::new(&controller.downloads()), downloads);
    assert!(session.shutdown());
    // 守卫排空后检查跨线程事件，避免把原始地址和用户目录写进诊断文件。
    drop(logs);
    let text: String = fs::read_dir(root.join("logs"))
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    assert!(!text.contains("example.invalid") && !text.contains("rainfall lite"));
    if cfg!(debug_assertions) {
        assert!(
            text.contains("event=opened")
                && text.contains("event=task_committed")
                && text.contains("state=Paused")
        );
    } else {
        assert!(!text.contains(" INFO "));
    }
    fs::remove_dir_all(root).unwrap();
}
