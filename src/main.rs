#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() {
    let (session, controller, feed) = rainfall::start(rainfall_app::data_directory());
    rainfall_ui::run(controller, feed);
    session.shutdown();
}
