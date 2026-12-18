use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

fn find_windows_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let pf86 = env::var_os("ProgramFiles(x86)").map(PathBuf::from)?;
    let kit_bin = pf86.join("Windows Kits").join("10").join("bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&kit_bin)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    versions.sort();
    versions.pop()
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/rainfall.rc");
    println!("cargo:rerun-if-changed=assets/rainfall.ico");

    let rc = find_windows_rc().unwrap_or_else(|| {
        panic!("未找到 Windows SDK 资源编译器 rc.exe，无法嵌入 Rainfall.exe 与任务栏图标")
    });
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("missing OUT_DIR"));
    let res_path = out_dir.join("rainfall.res");
    let rc_input = Path::new("assets").join("rainfall.rc");

    let status = Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_input)
        .status()
        .unwrap_or_else(|err| panic!("执行 rc.exe 失败 ({}): {err}", rc.display()));
    assert!(
        status.success(),
        "rc.exe 编译 {} 失败（退出码 {:?}）",
        rc_input.display(),
        status.code()
    );

    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}
