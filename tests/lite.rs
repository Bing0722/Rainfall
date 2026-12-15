use rainfall_app::Update;
use std::{fs, path::Path};

#[tokio::test]
async fn lite_keeps_settings_tasks_and_default_downloads_in_one_directory() {
    let root = std::env::temp_dir().join(format!("rainfall lite 中文 {}", std::process::id()));
    fs::create_dir(&root).unwrap();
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
    fs::remove_dir_all(root).unwrap();
}
