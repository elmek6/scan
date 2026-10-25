//! Compares the demo scanner's full-bed scan with Python's `fake.DemoScanner`. Reads one
//! tagged case per line from stdin, writes one result line per case to stdout.

use std::io::{self, BufRead, Write};

use scanplus_core::model::{ColorMode, ScanRequest};
use scanplus_device::{DemoScanner, Scanner, never_cancelled, no_progress};

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn parse<T: std::str::FromStr>(field: &str, name: &str) -> io::Result<T> {
    field
        .parse()
        .map_err(|_| invalid_data(format!("invalid {name}: {field}")))
}

fn mode_of(field: &str) -> io::Result<ColorMode> {
    match field {
        "color" => Ok(ColorMode::Color),
        "gray" => Ok(ColorMode::Gray),
        other => Err(invalid_data(format!("invalid mode: {other}"))),
    }
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn run_case(fields: &[&str]) -> io::Result<String> {
    let dpi: u32 = parse(fields[0], "dpi")?;
    let mode = mode_of(fields[1])?;
    let scanner = DemoScanner::default();
    let request = ScanRequest::new(dpi, mode);
    let images = scanner
        .scan(request, &mut |p| no_progress(p), &never_cancelled)
        .map_err(|e| invalid_data(format!("{e:?}")))?;
    let image = &images[0];
    Ok(format!(
        "{}x{} {}",
        image.width,
        image.height,
        hex(&image.data[0..image.data.len().min(300)])
    ))
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line?;
        let mut parts = line.split('\t');
        let number = parts
            .next()
            .ok_or_else(|| invalid_data("missing case number"))?;
        let fields: Vec<&str> = parts.collect();
        let result = run_case(&fields)?;
        writeln!(out, "{number}\t{result}")?;
    }
    Ok(())
}
