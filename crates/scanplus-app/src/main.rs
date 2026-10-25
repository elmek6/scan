//! Scan+: a scanning program for Windows, the Rust edition of ScanIt.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), slint::PlatformError> {
    scanplus_app::run()
}
