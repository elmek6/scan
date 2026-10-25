//! The scan workflow without a picture: preview and scan settings, the name a scan gets, and the
//! size of the finished file. The parts that touch a picture (`finish`, `crop_preview`,
//! `from_preview`, `auto_crop`) live in `scanplus-raster`.

use crate::model::{ColorMode, Rect, ScanRequest, Source};
use crate::process::Adjustments;

/// The settings chosen for one scan, before and after it runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScanSettings {
    /// Where to scan from.
    pub source: Source,
    /// Colour mode.
    pub mode: ColorMode,
    /// Resolution used for the whole-bed preview.
    pub preview_dpi: u32,
    /// Resolution used for the full scan.
    pub scan_dpi: u32,
    /// Area to scan; `None` for the whole bed.
    pub crop: Option<Rect>,
    /// Corrections applied once the scan is in.
    pub adjust: Adjustments,
}

impl Default for ScanSettings {
    fn default() -> Self {
        Self {
            source: Source::Flatbed,
            mode: ColorMode::Color,
            preview_dpi: 300,
            scan_dpi: 300,
            crop: None,
            adjust: Adjustments::default(),
        }
    }
}

impl ScanSettings {
    /// What to ask the scanner for. Black and white is scanned in gray and made 1-bit
    /// afterwards, so the threshold can be changed later.
    #[must_use]
    pub fn request(self, preview: bool) -> ScanRequest {
        let mode = if self.mode == ColorMode::BlackWhite {
            ColorMode::Gray
        } else {
            self.mode
        };
        if preview {
            ScanRequest {
                dpi: self.preview_dpi,
                mode,
                source: self.source,
                area: None,
            }
        } else {
            ScanRequest {
                dpi: self.scan_dpi,
                mode,
                source: self.source,
                area: self.crop,
            }
        }
    }
}

/// A point in time, as needed to name a scan; assembled by the caller (there is no clock here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timestamp {
    /// Calendar year.
    pub year: i32,
    /// Month, 1 .. 12.
    pub month: u32,
    /// Day of month, 1 .. 31.
    pub day: u32,
    /// Hour, 0 .. 23.
    pub hour: u32,
    /// Minute, 0 .. 59.
    pub minute: u32,
    /// Second, 0 .. 59.
    pub second: u32,
}

/// The name a scan gets in the session list and as a file: `2026_10_03-13_54.43`.
#[must_use]
pub fn stamp_name(when: Timestamp) -> String {
    format!(
        "{:04}_{:02}_{:02}-{:02}_{:02}.{:02}",
        when.year, when.month, when.day, when.hour, when.minute, when.second
    )
}

/// `(width px, height px, bytes uncompressed)` of the final scan.
#[must_use]
pub fn estimated_size(settings: &ScanSettings, bed: Rect) -> (i64, i64, u64) {
    let (_, _, w, h) = settings
        .crop
        .unwrap_or(bed)
        .to_pixels(f64::from(settings.scan_dpi));
    let bytes = (w as f64) * (h as f64) * settings.mode.bytes_per_pixel();
    (w, h, bytes as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_request() {
        let s = ScanSettings {
            mode: ColorMode::BlackWhite,
            scan_dpi: 600,
            crop: Some(Rect::new(1.0, 2.0, 3.0, 4.0)),
            ..ScanSettings::default()
        };
        assert_eq!(
            s.request(true),
            ScanRequest {
                dpi: 300,
                mode: ColorMode::Gray,
                source: s.source,
                area: None,
            }
        );
        assert_eq!(s.request(false).area, s.crop);
        assert_eq!(s.request(false).dpi, 600);

        let settings = ScanSettings {
            scan_dpi: 100,
            crop: Some(Rect::new(0.0, 0.0, 25.4, 25.4)),
            ..ScanSettings::default()
        };
        let (w, h, size) = estimated_size(&settings, Rect::new(0.0, 0.0, 216.0, 297.0));
        assert_eq!((w, h, size), (100, 100, 30000));
    }

    #[test]
    fn stamp_name_formats() {
        assert_eq!(
            stamp_name(Timestamp {
                year: 2026,
                month: 10,
                day: 3,
                hour: 13,
                minute: 54,
                second: 43,
            }),
            "2026_10_03-13_54.43"
        );
    }
}
