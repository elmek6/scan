//! The interface of Scan+. Only this crate knows Slint; everything below it is tested
//! without a window.

// the code Slint writes from `ui/main.slint` is not ours: the no-panic check of `Derle.bat` is
// for the code written by hand
#[allow(
    missing_docs,
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::print_stdout,
    clippy::dbg_macro,
    unused,
    dead_code
)]
mod ui {
    slint::include_modules!();
}

use slint::ComponentHandle;

/// Opens the main window and runs until it is closed.
pub fn run() -> Result<(), slint::PlatformError> {
    let window = ui::MainWindow::new()?;
    window.run()
}
