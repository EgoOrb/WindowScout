#![cfg_attr(windows, windows_subsystem = "windows")]
mod engine;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod platform;
#[cfg(any(windows, target_os = "macos"))]
fn main() {
    platform::run()
}
#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("WindowScout requires a native desktop backend for this OS.")
}
