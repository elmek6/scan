//! TIFF encoding, single or multi-page. `Bilevel` pictures are written as 8-bit gray (0/255)
//! rather than Pillow's packed 1-bit Group 4 TIFF: the `tiff` crate's writer has no Group 4
//! encoder, so the compression method differs even though the pixels, once decoded, agree
//! (see `ASAMALAR.md` > Bilinen sapmalar).

use std::io;
use std::io::Cursor;

use scanplus_core::output::TiffCompression;
use scanplus_raster::{ColorSpace, Picture};
use tiff::encoder::colortype::{Gray8, RGB8};
use tiff::encoder::{Compression, Rational, TiffEncoder};
use tiff::tags::ResolutionUnit;

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn compression_of(compression: TiffCompression) -> Compression {
    match compression {
        TiffCompression::None => Compression::Uncompressed,
        TiffCompression::Lzw => Compression::Lzw,
        TiffCompression::Zip => Compression::Deflate(Default::default()),
    }
}

fn resolution_of(dpi: f64) -> Rational {
    Rational {
        n: (dpi * 1000.0).round() as u32,
        d: 1000,
    }
}

fn write_page<W: io::Write + io::Seek>(
    tiff: &mut TiffEncoder<W>,
    picture: &Picture,
    dpi: f64,
) -> io::Result<()> {
    let bytes = resolution_of(dpi);
    match picture.space {
        ColorSpace::Rgb => {
            let mut image = tiff
                .new_image::<RGB8>(picture.width, picture.height)
                .map_err(|e| invalid_data(e.to_string()))?;
            image.resolution(ResolutionUnit::Inch, bytes);
            image
                .write_data(&picture.data)
                .map_err(|e| invalid_data(e.to_string()))?;
        }
        ColorSpace::Gray | ColorSpace::Bilevel => {
            let mut image = tiff
                .new_image::<Gray8>(picture.width, picture.height)
                .map_err(|e| invalid_data(e.to_string()))?;
            image.resolution(ResolutionUnit::Inch, bytes);
            image
                .write_data(&picture.data)
                .map_err(|e| invalid_data(e.to_string()))?;
        }
    }
    Ok(())
}

/// One picture written as a single-page TIFF at `dpi`.
pub fn encode_single(
    picture: &Picture,
    dpi: f64,
    compression: TiffCompression,
) -> io::Result<Vec<u8>> {
    encode_multi(
        std::slice::from_ref(picture),
        std::slice::from_ref(&dpi),
        compression,
    )
}

/// Every picture written as one multi-page TIFF, each at its own dpi.
pub fn encode_multi(
    pictures: &[Picture],
    dpis: &[f64],
    compression: TiffCompression,
) -> io::Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    let mut tiff = TiffEncoder::new(&mut out)
        .map_err(|e| invalid_data(e.to_string()))?
        .with_compression(compression_of(compression));
    for (picture, &dpi) in pictures.iter().zip(dpis.iter()) {
        write_page(&mut tiff, picture, dpi)?;
    }
    Ok(out.into_inner())
}
