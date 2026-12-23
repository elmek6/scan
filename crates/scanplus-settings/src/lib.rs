//! Typed keys of the user's settings, stored under the names the Python edition used, so its
//! settings can be taken over. No outside crates.

/// A typed setting key with its stable stored name and declaration order.
pub trait SettingKey: Copy + Sized + 'static {
    /// Every key in the same order as the Python enum.
    const ALL: &'static [Self];

    /// Return the exact name used to store this key.
    fn stored_name(self) -> &'static str;
}

/// A value enum that can be parsed from its Python member name.
pub trait SettingValue: Sized {
    /// Parse a case-sensitive enum member name.
    fn from_name(name: &str) -> Option<Self>;
}

/// Main-window setting keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Setting {
    /// Main-window geometry.
    Geometry,
    /// Three-pane splitter state.
    Splitter3,
    /// Selected scanner device.
    Device,
    /// Selected scanner source.
    Source,
    /// Selected color mode.
    Mode,
    /// Preview resolution.
    PreviewResolution,
    /// Scan resolution.
    ScanResolution,
    /// Whether a prescan covers the full scanner bed.
    FullScan,
    /// Whether the last resolution is remembered.
    RememberResolution,
    /// Expanded settings sections.
    OpenSections,
    /// Last-used output folder.
    Folder,
    /// JPEG quality.
    JpegQuality,
    /// TIFF compression.
    TiffCompression,
    /// Selected save choice.
    SaveChoice,
    /// Percentage used for new rulers.
    RulerPercent,
}

impl SettingKey for Setting {
    const ALL: &'static [Self] = &[
        Self::Geometry,
        Self::Splitter3,
        Self::Device,
        Self::Source,
        Self::Mode,
        Self::PreviewResolution,
        Self::ScanResolution,
        Self::FullScan,
        Self::RememberResolution,
        Self::OpenSections,
        Self::Folder,
        Self::JpegQuality,
        Self::TiffCompression,
        Self::SaveChoice,
        Self::RulerPercent,
    ];

    fn stored_name(self) -> &'static str {
        match self {
            Self::Geometry => "geometry",
            Self::Splitter3 => "splitter3",
            Self::Device => "device",
            Self::Source => "source",
            Self::Mode => "mode",
            Self::PreviewResolution => "previewResolution",
            Self::ScanResolution => "scanResolution",
            Self::FullScan => "fullScan",
            Self::RememberResolution => "rememberResolution",
            Self::OpenSections => "openSections",
            Self::Folder => "folder",
            Self::JpegQuality => "jpegQuality",
            Self::TiffCompression => "tiffCompression",
            Self::SaveChoice => "saveChoice",
            Self::RulerPercent => "rulerPercent",
        }
    }
}

/// Filter and color correction setting keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdjustSetting {
    /// Automatically set levels.
    AutoLevels,
    /// Black clipping threshold.
    BlackClip,
    /// White clipping threshold.
    WhiteClip,
    /// Color balance mode.
    Balance,
    /// Brightness adjustment.
    Brightness,
    /// Contrast adjustment.
    Contrast,
    /// Gamma adjustment.
    Gamma,
    /// Descreen filter.
    Descreen,
    /// Sharpen filter.
    Sharpen,
    /// Black-and-white threshold.
    Threshold,
    /// Rotation.
    Rotation,
    /// Mirror image.
    Mirror,
    /// Invert image.
    Invert,
}

impl SettingKey for AdjustSetting {
    const ALL: &'static [Self] = &[
        Self::AutoLevels,
        Self::BlackClip,
        Self::WhiteClip,
        Self::Balance,
        Self::Brightness,
        Self::Contrast,
        Self::Gamma,
        Self::Descreen,
        Self::Sharpen,
        Self::Threshold,
        Self::Rotation,
        Self::Mirror,
        Self::Invert,
    ];

    fn stored_name(self) -> &'static str {
        match self {
            Self::AutoLevels => "adjust/auto_levels",
            Self::BlackClip => "adjust/black_clip",
            Self::WhiteClip => "adjust/white_clip",
            Self::Balance => "adjust/balance",
            Self::Brightness => "adjust/brightness",
            Self::Contrast => "adjust/contrast",
            Self::Gamma => "adjust/gamma",
            Self::Descreen => "adjust/descreen",
            Self::Sharpen => "adjust/sharpen",
            Self::Threshold => "adjust/threshold",
            Self::Rotation => "adjust/rotation",
            Self::Mirror => "adjust/mirror",
            Self::Invert => "adjust/invert",
        }
    }
}

/// Print-dialog setting keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrintSetting {
    /// Selected printer.
    Printer,
    /// Print arrangement.
    Arrange,
    /// Page rotation.
    Rotate,
    /// Print resolution.
    Resolution,
    /// Content to print.
    What,
    /// Page scaling mode.
    PageScaling,
    /// Whether page order is reversed.
    Reverse,
    /// Whether copies are collated.
    Collate,
    /// Whether pages are rotated to fit.
    AutoRotate,
    /// Whether pages are centered.
    AutoCenter,
    /// Manual horizontal position.
    PositionX,
    /// Manual vertical position.
    PositionY,
    /// All, odd or even scans (Scan+ only: ScanIt has no such choice).
    Subset,
}

impl SettingKey for PrintSetting {
    const ALL: &'static [Self] = &[
        Self::Printer,
        Self::Arrange,
        Self::Rotate,
        Self::Resolution,
        Self::What,
        Self::PageScaling,
        Self::Reverse,
        Self::Collate,
        Self::AutoRotate,
        Self::AutoCenter,
        Self::PositionX,
        Self::PositionY,
        Self::Subset,
    ];

    fn stored_name(self) -> &'static str {
        match self {
            Self::Printer => "print/printer",
            Self::Arrange => "print/arrange",
            Self::Rotate => "print/rotate",
            Self::Resolution => "print/resolution",
            Self::What => "print/what",
            Self::PageScaling => "print/page_scaling",
            Self::Reverse => "print/reverse",
            Self::Collate => "print/collate",
            Self::AutoRotate => "print/auto_rotate",
            Self::AutoCenter => "print/auto_center",
            Self::PositionX => "print/position_x",
            Self::PositionY => "print/position_y",
            Self::Subset => "print/subset",
        }
    }
}

/// Read a stored yes/no value, using the default only when no value exists.
pub fn get_flag(value: Option<&str>, default: bool) -> bool {
    match value {
        Some("1") => true,
        Some(value) => value.eq_ignore_ascii_case("true"),
        None => default,
    }
}

/// Read a stored integer, returning the default if it is missing or invalid.
pub fn get_int(value: Option<&str>, default: i32) -> i32 {
    value
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(default)
}

/// Read a stored floating-point number, returning the default if it is missing or invalid.
pub fn get_float(value: Option<&str>, default: f64) -> f64 {
    value
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(default)
}

/// Read a stored enum member name, returning the default if it is missing or unknown.
pub fn get_enum<T: SettingValue>(value: Option<&str>, default: T) -> T {
    value.and_then(T::from_name).unwrap_or(default)
}
