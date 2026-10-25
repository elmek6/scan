//! Scan+: a scanning program for Windows, the Rust edition of ScanIt.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), slint::PlatformError> {
    let demo_only = std::env::args().any(|arg| arg == "--demo");
    scanplus_app::run(demo_only)
}
