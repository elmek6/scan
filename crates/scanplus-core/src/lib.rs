//! The window-free core of Scan+: the scan model (areas in mm, requests, colour modes), rulers,
//! the rules of a scanning session and of output file names. No outside crates.

pub mod model;
pub mod output;
pub mod process;
pub mod rulers;
pub mod session;

pub use model::{
    BackendKind, Capabilities, ColorMode, DeviceInfo, MM_PER_INCH, Rect, ScanRequest, Source,
    dpi_text,
};
pub use output::{FileType, OutputOptions, TiffCompression, file_paths, free_path, next_path};
pub use process::{
    Adjustments, CLOCKWISE, ColorBalance, Rotation, Sharpen, angled_point, angled_size,
    clip_points, flipped_upside_down, normal_angle, oriented, reangled, stretch, tone_curve,
    turn_to, turned_left, turned_right, unangled_point,
};
pub use rulers::{MIN_LENGTH_MM, Ruler, RulerKind, Turn, band_px};
pub use session::{ScanSettings, Timestamp, estimated_size, stamp_name};
