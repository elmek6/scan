//! The interface of Scan+. Only this crate knows Slint; everything below it is tested
//! without a window. Inside it too, `action`, `menu`, `toolbar`, `sections`, `scan`,
//! `cropbox`, `gesture`, `session`, `saving` and `store` hold the data behind the window and
//! are tested on their own; `scanjob` runs a scan off the UI thread. `slintapp` (with `icons` and `render`) is the
//! only place that touches the Slint types generated from `ui/main.slint`.

pub mod action;
mod clock;
pub mod cropbox;
pub mod gesture;
mod icons;
pub mod keep;
pub mod keymap;
pub mod menu;
pub mod placement;
pub mod printjob;
mod render;
pub mod savepage;
pub mod saving;
pub mod scan;
mod scanjob;
pub mod sections;
pub mod session;
mod slintapp;
pub mod store;
mod sysclip;
pub mod toolbar;
mod winprint;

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

pub use slintapp::run;
