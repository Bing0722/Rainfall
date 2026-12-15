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
    let (session, controller, feed) = match directory {
        Some(path) if cfg!(feature = "lite") => rainfall::start_lite(path),
        standard => rainfall::start(standard),
    };
    #[cfg(windows)]
    let feed = instance.attach(feed);
    rainfall_ui::run(controller, feed);
    session.shutdown();
    Ok(())
}
