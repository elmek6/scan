//! Scan settings and scanner descriptions shared by the scanner backends, image processing and
//! the UI. Lengths are in millimetres, resolutions in dots per inch.

/// Millimetres per inch, used to convert between mm and pixels at a given dpi.
pub const MM_PER_INCH: f64 = 25.4;

/// A resolution as shown to the user: `300` or `147.6`.
#[must_use]
pub fn dpi_text(dpi: f64) -> String {
    let text = format!("{dpi:.1}");
    let text = text.trim_end_matches('0');
    text.trim_end_matches('.').to_owned()
}

/// How a scan's pixels are produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorMode {
    /// Full colour (RGB).
    Color,
    /// Grayscale.
    Gray,
    /// One bit per pixel, black or white.
    BlackWhite,
}

impl ColorMode {
    /// The name shown to the user.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Color => "Color",
            Self::Gray => "Gray",
            Self::BlackWhite => "Black and white",
        }
    }

    /// Uncompressed storage per pixel.
    #[must_use]
    pub fn bytes_per_pixel(self) -> f64 {
        match self {
            Self::Color => 3.0,
            Self::Gray => 1.0,
            Self::BlackWhite => 0.125,
        }
    }
}

/// How a scanner is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackendKind {
    /// Directly over USB (the Canon protocol).
    Usb,
    /// Windows Image Acquisition.
    Wia,
    /// The built-in test sheet.
    Demo,
}

impl BackendKind {
    /// The name shown to the user.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Usb => "USB",
            Self::Wia => "WIA",
            Self::Demo => "Demo",
        }
    }
}

/// Where on the scanner a scan is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// The glass bed.
    Flatbed,
    /// The automatic document feeder.
    Feeder,
}

impl Source {
    /// The name shown to the user.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Flatbed => "Flatbed",
            Self::Feeder => "Document feeder",
        }
    }
}

/// An area on the scanner bed, in mm from the top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left edge, mm from the bed's left edge.
    pub x: f64,
    /// Top edge, mm from the bed's top edge.
    pub y: f64,
    /// Width in mm.
    pub w: f64,
    /// Height in mm.
    pub h: f64,
}

impl Rect {
    /// Create a rectangle from its left, top, width and height in mm.
    #[must_use]
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// The right edge, mm from the bed's left edge.
    #[must_use]
    pub fn right(self) -> f64 {
        self.x + self.w
    }

    /// The bottom edge, mm from the bed's top edge.
    #[must_use]
    pub fn bottom(self) -> f64 {
        self.y + self.h
    }

    /// This area moved and shrunk to lie inside a bed of the given size, never smaller than 1 mm
    /// on a side.
    #[must_use]
    pub fn clamped(self, bed_w: f64, bed_h: f64) -> Self {
        let min_size = 1.0;
        let w = self.w.max(min_size).min(bed_w);
        let h = self.h.max(min_size).min(bed_h);
        let x = self.x.max(0.0).min(bed_w - w);
        let y = self.y.max(0.0).min(bed_h - h);
        Self { x, y, w, h }
    }

    /// `(left, top, width, height)` in pixels at the given resolution.
    #[must_use]
    pub fn to_pixels(self, dpi: f64) -> (i64, i64, i64, i64) {
        let k = dpi / MM_PER_INCH;
        let left = (self.x * k).round_ties_even() as i64;
        let top = (self.y * k).round_ties_even() as i64;
        let right = (self.right() * k).round_ties_even() as i64;
        let bottom = (self.bottom() * k).round_ties_even() as i64;
        (left, top, (right - left).max(1), (bottom - top).max(1))
    }
}

/// What a scanner can do.
#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    /// Bed width in mm.
    pub bed_w: f64,
    /// Bed height in mm.
    pub bed_h: f64,
    /// Resolutions the scanner offers, in dpi.
    pub resolutions: Vec<u32>,
    /// Colour modes the scanner offers.
    pub color_modes: Vec<ColorMode>,
    /// Sources the scanner offers.
    pub sources: Vec<Source>,
    /// Whether the device adjusts brightness and contrast itself.
    pub has_brightness: bool,
}

impl Capabilities {
    /// The whole bed as a [`Rect`].
    #[must_use]
    pub fn bed(&self) -> Rect {
        Rect::new(0.0, 0.0, self.bed_w, self.bed_h)
    }

    /// The offered resolution closest to `dpi` (ties favour the lower one).
    #[must_use]
    pub fn nearest_resolution(&self, dpi: u32) -> u32 {
        *self
            .resolutions
            .iter()
            .min_by_key(|r| (r.abs_diff(dpi), **r))
            .unwrap_or(&dpi)
    }
}

/// A scanner found on the computer; `device_id` is what the backend needs to open it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeviceInfo {
    /// Backend-specific identifier used to open the device.
    pub device_id: String,
    /// The name shown to the user.
    pub name: String,
    /// How the device is reached.
    pub backend: BackendKind,
}

/// One pass of the scanner head. `area` is `None` for the whole bed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScanRequest {
    /// Resolution in dots per inch.
    pub dpi: u32,
    /// Colour mode to scan in.
    pub mode: ColorMode,
    /// Where to scan from.
    pub source: Source,
    /// Area to scan, in mm; `None` for the whole bed.
    pub area: Option<Rect>,
}

impl ScanRequest {
    /// Create a request to scan the whole bed from the flatbed.
    #[must_use]
    pub fn new(dpi: u32, mode: ColorMode) -> Self {
        Self {
            dpi,
            mode,
            source: Source::Flatbed,
            area: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_pixels_and_clamp() {
        let r = Rect::new(25.4, 50.8, 25.4, 12.7);
        assert_eq!(r.to_pixels(100.0), (100, 200, 100, 50));
        assert_eq!(
            Rect::new(-5.0, 290.0, 300.0, 20.0).clamped(216.0, 297.0),
            Rect::new(0.0, 277.0, 216.0, 20.0)
        );
    }

    #[test]
    fn dpi_text_formats() {
        assert_eq!(dpi_text(300.0), "300");
        assert_eq!(dpi_text(147.62), "147.6");
        assert_eq!(dpi_text(150.04), "150");
    }
}
