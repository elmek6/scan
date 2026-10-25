//! A demo scanner that draws the test sheet from `scanplus-raster`, so the program and its
//! tests work without hardware.

use scanplus_core::model::{BackendKind, Capabilities, ColorMode, DeviceInfo, ScanRequest, Source};
use scanplus_raster::{Picture, render_sheet};

use crate::scanner::{Backend, ScanError, ScanProgress, Scanner};

const STRIP_ROWS: i64 = 256;

fn capabilities() -> Capabilities {
    Capabilities {
        bed_w: 216.0,
        bed_h: 297.0,
        resolutions: vec![75, 100, 150, 200, 300, 400, 600, 1200],
        color_modes: vec![ColorMode::Color, ColorMode::Gray, ColorMode::BlackWhite],
        sources: vec![Source::Flatbed],
        has_brightness: false,
    }
}

fn demo_info() -> DeviceInfo {
    DeviceInfo {
        device_id: "demo".to_owned(),
        name: "Demo scanner (test sheet)".to_owned(),
        backend: BackendKind::Demo,
    }
}

/// The demo scanner: draws [`render_sheet`] strip by strip instead of reading real hardware.
pub struct DemoScanner {
    caps: Capabilities,
}

impl Default for DemoScanner {
    fn default() -> Self {
        Self {
            caps: capabilities(),
        }
    }
}

impl Scanner for DemoScanner {
    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    fn scan(
        &self,
        request: ScanRequest,
        progress: &mut dyn FnMut(&ScanProgress),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<Picture>, ScanError> {
        let area = request
            .area
            .unwrap_or(self.caps.bed())
            .clamped(self.caps.bed_w, self.caps.bed_h);
        let (_, _, _, height) = area.to_pixels(f64::from(request.dpi));
        let mut strips: Vec<Picture> = Vec::new();
        let mut row = 0i64;
        while row < height {
            if cancelled() {
                break;
            }
            strips.push(render_sheet(area, request.dpi, row, STRIP_ROWS));
            row += STRIP_ROWS;
            let done = concat_strips(&strips);
            progress(&ScanProgress {
                fraction: (f64::from(done.height) / height as f64).min(1.0),
                phase: "Scanning",
                partial: done,
                total_lines: height as u32,
            });
        }
        if strips.is_empty() {
            return Err(ScanError::Cancelled);
        }
        let mut image = concat_strips(&strips);
        if request.mode != ColorMode::Color {
            image = image.to_gray();
        }
        if cancelled() {
            image = image.padded_to_height(height as u32);
        }
        Ok(vec![image])
    }
}

fn concat_strips(strips: &[Picture]) -> Picture {
    let width = strips.first().map_or(0, |s| s.width);
    let height: u32 = strips.iter().map(|s| s.height).sum();
    let mut data = Vec::new();
    for strip in strips {
        data.extend_from_slice(&strip.data);
    }
    Picture::from_bytes(width, height, scanplus_raster::ColorSpace::Rgb, data)
}

/// The backend that opens [`DemoScanner`]s; always shows exactly one device.
#[derive(Default)]
pub struct DemoBackend;

impl Backend for DemoBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Demo
    }

    fn devices(&self) -> Vec<DeviceInfo> {
        vec![demo_info()]
    }

    fn open(&self, _info: &DeviceInfo) -> Result<Box<dyn Scanner>, ScanError> {
        Ok(Box::new(DemoScanner::default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_full_size_and_reports_progress() {
        let scanner = DemoScanner::default();
        let mut last_fraction = 0.0;
        let request = ScanRequest::new(75, ColorMode::Color);
        let images = scanner
            .scan(request, &mut |p| last_fraction = p.fraction, &|| false)
            .expect("demo scan succeeds");
        assert_eq!(images.len(), 1);
        let (_, _, w, h) = scanner.caps.bed().to_pixels(75.0);
        assert_eq!((images[0].width, images[0].height), (w as u32, h as u32));
        assert!((last_fraction - 1.0).abs() < 1e-9);
    }

    #[test]
    fn cancel_before_any_strip_is_an_error() {
        let scanner = DemoScanner::default();
        let request = ScanRequest::new(75, ColorMode::Color);
        let result = scanner.scan(request, &mut |_| {}, &|| true);
        assert_eq!(result, Err(ScanError::Cancelled));
    }

    #[test]
    fn cancel_partway_pads_the_rest_white() {
        let scanner = DemoScanner::default();
        let request = ScanRequest::new(75, ColorMode::Color);
        let strips_seen = std::cell::Cell::new(0);
        let images = scanner
            .scan(
                request,
                &mut |_| strips_seen.set(strips_seen.get() + 1),
                &|| strips_seen.get() >= 2,
            )
            .expect("partial scan is still a picture");
        let (_, _, w, h) = scanner.caps.bed().to_pixels(75.0);
        assert_eq!((images[0].width, images[0].height), (w as u32, h as u32));
        let last_row = (images[0].height as usize - 1) * images[0].width as usize * 3;
        assert_eq!(&images[0].data[last_row..last_row + 3], &[255, 255, 255]);
    }

    #[test]
    fn gray_mode_converts_the_result() {
        let scanner = DemoScanner::default();
        let request = ScanRequest::new(75, ColorMode::Gray);
        let images = scanner.scan(request, &mut |_| {}, &|| false).expect("scan");
        assert_eq!(images[0].space, scanplus_raster::ColorSpace::Gray);
    }

    #[test]
    fn backend_lists_one_device_and_opens_it() {
        let backend = DemoBackend;
        let devices = backend.devices();
        assert_eq!(devices.len(), 1);
        assert!(backend.open(&devices[0]).is_ok());
    }
}
