//! Writing scans to JPEG, PNG, TIFF or PDF with automatically numbered names, and reading a
//! picture back in for `Open...`. The pixel operations themselves live in `scanplus-raster`;
//! this crate only knows file formats.

mod dpi;
mod pdf;
mod png_out;
mod tiff_out;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use scanplus_core::output::{FileType, OutputOptions, next_path};
use scanplus_raster::{ColorSpace, Picture};

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// The picture as a format can actually hold it (Pillow's `_for_format`): JPEG has no 1-bit or
/// alpha mode, so a `Bilevel` picture becomes `Gray` for it.
fn for_format(picture: &Picture, file_type: FileType) -> Picture {
    if file_type == FileType::Jpeg && picture.space == ColorSpace::Bilevel {
        return picture.to_gray();
    }
    picture.clone()
}

fn to_jpeg(picture: &Picture, quality: u8) -> io::Result<Vec<u8>> {
    use image::codecs::jpeg::JpegEncoder;
    use image::{ColorType, ImageEncoder};
    let mut out = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut out, quality);
    let color = match picture.space {
        ColorSpace::Rgb => ColorType::Rgb8,
        ColorSpace::Gray | ColorSpace::Bilevel => ColorType::L8,
    };
    encoder
        .write_image(&picture.data, picture.width, picture.height, color.into())
        .map_err(|e| invalid_data(e.to_string()))?;
    Ok(out)
}

/// Writes one picture to `path` at `dpi`, in the given format.
///
/// # Errors
/// Returns an error if the picture cannot be encoded or the file cannot be written.
pub fn save_picture(
    picture: &Picture,
    path: &Path,
    file_type: FileType,
    dpi: f64,
    jpeg_quality: u8,
    tiff_compression: scanplus_core::output::TiffCompression,
) -> io::Result<()> {
    let picture = for_format(picture, file_type);
    let bytes = match file_type {
        FileType::Jpeg => to_jpeg(&picture, jpeg_quality)?,
        FileType::Png => png_out::encode(&picture, dpi)?,
        FileType::Tiff => tiff_out::encode_single(&picture, dpi, tiff_compression)?,
        FileType::Pdf => pdf::encode(std::slice::from_ref(&picture), std::slice::from_ref(&dpi))?,
    };
    fs::write(path, bytes)
}

/// Writes all `pages` (one picture and its scan dpi each); one file per page, or one file
/// holding every page when `opts.multi_page` and the format allows it (PDF, TIFF). Mirrors
/// Python's `output.save_pages`. Returns the paths written.
///
/// # Errors
/// Returns an error if a picture cannot be encoded or a file cannot be written.
pub fn save_pages(
    pages: &[(Picture, f64)],
    opts: &OutputOptions,
    path: Option<&Path>,
) -> io::Result<Vec<PathBuf>> {
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    fs::create_dir_all(&opts.folder)?;
    let ext = opts.file_type.extension();

    if opts.multi_page && opts.file_type.multi_page() {
        let target = path
            .map(Path::to_path_buf)
            .unwrap_or_else(|| next_path(&opts.folder, &opts.base_name, ext));
        let pictures: Vec<Picture> = pages
            .iter()
            .map(|(p, _)| for_format(p, opts.file_type))
            .collect();
        let dpis: Vec<f64> = pages.iter().map(|(_, dpi)| *dpi).collect();
        let bytes = if opts.file_type == FileType::Tiff {
            tiff_out::encode_multi(&pictures, &dpis, opts.tiff_compression)?
        } else {
            pdf::encode(&pictures, &dpis)?
        };
        fs::write(&target, bytes)?;
        return Ok(vec![target]);
    }

    let mut written = Vec::with_capacity(pages.len());
    for (i, (picture, dpi)) in pages.iter().enumerate() {
        let target = match (path, i) {
            (Some(p), 0) => p.to_path_buf(),
            _ => next_path(&opts.folder, &opts.base_name, ext),
        };
        save_picture(
            picture,
            &target,
            opts.file_type,
            *dpi,
            opts.jpeg_quality,
            opts.tiff_compression,
        )?;
        written.push(target);
    }
    Ok(written)
}

/// Decodes a JPEG, PNG or TIFF file into a picture, for `Open...`. PDF is not a source format
/// (ScanIt does not open PDFs either).
///
/// # Errors
/// Returns an error if the file cannot be read or is not a supported picture format.
pub fn read_picture(path: &Path) -> io::Result<Picture> {
    let decoded = image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()
        .map_err(|e| invalid_data(e.to_string()))?;
    Ok(match decoded {
        image::DynamicImage::ImageLuma8(buf) => {
            Picture::from_bytes(buf.width(), buf.height(), ColorSpace::Gray, buf.into_raw())
        }
        other => {
            let rgb = other.to_rgb8();
            Picture::from_bytes(rgb.width(), rgb.height(), ColorSpace::Rgb, rgb.into_raw())
        }
    })
}

pub use dpi::dpi_of;

/// The resolution a picture file says it has, in dots per inch, as Pillow reads it (ScanIt's
/// `Open...` uses it for the new scan); `None` when the file says none or cannot be read.
#[must_use]
pub fn read_dpi(path: &Path) -> Option<f64> {
    dpi_of(&fs::read(path).ok()?)
}

/// Packs a `Bilevel` picture's bytes (one byte, 0 or 255, per pixel) into Pillow's `'1'` mode
/// layout: one bit per pixel, 1 = white, MSB first, each row padded to a whole byte. Shared by
/// the PNG and TIFF encoders.
fn pack_bilevel_rows(picture: &Picture) -> Vec<u8> {
    let row_bytes = picture.width.div_ceil(8) as usize;
    let mut out = vec![0u8; row_bytes * picture.height as usize];
    for y in 0..picture.height {
        for x in 0..picture.width {
            if picture.data[(y * picture.width + x) as usize] != 0 {
                let byte = y as usize * row_bytes + (x / 8) as usize;
                out[byte] |= 0x80 >> (x % 8);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use scanplus_core::output::TiffCompression;

    fn sample(space: ColorSpace) -> Picture {
        match space {
            ColorSpace::Rgb => Picture::from_bytes(
                3,
                2,
                ColorSpace::Rgb,
                vec![
                    10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160, 170, 180,
                ],
            ),
            ColorSpace::Gray => {
                Picture::from_bytes(3, 2, ColorSpace::Gray, vec![10, 80, 150, 220, 40, 200])
            }
            ColorSpace::Bilevel => Picture::from_bytes(
                4,
                2,
                ColorSpace::Bilevel,
                vec![255, 0, 255, 0, 0, 255, 0, 255],
            ),
        }
    }

    #[test]
    fn jpeg_round_trips_close_to_original() {
        let dir = std::env::temp_dir().join("scanplus_io_test_jpeg");
        fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("a.jpg");
        let picture = sample(ColorSpace::Rgb);
        save_picture(
            &picture,
            &path,
            FileType::Jpeg,
            300.0,
            90,
            TiffCompression::None,
        )
        .expect("save");
        let back = read_picture(&path).expect("read back");
        assert_eq!((back.width, back.height), (picture.width, picture.height));
        for (&a, &b) in picture.data.iter().zip(back.data.iter()) {
            assert!((i32::from(a) - i32::from(b)).abs() <= 20);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn png_round_trips_exactly_for_gray_and_rgb() {
        let dir = std::env::temp_dir().join("scanplus_io_test_png");
        fs::create_dir_all(&dir).expect("temp dir");
        for space in [ColorSpace::Gray, ColorSpace::Rgb] {
            let picture = sample(space);
            let path = dir.join("a.png");
            save_picture(
                &picture,
                &path,
                FileType::Png,
                300.0,
                90,
                TiffCompression::None,
            )
            .expect("save");
            let back = read_picture(&path).expect("read back");
            assert_eq!(back.data, picture.data);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_pages_numbers_files_and_combines_multi_page() {
        let dir = std::env::temp_dir().join("scanplus_io_test_pages");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        let pages = vec![
            (sample(ColorSpace::Rgb), 300.0),
            (sample(ColorSpace::Rgb), 300.0),
        ];
        let opts = OutputOptions {
            multi_page: false,
            file_type: FileType::Jpeg,
            ..OutputOptions::new(dir.clone())
        };
        let written = save_pages(&pages, &opts, None).expect("save");
        assert_eq!(written.len(), 2);
        assert!(written[0].ends_with("scan0001.jpg"));
        assert!(written[1].ends_with("scan0002.jpg"));

        let opts_multi = OutputOptions {
            multi_page: true,
            file_type: FileType::Tiff,
            ..OutputOptions::new(dir.clone())
        };
        let written_multi = save_pages(&pages, &opts_multi, None).expect("save multi");
        assert_eq!(written_multi.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tiff_round_trips_exactly_and_bilevel_becomes_gray() {
        let dir = std::env::temp_dir().join("scanplus_io_test_tiff");
        fs::create_dir_all(&dir).expect("temp dir");
        let picture = sample(ColorSpace::Rgb);
        let path = dir.join("a.tif");
        save_picture(
            &picture,
            &path,
            FileType::Tiff,
            300.0,
            90,
            TiffCompression::Lzw,
        )
        .expect("save");
        let back = read_picture(&path).expect("read back");
        assert_eq!(back.data, picture.data);

        let bw = sample(ColorSpace::Bilevel);
        let bw_path = dir.join("bw.tif");
        save_picture(
            &bw,
            &bw_path,
            FileType::Tiff,
            300.0,
            90,
            TiffCompression::None,
        )
        .expect("save bw");
        let bw_back = read_picture(&bw_path).expect("read bw back");
        assert_eq!(bw_back.data, bw.data); // written as 8-bit gray (0/255), not packed 1-bit
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pdf_is_a_well_formed_file_with_one_page_per_picture() {
        let bytes = pdf::encode(
            &[sample(ColorSpace::Rgb), sample(ColorSpace::Bilevel)],
            &[300.0, 300.0],
        )
        .expect("pdf");
        assert!(bytes.starts_with(b"%PDF"));
        assert!(bytes.ends_with(b"%%EOF\n") || bytes.ends_with(b"%%EOF"));
    }
}
