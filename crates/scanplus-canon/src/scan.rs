//! Scan parameters and picture data of a Canon scan: line padding and the colour planes.

use crate::error::CanonError;

/// Length of the SCAN_PARAM data (its packet has one more byte: the checksum).
pub const SCAN_PARAM_LEN: usize = 0x2E - 1;

/// Width of a scanned line in the scanner's memory: rounded up to a multiple of 32 pixels.
pub fn raw_width(width: u32) -> Result<u32, CanonError> {
    width
        .checked_add(31)
        .map(|padded| padded / 32 * 32)
        .ok_or(CanonError::TooLarge)
}

/// Bytes in one scanned line of `raw_width` pixels; a colour line has three planes.
pub fn line_len(raw_width: u32, color: bool) -> Result<usize, CanonError> {
    let planes = if color { 3 } else { 1 };
    usize::try_from(raw_width)
        .ok()
        .and_then(|pixels| pixels.checked_mul(planes))
        .ok_or(CanonError::TooLarge)
}

/// Data of SCAN_PARAM. Positions and sizes are in pixels; dpi goes in with bit 12 set.
pub fn scan_param_block(
    xdpi: u16,
    ydpi: u16,
    x: u32,
    y: u32,
    raw_w: u32,
    h: u32,
    color: bool,
) -> [u8; SCAN_PARAM_LEN] {
    let mut data = [0; SCAN_PARAM_LEN];
    data[0x04..0x06].copy_from_slice(&(xdpi | 0x1000).to_be_bytes());
    data[0x06..0x08].copy_from_slice(&(ydpi | 0x1000).to_be_bytes());
    data[0x08..0x0C].copy_from_slice(&x.to_be_bytes());
    data[0x0C..0x10].copy_from_slice(&y.to_be_bytes());
    data[0x10..0x14].copy_from_slice(&raw_w.to_be_bytes());
    data[0x14..0x18].copy_from_slice(&h.to_be_bytes());
    data[0x18] = if color { 0x08 } else { 0x04 };
    data[0x19] = if color { 24 } else { 8 };
    data[0x1F] = 0x7F;
    data[0x20] = 0xFF;
    data[0x23] = 0x81;
    data
}

/// Colour lines arrive as all red, then all green, then all blue samples. This turns `lines`
/// lines of `width` pixels into interleaved RGB bytes, one pixel after the other.
pub fn planar_to_rgb(raw: &[u8], lines: usize, width: usize) -> Result<Vec<u8>, CanonError> {
    let len = lines
        .checked_mul(width)
        .and_then(|pixels| pixels.checked_mul(3))
        .ok_or(CanonError::TooLarge)?;
    let source = raw.get(..len).ok_or(CanonError::Incomplete)?;
    if len == 0 {
        return Ok(Vec::new());
    }
    let mut out = vec![0; len];
    for (line_in, line_out) in source
        .chunks_exact(3 * width)
        .zip(out.chunks_exact_mut(3 * width))
    {
        let mut planes = line_in.chunks_exact(width);
        let (Some(red), Some(green), Some(blue)) = (planes.next(), planes.next(), planes.next())
        else {
            continue;
        };
        let (pixels, _) = line_out.as_chunks_mut::<3>();
        for (pixel, ((r, g), b)) in pixels.iter_mut().zip(red.iter().zip(green).zip(blue)) {
            *pixel = [*r, *g, *b];
        }
    }
    Ok(out)
}
