//! The interface of Scan+. Only this crate knows iced; everything below it is tested without a
//! window. Inside it too, `action`, `menu`, `toolbar`, `sections`, `scan`, `cropbox`, `gesture`,
//! `pane`, `session`, `saving` and `store` hold the data behind the window and are tested on
//! their own; `scanjob` runs a scan off the window's thread. `window` is what is shown as plain
//! data, `desk` and `events` are what the window does, the `*view` modules and `popups` draw it,
//! and `app` runs it.

pub mod action;
mod app;
mod cardview;
mod clock;
pub mod cropbox;
mod desk;
mod escape;
mod events;
pub mod gesture;
#[cfg(test)]
mod headless;
mod icons;
pub mod keep;
pub mod keymap;
mod later;
mod look;
pub mod menu;
pub mod pane;
mod paneview;
pub mod placement;
mod popups;
pub mod printjob;
mod printview;
mod render;
pub mod savepage;
mod saveview;
pub mod saving;
pub mod scan;
mod scanjob;
pub mod sections;
pub mod session;
pub mod sheetview;
mod sideview;
pub mod store;
mod sysclip;
pub mod toolbar;
mod widgets;
mod window;
mod winprint;

pub use app::run;
