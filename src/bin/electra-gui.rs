#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
#[path = "../desktop/linux.rs"]
mod platform;
#[cfg(target_os = "windows")]
#[path = "../desktop/windows.rs"]
mod platform;
#[path = "../desktop/shared.rs"]
mod shared;

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn main() -> std::process::ExitCode {
    platform::run(std::env::args_os().nth(1).map(std::path::PathBuf::from))
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn main() -> std::process::ExitCode {
    eprintln!("Electra desktop is available for Linux and Windows");
    std::process::ExitCode::FAILURE
}
