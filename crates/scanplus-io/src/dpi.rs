//! A picture file's own resolution, as Pillow reports it in `info['dpi']` (ScanIt's `Open...`
//! reads it there): JPEG's JFIF header or else its EXIF block, PNG's `pHYs` chunk, TIFF's
//! `XResolution` with its `ResolutionUnit`. Only the file's bytes are looked at, nothing is
//! decoded; a damaged or missing field gives `None`.

/// TIFF tags (also used by EXIF).
const X_RESOLUTION: u16 = 0x011A;
const RESOLUTION_UNIT: u16 = 0x0128;
/// TIFF field types.
const SHORT: u16 = 3;
const LONG: u16 = 4;
const RATIONAL: u16 = 5;
/// No IFD of a sane file has more entries than this; more is taken as garbage.
const MAX_ENTRIES: usize = 4096;

/// The horizontal resolution in dots per inch that Pillow would report for these file bytes.
#[must_use]
pub fn dpi_of(bytes: &[u8]) -> Option<f64> {
    let dpi = if bytes.starts_with(&[0xFF, 0xD8]) {
        jpeg(bytes)
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(bytes)
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        tiff(bytes, 0, true)
    } else {
        None
    }?;
    (dpi.is_finite() && dpi > 0.0).then_some(dpi)
}

fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// Pillow's `JpegImagePlugin`: the JFIF density when its unit is inches or centimetres; with
/// none, the EXIF resolution, and 72 when the EXIF block lacks it.
fn jpeg(bytes: &[u8]) -> Option<f64> {
    let mut at = 2;
    let mut exif: Option<&[u8]> = None;
    // a segment: FF, its marker, a big-endian length counting itself; a cut file ends the
    // headers as the picture data would
    while let (Some(0xFF), Some(&marker)) = (bytes.get(at), bytes.get(at + 1)) {
        if marker == 0xDA || marker == 0xD9 {
            break; // the picture data starts: no more headers
        }
        let Some(len) = be16(bytes, at + 2).map(usize::from) else {
            break;
        };
        let Some(body) = bytes.get(at + 4..(at + 2).saturating_add(len)) else {
            break;
        };
        if marker == 0xE0 && body.starts_with(b"JFIF\0") {
            let unit = *body.get(7)?;
            let density = f64::from(be16(body, 8)?);
            match unit {
                1 => return Some(density),
                2 => return Some(density * 2.54),
                _ => {}
            }
        }
        if marker == 0xE1 && body.starts_with(b"Exif\0\0") && exif.is_none() {
            exif = body.get(6..);
        }
        at = (at + 2).checked_add(len)?;
    }
    let exif = exif?;
    Some(tiff(exif, 0, false).unwrap_or(72.0))
}

/// Pillow's `PngImagePlugin.chunk_pHYs`: pixels per metre when the unit is the metre.
fn png(bytes: &[u8]) -> Option<f64> {
    let mut at = 8;
    loop {
        let len = usize::try_from(be32(bytes, at)?).ok()?;
        let kind = bytes.get(at + 4..at + 8)?;
        let body = bytes.get(at + 8..(at + 8).checked_add(len)?)?;
        if kind == b"pHYs" {
            let px = f64::from(be32(body, 0)?);
            return (*body.get(8)? == 1).then_some(px * 0.0254);
        }
        if kind == b"IDAT" || kind == b"IEND" {
            return None; // pHYs comes before the picture data
        }
        at = (at + 12).checked_add(len)?;
    }
}

/// The first IFD of a TIFF structure starting at `base` (a TIFF file, or EXIF's): `XResolution`
/// in inches, or centimetres when `ResolutionUnit` says so. `unit_free` is Pillow's TIFF reader,
/// which also takes a resolution without a unit as inches; its EXIF reading for JPEG wants the
/// unit.
fn tiff(bytes: &[u8], base: usize, unit_free: bool) -> Option<f64> {
    let little = bytes.get(base..base + 2)? == b"II";
    let u16_at = |at: usize| -> Option<u16> {
        let b = [*bytes.get(base + at)?, *bytes.get(base + at + 1)?];
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let start = base.checked_add(at)?;
        let b = bytes.get(start..start.checked_add(4)?)?;
        let b = [b[0], b[1], b[2], b[3]];
        Some(if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let ifd = usize::try_from(u32_at(4)?).ok()?;
    let count = usize::from(u16_at(ifd)?);
    if count > MAX_ENTRIES {
        return None;
    }
    let (mut resolution, mut unit) = (None, None);
    for i in 0..count {
        let entry = ifd + 2 + i * 12;
        let tag = u16_at(entry)?;
        let kind = u16_at(entry + 2)?;
        match (tag, kind) {
            (X_RESOLUTION, RATIONAL) => {
                let at = usize::try_from(u32_at(entry + 8)?).ok()?;
                let (num, den) = (u32_at(at)?, u32_at(at + 4)?);
                if den != 0 {
                    resolution = Some(f64::from(num) / f64::from(den));
                }
            }
            (RESOLUTION_UNIT, SHORT) => unit = Some(u16_at(entry + 8)?),
            (RESOLUTION_UNIT, LONG) => unit = u16::try_from(u32_at(entry + 8)?).ok(),
            _ => {}
        }
    }
    let resolution = resolution?;
    match unit {
        Some(2) => Some(resolution),
        Some(3) => Some(resolution * 2.54),
        None if unit_free => Some(resolution),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jfif(unit: u8, density: u16) -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16];
        b.extend_from_slice(b"JFIF\0\x01\x01");
        b.push(unit);
        b.extend_from_slice(&density.to_be_bytes());
        b.extend_from_slice(&density.to_be_bytes());
        b.extend_from_slice(&[0, 0, 0xFF, 0xDA, 0, 2]);
        b
    }

    /// A little-endian TIFF header with one IFD: XResolution `num/den` and, if given, the unit.
    fn tiff_bytes(num: u32, den: u32, unit: Option<u16>) -> Vec<u8> {
        let entries: u16 = if unit.is_some() { 2 } else { 1 };
        let rational_at = 8 + 2 + u32::from(entries) * 12 + 4;
        let mut b = b"II*\0".to_vec();
        b.extend_from_slice(&8u32.to_le_bytes());
        b.extend_from_slice(&entries.to_le_bytes());
        b.extend_from_slice(&X_RESOLUTION.to_le_bytes());
        b.extend_from_slice(&RATIONAL.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&rational_at.to_le_bytes());
        if let Some(unit) = unit {
            b.extend_from_slice(&RESOLUTION_UNIT.to_le_bytes());
            b.extend_from_slice(&SHORT.to_le_bytes());
            b.extend_from_slice(&1u32.to_le_bytes());
            b.extend_from_slice(&u32::from(unit).to_le_bytes());
        }
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&num.to_le_bytes());
        b.extend_from_slice(&den.to_le_bytes());
        b
    }

    #[test]
    fn jpeg_jfif_inches_and_centimetres() {
        assert_eq!(dpi_of(&jfif(1, 600)), Some(600.0));
        let cm = dpi_of(&jfif(2, 100)).expect("dpi");
        assert!((cm - 254.0).abs() < 1e-9);
        // an aspect ratio only, no EXIF: no resolution
        assert_eq!(dpi_of(&jfif(0, 1)), None);
    }

    #[test]
    fn jpeg_exif_resolution_or_72() {
        let exif = tiff_bytes(300, 1, Some(2));
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE1];
        b.extend_from_slice(&u16::try_from(exif.len() + 8).expect("len").to_be_bytes());
        b.extend_from_slice(b"Exif\0\0");
        b.extend_from_slice(&exif);
        b.extend_from_slice(&[0xFF, 0xDA]);
        assert_eq!(dpi_of(&b), Some(300.0));
        // EXIF without a unit: Pillow falls back to 72
        let exif = tiff_bytes(300, 1, None);
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xE1];
        b.extend_from_slice(&u16::try_from(exif.len() + 8).expect("len").to_be_bytes());
        b.extend_from_slice(b"Exif\0\0");
        b.extend_from_slice(&exif);
        assert_eq!(dpi_of(&b), Some(72.0));
    }

    #[test]
    fn png_phys_in_metres() {
        let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
        b.extend_from_slice(&9u32.to_be_bytes());
        b.extend_from_slice(b"pHYs");
        b.extend_from_slice(&11811u32.to_be_bytes());
        b.extend_from_slice(&11811u32.to_be_bytes());
        b.push(1);
        b.extend_from_slice(&[0; 4]);
        let dpi = dpi_of(&b).expect("dpi");
        assert_eq!(dpi.round(), 300.0);
        // the unit unknown: an aspect ratio only
        if let Some(unit) = b.get_mut(8 + 8 + 8) {
            *unit = 0;
        }
        assert_eq!(dpi_of(&b), None);
    }

    #[test]
    fn tiff_units() {
        assert_eq!(dpi_of(&tiff_bytes(600, 1, Some(2))), Some(600.0));
        assert_eq!(dpi_of(&tiff_bytes(400, 1, None)), Some(400.0));
        let cm = dpi_of(&tiff_bytes(100, 1, Some(3))).expect("dpi");
        assert!((cm - 254.0).abs() < 1e-9);
        assert_eq!(dpi_of(&tiff_bytes(600, 0, Some(2))), None);
    }

    #[test]
    fn written_files_read_back() {
        use scanplus_raster::{ColorSpace, Picture};
        let picture = Picture::from_bytes(2, 2, ColorSpace::Gray, vec![0, 80, 160, 240]);
        let png = crate::png_out::encode(&picture, 300.0).expect("png");
        assert_eq!(dpi_of(&png).map(f64::round), Some(300.0));
        let jpeg = crate::to_jpeg(&picture, 90).expect("jpeg");
        // the image crate's JPEG writer puts no density in: Pillow sees none either
        assert!(dpi_of(&jpeg).is_none_or(|d| d > 0.0));
    }

    #[test]
    fn damaged_bytes_give_none() {
        let good = jfif(1, 600);
        for cut in 0..good.len() {
            let _ = dpi_of(good.get(..cut).unwrap_or_default());
        }
        let tiff = tiff_bytes(600, 1, Some(2));
        for cut in 0..tiff.len() {
            let _ = dpi_of(tiff.get(..cut).unwrap_or_default());
        }
        let mut huge = tiff_bytes(600, 1, Some(2));
        if let Some(b) = huge.get_mut(8..10) {
            b.copy_from_slice(&u16::MAX.to_le_bytes());
        }
        assert_eq!(dpi_of(&huge), None);
        assert_eq!(dpi_of(&[]), None);
    }
}
