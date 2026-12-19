#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() -> std::io::Result<()> {
    let directory = if cfg!(feature = "lite") {
        let mut path = std::env::current_exe()?;
        path.pop();
        Some(path)
    } else {
        rainfall_app::data_directory()
    };
    #[cfg(windows)]
    let Some(instance) = rainfall_app::instance::Instance::acquire(directory.as_deref())? else {
        return Ok(());
    };
    // 守卫跨越运行时退出和更新接力，最后排空诊断队列。
    let _logs = rainfall_app::logging::init(directory.as_deref());
    tracing::info!(name: "started", target: "app.startup", lite = cfg!(feature = "lite"));
    // 清理上一次自更新残留的 .old 可执行文件备份与旧暂存脚本（ADR-032）。
    rainfall_app::cleanup_stale_updates(directory.as_deref());
    let (session, controller, feed) = match directory {
        Some(path) if cfg!(feature = "lite") => rainfall::start_lite(path),
        standard => rainfall::start(standard),
    };
    #[cfg(windows)]
    let feed = instance.attach(feed);
    let updater_controller = controller.clone();
    rainfall_ui::run(controller, feed);
    if !session.shutdown() {
        tracing::error!(name:"shutdown_timeout",target:"app.startup", "");
    } else {
        tracing::info!(name:"runtime_stopped",target:"app.startup", "");
    }
    // 必须在排空写入、关闭 SQLite 并释放单实例命名管道后再拉起更新接力脚本，
    // 确保新版本启动时不会撞上即将退出的旧进程管道锁（ADR-032）。
    #[cfg(windows)]
    drop(instance);
    if let Err(err) = updater_controller.apply_pending_update() {
        tracing::error!(name:"handoff_failed",target:"app.updater",os_code=err.raw_os_error());
    }
    Ok(())
}
