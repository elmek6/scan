//! Pictures (grey, colour, one bit) and the image operations of the Python edition, written to
//! give the same pixels as Pillow: levels, tone curve, blur, sharpen, threshold, turning,
//! fine rotation, resizing, automatic crop, the demo test sheet. No outside crates.

mod apply;
mod crop;
mod demo;
mod draw;
mod filters;
mod geometry;
mod image;

pub use apply::apply;
pub use crop::{auto_crop, crop_preview, from_preview};
pub use demo::render_sheet;
pub use draw::{Mark, burn_rulers, draw_marks};
pub use filters::{gaussian_blur, unsharp_mask};
pub use geometry::{angled, resized_lanczos};
pub use image::{ColorSpace, Picture};
