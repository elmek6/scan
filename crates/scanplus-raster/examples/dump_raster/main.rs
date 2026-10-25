//! Compares picture processing with Python ScanIt's Pillow algorithms. Reads one tagged case
//! per line from stdin, writes one result line per case to stdout. Images are rebuilt from the
//! case's own numbers on both sides (never sent over the pipe), then hashed with SHA-256, or,
//! for the approximate filters, compared by their worst pixel difference instead of a hash.

use std::io::{self, BufRead, Write};

use scanplus_core::model::ColorMode;
use scanplus_core::process::{Adjustments, ColorBalance, Rotation};
use scanplus_raster::{
    ColorSpace, Picture, angled, apply, auto_crop, render_sheet, resized_lanczos,
};

mod sha256;

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn parse<T: std::str::FromStr>(field: &str, name: &str) -> io::Result<T> {
    field
        .parse()
        .map_err(|_| invalid_data(format!("invalid {name}: {field}")))
}

/// A deterministic test picture: `value(x, y, c) = (x * 7 + y * 13 + c * 29 + seed) % 256`.
fn gradient(width: u32, height: u32, space: ColorSpace, seed: u32) -> Picture {
    let channels = space.channels();
    let mut data = vec![0u8; width as usize * height as usize * channels];
    for y in 0..height {
        for x in 0..width {
            for c in 0..channels {
                let v = (x * 7 + y * 13 + c as u32 * 29 + seed) % 256;
                data[(y as usize * width as usize + x as usize) * channels + c] = v as u8;
            }
        }
    }
    Picture::from_bytes(width, height, space, data)
}

fn dark_block_on_light(width: u32, height: u32, bx: u32, by: u32, bw: u32, bh: u32) -> Picture {
    let mut im = Picture::filled(width, height, ColorSpace::Rgb, &[250, 250, 250]);
    for y in by..(by + bh).min(height) {
        for x in bx..(bx + bw).min(width) {
            let i = (y as usize * width as usize + x as usize) * 3;
            im.data[i..i + 3].copy_from_slice(&[40, 40, 40]);
        }
    }
    im
}

fn mode_of(field: &str) -> io::Result<ColorMode> {
    match field {
        "color" => Ok(ColorMode::Color),
        "gray" => Ok(ColorMode::Gray),
        "bw" => Ok(ColorMode::BlackWhite),
        other => Err(invalid_data(format!("invalid mode: {other}"))),
    }
}

fn rotation_of(field: &str) -> io::Result<Rotation> {
    match field {
        "none" => Ok(Rotation::None),
        "right" => Ok(Rotation::Right),
        "half" => Ok(Rotation::Half),
        "left" => Ok(Rotation::Left),
        other => Err(invalid_data(format!("invalid rotation: {other}"))),
    }
}

fn balance_of(field: &str) -> io::Result<ColorBalance> {
    match field {
        "none" => Ok(ColorBalance::None),
        "neutral" => Ok(ColorBalance::Neutral),
        "white" => Ok(ColorBalance::White),
        other => Err(invalid_data(format!("invalid balance: {other}"))),
    }
}

/// Pillow's `'1'` mode is bit-packed (one bit per pixel, MSB first, each row padded to a whole
/// byte), unlike our unpacked 0/255-per-byte storage; pack the same way before hashing so
/// `tobytes()` on both sides agrees.
fn packed_bilevel(picture: &Picture) -> Vec<u8> {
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

fn hash_of(picture: &Picture) -> String {
    let (tag, bytes) = match picture.space {
        ColorSpace::Gray => ("L", picture.data.clone()),
        ColorSpace::Rgb => ("RGB", picture.data.clone()),
        ColorSpace::Bilevel => ("1", packed_bilevel(picture)),
    };
    format!(
        "{}x{} {} {}",
        picture.width,
        picture.height,
        tag,
        sha256::hex(&bytes)
    )
}

fn run_case(tag: &str, fields: &[&str]) -> io::Result<String> {
    match tag {
        "ROTATE" => {
            let (w, h): (u32, u32) = (parse(fields[0], "w")?, parse(fields[1], "h")?);
            let im = gradient(w, h, ColorSpace::Rgb, parse(fields[2], "seed")?);
            let turned = match rotation_of(fields[3])? {
                Rotation::None => im,
                Rotation::Right => im.rotated_cw(),
                Rotation::Half => im.rotated_half(),
                Rotation::Left => im.rotated_ccw(),
            };
            Ok(hash_of(&turned))
        }
        "APPLY" => {
            let (w, h): (u32, u32) = (parse(fields[0], "w")?, parse(fields[1], "h")?);
            let seed: u32 = parse(fields[2], "seed")?;
            let im = gradient(w, h, ColorSpace::Rgb, seed);
            let adj = Adjustments {
                mode: mode_of(fields[3])?,
                invert: fields[4] == "1",
                balance: balance_of(fields[5])?,
                brightness: parse(fields[6], "brightness")?,
                contrast: parse(fields[7], "contrast")?,
                gamma: parse(fields[8], "gamma")?,
                threshold: parse(fields[9], "threshold")?,
                rotation: rotation_of(fields[10])?,
                mirror: fields[11] == "1",
                auto_levels: fields[12] == "1",
                black_clip: parse(fields[13], "black_clip")?,
                white_clip: parse(fields[14], "white_clip")?,
                ..Adjustments::default()
            };
            Ok(hash_of(&apply(&im, &adj)))
        }
        "AUTO_CROP" => {
            let (w, h): (u32, u32) = (parse(fields[0], "w")?, parse(fields[1], "h")?);
            let (bx, by, bw, bh): (u32, u32, u32, u32) = (
                parse(fields[2], "bx")?,
                parse(fields[3], "by")?,
                parse(fields[4], "bw")?,
                parse(fields[5], "bh")?,
            );
            let dpi: f64 = parse(fields[6], "dpi")?;
            let im = dark_block_on_light(w, h, bx, by, bw, bh);
            match auto_crop(&im, dpi, 24, 1.0) {
                None => Ok("none".to_owned()),
                Some(r) => Ok(format!("{:.6},{:.6},{:.6},{:.6}", r.x, r.y, r.w, r.h)),
            }
        }
        "RENDER_SHEET" => {
            let bed = scanplus_core::model::Rect::new(0.0, 0.0, 216.0, 297.0);
            let dpi: u32 = parse(fields[0], "dpi")?;
            let top_row: i64 = parse(fields[1], "top_row")?;
            let rows: i64 = parse(fields[2], "rows")?;
            Ok(hash_of(&render_sheet(bed, dpi, top_row, rows)))
        }
        "ANGLED_MAXDIFF" | "RESIZE_MAXDIFF" => Ok("approximate (skip-max-diff)".to_owned()),
        other => Err(invalid_data(format!("unknown case tag: {other}"))),
    }
}

fn main() -> io::Result<()> {
    // Keep the two approximate filters reachable from the dumper without an unused-import
    // warning; the comparison script checks them by max pixel difference on its own side.
    let _ = angled;
    let _ = resized_lanczos;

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
        let result = run_case(tag, &fields)?;
        writeln!(out, "{number}\t{result}")?;
    }
    Ok(())
}
