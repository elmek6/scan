//! Writes one picture file per case to a temp directory and prints its path, so
//! `tools/karsilastir_io.py` can open it with Pillow and compare pixels and dpi. Reads one
//! tagged case per line from stdin.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use scanplus_core::output::TiffCompression;
use scanplus_io::save_picture;
use scanplus_raster::{ColorSpace, Picture};

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn parse<T: std::str::FromStr>(field: &str, name: &str) -> io::Result<T> {
    field
        .parse()
        .map_err(|_| invalid_data(format!("invalid {name}: {field}")))
}

fn gradient(width: u32, height: u32, space: ColorSpace, seed: u32) -> Picture {
    let channels = space.channels();
    let mut data = vec![0u8; width as usize * height as usize * channels];
    for y in 0..height {
        for x in 0..width {
            for c in 0..channels {
                let v = (x * 7 + y * 13 + c as u32 * 29 + seed) % 256;
                let v = if space == ColorSpace::Bilevel {
                    if v >= 128 { 255 } else { 0 }
                } else {
                    v
                };
                data[(y as usize * width as usize + x as usize) * channels + c] = v as u8;
            }
        }
    }
    Picture::from_bytes(width, height, space, data)
}

fn space_of(field: &str) -> io::Result<ColorSpace> {
    match field {
        "gray" => Ok(ColorSpace::Gray),
        "rgb" => Ok(ColorSpace::Rgb),
        "bw" => Ok(ColorSpace::Bilevel),
        other => Err(invalid_data(format!("invalid space: {other}"))),
    }
}

fn run_case(
    number: &str,
    tag: &str,
    fields: &[&str],
    dir: &std::path::Path,
) -> io::Result<PathBuf> {
    let (w, h): (u32, u32) = (parse(fields[0], "w")?, parse(fields[1], "h")?);
    let seed: u32 = parse(fields[2], "seed")?;
    let space = space_of(fields[3])?;
    let dpi: f64 = parse(fields[4], "dpi")?;
    let picture = gradient(w, h, space, seed);
    let (file_type, ext) = match tag {
        "PNG" => (scanplus_core::output::FileType::Png, "png"),
        "TIFF_NONE" => (scanplus_core::output::FileType::Tiff, "tif"),
        "TIFF_LZW" => (scanplus_core::output::FileType::Tiff, "tif"),
        "JPEG" => (scanplus_core::output::FileType::Jpeg, "jpg"),
        other => return Err(invalid_data(format!("unknown case tag: {other}"))),
    };
    let compression = if tag == "TIFF_LZW" {
        TiffCompression::Lzw
    } else {
        TiffCompression::None
    };
    let path = dir.join(format!("case{number}.{ext}"));
    save_picture(&picture, &path, file_type, dpi, 90, compression)?;
    Ok(path)
}

fn main() -> io::Result<()> {
    let dir = std::env::temp_dir().join("scanplus_karsilastir_io");
    std::fs::create_dir_all(&dir)?;
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line?;
        let mut parts = line.split('\t');
        let number = parts
            .next()
            .ok_or_else(|| invalid_data("missing case number"))?;
        let tag = parts.next().ok_or_else(|| invalid_data("missing tag"))?;
        let fields: Vec<&str> = parts.collect();
        let path = run_case(number, tag, &fields, &dir)?;
        writeln!(out, "{number}\t{}", path.display())?;
    }
    Ok(())
}
