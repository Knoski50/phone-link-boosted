#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod platform;

#[cfg(windows)]
fn main() {
    platform::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("MobSync Desktop runs on Windows 10 or newer.");
}
