#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() -> std::io::Result<()> {
    let directory = rainfall_app::data_directory();
    #[cfg(windows)]
    let Some(instance) = rainfall_app::instance::Instance::acquire(directory.as_deref())? else {
        return Ok(());
    };
    let (session, controller, feed) = rainfall::start(directory);
    #[cfg(windows)]
    let feed = instance.attach(feed);
    rainfall_ui::run(controller, feed);
    session.shutdown();
    Ok(())
}
