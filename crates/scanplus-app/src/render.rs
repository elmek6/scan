//! Turning a `Picture` into something the window can show: a size-capped RGB thumbnail. The view
//! only ever holds a thumbnail, so a scan at a very high dpi cannot blow up the window's redraw
//! time or, while it is still growing, its memory (`AGENTS.md`: bounded sizes). The picture
//! kept for saving is never touched here; this module only ever makes a smaller copy of it.

use iced::widget::image::Handle;
use scanplus_raster::{ColorSpace, Picture};

/// No thumbnail shown in the view is wider or taller than this, in pixels. Big enough that an
/// ordinary preview or scan (up to a few hundred dpi) is shown at its own resolution; past it
/// "Actual Size" is itself an approximation, traded for bounded memory and redraw time.
const MAX_SIDE: u32 = 4000;

/// The part of a running scan, scaled down to at most [`MAX_SIDE`] on a side and, when it is
/// safe to, padded with white paper down to `total_lines` so it grows in place as the scan
/// head moves (`AGENTS.md` değişmez 5; ScanIt's own `show_live`).
#[must_use]
pub fn live_thumbnail(
    partial: &Picture,
    total_lines: u32,
    turn: impl FnOnce(&Picture) -> Picture,
) -> (Handle, (u32, u32)) {
    let full_height = total_lines.max(partial.height).max(1);
    // Shrunk first, at the scale of the whole scan, then padded with white paper: a scan of
    // any size grows in place without a full-size padded copy (ScanIt's own `show_live`).
    let small = shrunk_for(partial, partial.width.max(full_height));
    let small_total = (u64::from(small.height) * u64::from(full_height))
        .div_ceil(u64::from(partial.height.max(1)));
    let whole = match u32::try_from(small_total) {
        Ok(lines) if lines > small.height && lines <= MAX_SIDE.saturating_mul(2) => {
            small.padded_to_height(lines)
        }
        _ => small,
    };
    let turned = turn(&whole);
    (as_image(&turned), (turned.width, turned.height))
}

/// `picture`, shrunk (nearest-neighbour: a thumbnail for the screen, not a file compared
/// against Python's output) so neither side exceeds [`MAX_SIDE`]; `picture` itself is left
/// untouched, at its own resolution, for whatever uses it afterwards.
#[must_use]
pub fn thumbnail(picture: &Picture) -> Handle {
    as_image(&shrunk(picture))
}

/// An RGB copy of `picture` no bigger than [`MAX_SIDE`] on a side (nearest-neighbour).
fn shrunk(picture: &Picture) -> Picture {
    shrunk_for(picture, picture.width.max(picture.height))
}

/// `picture` shrunk at the scale that brings a side of `longest` pixels to [`MAX_SIDE`].
fn shrunk_for(picture: &Picture, longest: u32) -> Picture {
    let (src_w, src_h) = (picture.width.max(1), picture.height.max(1));
    let scale = (f64::from(MAX_SIDE) / f64::from(longest.max(src_w).max(src_h))).min(1.0);
    let dst_w = ((f64::from(src_w) * scale).round() as u32).max(1);
    let dst_h = ((f64::from(src_h) * scale).round() as u32).max(1);
    let rgb = picture.to_rgb();
    let mut data = vec![0u8; dst_w as usize * dst_h as usize * 3];
    for y in 0..dst_h {
        let sy =
            (u64::from(y) * u64::from(src_h) / u64::from(dst_h)).min(u64::from(src_h) - 1) as u32;
        for x in 0..dst_w {
            let sx = (u64::from(x) * u64::from(src_w) / u64::from(dst_w)).min(u64::from(src_w) - 1)
                as u32;
            let src_i = (sy as usize * src_w as usize + sx as usize) * 3;
            let dst_i = (y as usize * dst_w as usize + x as usize) * 3;
            if let Some(px) = rgb.data.get(src_i..src_i + 3) {
                data[dst_i..dst_i + 3].copy_from_slice(px);
            }
        }
    }
    Picture::from_bytes(dst_w, dst_h, ColorSpace::Rgb, data)
}

fn as_image(picture: &Picture) -> Handle {
    let rgb = picture.to_rgb();
    handle(rgb.width, rgb.height, &rgb.data)
}

/// Pixels of red, green and blue as a picture of the window.
#[must_use]
pub fn handle(width: u32, height: u32, rgb: &[u8]) -> Handle {
    let mut rgba = Vec::with_capacity(rgb.len() / 3 * 4);
    for &[r, g, b] in rgb.as_chunks::<3>().0 {
        rgba.extend_from_slice(&[r, g, b, 255]);
    }
    Handle::from_rgba(width, height, rgba)
}

/// The pixel size [`thumbnail`] (or [`live_thumbnail`]) would draw `picture` at.
#[must_use]
pub fn thumbnail_size(width: u32, height: u32) -> (u32, u32) {
    let (src_w, src_h) = (width.max(1), height.max(1));
    let scale = (f64::from(MAX_SIDE) / f64::from(src_w.max(src_h))).min(1.0);
    (
        ((f64::from(src_w) * scale).round() as u32).max(1),
        ((f64::from(src_h) * scale).round() as u32).max(1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_keeps_its_size() {
        let pic = Picture::filled(10, 20, ColorSpace::Rgb, &[1, 2, 3]);
        assert_eq!(thumbnail_size(10, 20), (10, 20));
        let Handle::Rgba { width, height, .. } = thumbnail(&pic) else {
            panic!("a picture made of pixels");
        };
        assert_eq!((width, height), (10, 20));
    }

    #[test]
    fn a_huge_picture_is_capped() {
        let (w, h) = thumbnail_size(20_000, 10_000);
        assert!(w <= MAX_SIDE && h <= MAX_SIDE);
        assert!((f64::from(w) / f64::from(h) - 2.0).abs() < 0.01);
    }

    #[test]
    fn live_thumbnail_pads_a_small_partial_scan_white() {
        let partial = Picture::filled(4, 2, ColorSpace::Gray, &[0]);
        let (_, size) = live_thumbnail(&partial, 8, Picture::clone);
        assert_eq!(size.1, 8);
    }

    #[test]
    fn a_huge_partial_scan_is_padded_too() {
        // 600 dpi colour, the whole bed: the first tenth keeps its place on the bed
        let partial = Picture::filled(5102, 700, ColorSpace::Rgb, &[0, 0, 0]);
        let (_, size) = live_thumbnail(&partial, 7016, Picture::clone);
        let (w, h) = thumbnail_size(5102, 7016);
        assert_eq!(size.0, w);
        assert!(size.1.abs_diff(h) <= 1);
    }
}
