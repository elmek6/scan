//! Cutting a picture to an area in mm, and finding the originals on an empty bed
//! automatically (`session.crop_preview` / `from_preview` / `auto_crop` in Python).

use scanplus_core::model::{MM_PER_INCH, Rect};

use crate::geometry::resized_lanczos;
use crate::image::Picture;

/// The part of a whole-bed preview inside `area`.
#[must_use]
pub fn crop_preview(preview: &Picture, preview_dpi: f64, area: Rect) -> Picture {
    let (left, top, width, height) = area.to_pixels(preview_dpi);
    preview.cropped(left, top, width, height)
}

/// The scan cut out of a whole-bed preview made at `preview_dpi` >= `scan_dpi`, so the scanner
/// need not run again.
#[must_use]
pub fn from_preview(
    preview: &Picture,
    preview_dpi: f64,
    area: Option<Rect>,
    scan_dpi: f64,
) -> Picture {
    let bed = Rect::new(
        0.0,
        0.0,
        f64::from(preview.width) * MM_PER_INCH / preview_dpi,
        f64::from(preview.height) * MM_PER_INCH / preview_dpi,
    );
    let area = area.unwrap_or(bed).clamped(bed.w, bed.h);
    let part = crop_preview(preview, preview_dpi, area);
    if (scan_dpi - preview_dpi).abs() < f64::EPSILON {
        return part;
    }
    let new_w = ((f64::from(part.width) * scan_dpi / preview_dpi).round() as u32).max(1);
    let new_h = ((f64::from(part.height) * scan_dpi / preview_dpi).round() as u32).max(1);
    resized_lanczos(&part, new_w, new_h)
}

/// The area holding the originals, found as everything clearly darker than the scanner lid (the
/// brightest common shade). `None` when the bed looks empty.
#[must_use]
pub fn auto_crop(
    preview: &Picture,
    preview_dpi: f64,
    sensitivity: u8,
    margin_mm: f64,
) -> Option<Rect> {
    let gray = preview.to_gray();
    let hist = gray.histograms()[0];
    let total: u64 = hist.iter().sum();
    let mut acc = 0u64;
    let mut lid = 255u8;
    for v in (0..=255u16).rev() {
        acc += hist[v as usize];
        if acc as f64 >= total as f64 * 0.10 {
            lid = v as u8;
            break;
        }
    }
    let limit = lid.saturating_sub(sensitivity);
    let (w, h) = (gray.width as i64, gray.height as i64);
    let mut min_x = i64::MAX;
    let mut min_y = i64::MAX;
    let mut max_x = i64::MIN;
    let mut max_y = i64::MIN;
    for y in 0..h {
        for x in 0..w {
            let v = gray.data[y as usize * w as usize + x as usize];
            if v < limit {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x {
        return None;
    }
    let k = MM_PER_INCH / preview_dpi;
    let (bed_w, bed_h) = (f64::from(gray.width) * k, f64::from(gray.height) * k);
    let (l, t, r, b) = (
        min_x as f64,
        min_y as f64,
        (max_x + 1) as f64,
        (max_y + 1) as f64,
    );
    Some(
        Rect::new(
            l * k - margin_mm,
            t * k - margin_mm,
            (r - l) * k + 2.0 * margin_mm,
            (b - t) * k + 2.0 * margin_mm,
        )
        .clamped(bed_w, bed_h),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::ColorSpace;

    #[test]
    fn auto_crop_finds_a_dark_block_on_white() {
        let mut im = Picture::filled(100, 100, ColorSpace::Rgb, &[250, 250, 250]);
        for y in 20..40u32 {
            for x in 10..30u32 {
                let i = (y as usize * 100 + x as usize) * 3;
                im.data[i..i + 3].copy_from_slice(&[40, 40, 40]);
            }
        }
        let area = auto_crop(&im, 75.0, 24, 1.0).expect("content found");
        assert!(area.x < 10.0 * MM_PER_INCH / 75.0);
        assert!(area.y < 20.0 * MM_PER_INCH / 75.0);
    }

    #[test]
    fn auto_crop_of_blank_bed_is_none() {
        let im = Picture::filled(100, 100, ColorSpace::Rgb, &[250, 250, 250]);
        assert_eq!(auto_crop(&im, 75.0, 24, 1.0), None);
    }

    #[test]
    fn from_preview_without_area_takes_the_whole_bed() {
        let im = Picture::filled(80, 40, ColorSpace::Gray, &[10]);
        let whole = from_preview(&im, 75.0, None, 75.0);
        assert_eq!((whole.width, whole.height), (80, 40));
    }
}
