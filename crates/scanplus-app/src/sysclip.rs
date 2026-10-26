//! Putting a picture on the Windows clipboard (Copy, and a card menu's Copy), as a packed
//! bitmap every program can paste. Taken from PDF Touch+'s `sysclip.rs` (`dib_of_rgb`,
//! `put_picture`), trimmed to what Scan+ needs: it only ever writes a picture.

use clipboard_win::{Clipboard, raw};
use scanplus_raster::Picture;

/// How often opening the clipboard is tried before it counts as busy.
const ATTEMPTS: usize = 10;
/// The packed bitmap format of Windows (`CF_DIB`).
const DIB: u32 = 8;

/// A packed bitmap (`CF_DIB`: header and 24-bit pixels, bottom row first, rows padded to four
/// bytes) from tightly packed red-green-blue rows. `None` when the sizes do not fit the data.
#[must_use]
pub fn dib_of_rgb(width: usize, height: usize, rgb: &[u8]) -> Option<Vec<u8>> {
    let row = width.checked_mul(3)?;
    if width == 0 || height == 0 || rgb.len() != row.checked_mul(height)? {
        return None;
    }
    let padded = row.checked_add(3)? / 4 * 4;
    let size = padded.checked_mul(height)?;
    let mut out = Vec::with_capacity(size.checked_add(40)?);
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&i32::try_from(width).ok()?.to_le_bytes());
    out.extend_from_slice(&i32::try_from(height).ok()?.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&u32::try_from(size).ok()?.to_le_bytes());
    out.extend_from_slice(&[0; 16]); // resolution and palette: none
    for line in rgb.chunks_exact(row).rev() {
        for pixel in line.as_chunks::<3>().0 {
            out.extend(pixel.iter().rev());
        }
        out.resize(out.len() + (padded - row), 0);
    }
    Some(out)
}

/// Replaces the clipboard with `picture`.
///
/// # Errors
/// When the clipboard is busy or refuses it; the text says why.
pub fn put_picture(picture: &Picture) -> Result<(), String> {
    let rgb = picture.to_rgb();
    let dib = dib_of_rgb(rgb.width as usize, rgb.height as usize, &rgb.data)
        .ok_or_else(|| "The picture is too large for the clipboard.".to_owned())?;
    let _open = Clipboard::new_attempts(ATTEMPTS)
        .map_err(|_| "The clipboard is in use by another program.".to_owned())?;
    let failed = |error: clipboard_win::ErrorCode| format!("The clipboard refused it: {error}");
    raw::empty().map_err(failed)?;
    raw::set_without_clear(DIB, &dib).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dib_is_bottom_up_bgr_with_padded_rows() {
        // 1 x 2: top red, bottom blue; each row 3 bytes padded to 4
        let dib = dib_of_rgb(1, 2, &[255, 0, 0, 0, 0, 255]).unwrap();
        assert_eq!(dib.len(), 40 + 8);
        assert_eq!(&dib[40..44], &[255, 0, 0, 0]); // bottom row first: blue as B, G, R
        assert_eq!(&dib[44..48], &[0, 0, 255, 0]);
        assert_eq!(dib_of_rgb(2, 2, &[0; 3]), None);
    }
}
