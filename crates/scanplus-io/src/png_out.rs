//! PNG encoding (Pillow saves `L`, `RGB` and `1` pictures as 8-bit grey, 24-bit colour or true
//! 1-bit PNG respectively, with a `pHYs` chunk for dpi).

use std::io;

use png::{BitDepth, ColorType, Encoder, Unit};
use scanplus_raster::{ColorSpace, Picture};

use crate::pack_bilevel_rows;

const METERS_PER_INCH: f64 = 0.0254;

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// `picture` encoded as a PNG file at `dpi`.
pub fn encode(picture: &Picture, dpi: f64) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, picture.width, picture.height);
    let (color, depth, bytes) = match picture.space {
        ColorSpace::Rgb => (ColorType::Rgb, BitDepth::Eight, picture.data.clone()),
        ColorSpace::Gray => (ColorType::Grayscale, BitDepth::Eight, picture.data.clone()),
        ColorSpace::Bilevel => (
            ColorType::Grayscale,
            BitDepth::One,
            pack_bilevel_rows(picture),
        ),
    };
    encoder.set_color(color);
    encoder.set_depth(depth);
    let ppu = (dpi / METERS_PER_INCH).round().max(1.0) as u32;
    encoder.set_pixel_dims(Some(png::PixelDimensions {
        xppu: ppu,
        yppu: ppu,
        unit: Unit::Meter,
    }));
    let mut writer = encoder
        .write_header()
        .map_err(|e| invalid_data(e.to_string()))?;
    writer
        .write_image_data(&bytes)
        .map_err(|e| invalid_data(e.to_string()))?;
    writer.finish().map_err(|e| invalid_data(e.to_string()))?;
    Ok(out)
}
