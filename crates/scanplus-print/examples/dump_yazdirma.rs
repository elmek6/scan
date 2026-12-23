//! Compare print-layout behavior with the Python ScanIt implementation.

use std::fmt::Write as FmtWrite;
use std::io::{self, BufRead, Write};

use scanplus_print::{
    PrintOptions, RangeMode, Scaling, grid, layout, print_pixels, select_pages, size_points,
    with_copies,
};

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn parse<T: std::str::FromStr>(field: &str, name: &str) -> io::Result<T> {
    field
        .parse()
        .map_err(|_| invalid_data(format!("invalid {name}: {field}")))
}

fn parse_pair(field: &str, name: &str) -> io::Result<(f64, f64)> {
    let (first, second) = field
        .split_once(',')
        .ok_or_else(|| invalid_data(format!("missing pair for {name}")))?;
    Ok((parse(first, name)?, parse(second, name)?))
}

fn parse_sizes(field: &str) -> io::Result<Vec<(f64, f64)>> {
    if field.is_empty() || field == "-" {
        return Ok(Vec::new());
    }
    field
        .split('|')
        .map(|size| parse_pair(size, "size"))
        .collect()
}

fn parse_indices(field: &str) -> io::Result<Vec<usize>> {
    if field.is_empty() || field == "-" {
        return Ok(Vec::new());
    }
    field
        .split(',')
        .map(|index| parse(index, "scan index"))
        .collect()
}

fn parse_scaling(field: &str) -> io::Result<Scaling> {
    match field {
        "fit" => Ok(Scaling::Fit),
        "none" => Ok(Scaling::None),
        "shrink" => Ok(Scaling::Shrink),
        _ => field
            .strip_prefix("zoom:")
            .ok_or_else(|| invalid_data(format!("invalid scaling: {field}")))
            .and_then(|zoom| parse(zoom, "zoom"))
            .map(Scaling::Zoom),
    }
}

fn format_pages(output: &mut String, pages: &[usize]) -> std::fmt::Result {
    for (index, page) in pages.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        write!(output, "{page}")?;
    }
    Ok(())
}

fn format_sheets(output: &mut String, sheets: &[scanplus_print::Sheet]) -> std::fmt::Result {
    for (sheet_index, sheet) in sheets.iter().enumerate() {
        if sheet_index > 0 {
            output.push('/');
        }
        for (placement_index, placement) in sheet.placements.iter().enumerate() {
            if placement_index > 0 {
                output.push(',');
            }
            let (x, y, width, height) = placement.rect;
            write!(
                output,
                "{}@{x:.6},{y:.6},{width:.6},{height:.6},{}:{:.6}",
                placement.page, placement.rotation, placement.scale
            )?;
        }
    }
    Ok(())
}

fn run_case(fields: &[&str]) -> io::Result<String> {
    if fields.len() != 23 {
        return Err(invalid_data(format!(
            "expected 23 fields, received {}",
            fields.len()
        )));
    }
    let id = fields[0];
    let count: usize = parse(fields[1], "scan count")?;
    let range_mode = match fields[2] {
        "all" => RangeMode::All,
        "ticked" => RangeMode::Ticked,
        "current" => RangeMode::Current,
        "range" => RangeMode::Range,
        other => return Err(invalid_data(format!("invalid range mode: {other}"))),
    };
    let current = if fields[3] == "-" {
        None
    } else {
        Some(parse(fields[3], "current scan")?)
    };
    let ticked = parse_indices(fields[4])?;
    let sizes = parse_sizes(fields[16])?;
    let pixels = parse_sizes(fields[17])?;
    if sizes.len() != count || pixels.len() != count {
        return Err(invalid_data("scan count differs from provided sizes"));
    }
    let printable = {
        let (x, y) = parse_pair(fields[15], "printable origin")?;
        let (width, height) = parse_pair(fields[18], "printable size")?;
        (x, y, width, height)
    };
    let position = if fields[14] == "-" {
        None
    } else {
        Some(parse_pair(fields[14], "position")?)
    };
    let options = PrintOptions {
        range_mode,
        first: parse(fields[5], "first scan")?,
        last: parse(fields[6], "last scan")?,
        reverse: parse(fields[7], "reverse flag")?,
        rulers: parse(fields[13], "rulers flag")?,
        scaling: parse_scaling(fields[8])?,
        per_sheet: parse(fields[9], "scans per sheet")?,
        rotate: parse(fields[10], "rotation")?,
        auto_rotate: parse(fields[11], "auto-rotate flag")?,
        auto_center: parse(fields[12], "auto-center flag")?,
        position,
        copies: parse(fields[19], "copies")?,
        collate: parse(fields[20], "collate flag")?,
        // ScanIt has no odd / even choice
        ..PrintOptions::default()
    };
    let dpi: f64 = parse(fields[21], "device resolution")?;
    let source_dpi: f64 = parse(fields[22], "source resolution")?;
    let selected = select_pages(count, current, &ticked, options);
    let (columns, rows) = grid(options.per_sheet, printable.2, printable.3)
        .map_err(|error| invalid_data(error.to_string()))?;
    let sheets = layout(&sizes, &selected, printable, options)
        .map_err(|error| invalid_data(error.to_string()))?;
    let copies = with_copies(&sheets, options);

    let mut output = String::new();
    write!(output, "{id}|sel=").map_err(|_| invalid_data("format output"))?;
    format_pages(&mut output, &selected).map_err(|_| invalid_data("format pages"))?;
    write!(output, "|grid={columns},{rows}|sheets=").map_err(|_| invalid_data("format grid"))?;
    format_sheets(&mut output, &sheets).map_err(|_| invalid_data("format sheets"))?;
    output.push_str("|copies=");
    format_sheets(&mut output, &copies).map_err(|_| invalid_data("format copies"))?;
    output.push_str("|pixels=");
    for (index, placement) in sheets
        .iter()
        .flat_map(|sheet| sheet.placements.iter())
        .enumerate()
    {
        if index > 0 {
            output.push(',');
        }
        let pixel_size = pixels
            .get(placement.page)
            .copied()
            .ok_or_else(|| invalid_data("placement has no pixel size"))?;
        let rendered = print_pixels(*placement, (pixel_size.0 as u32, pixel_size.1 as u32), dpi);
        write!(output, "{}x{}", rendered.0, rendered.1)
            .map_err(|_| invalid_data("format pixel size"))?;
    }
    output.push_str("|sizes=");
    for (index, pixel_size) in pixels.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        let size = size_points((pixel_size.0 as u32, pixel_size.1 as u32), source_dpi);
        write!(output, "{:.6}x{:.6}", size.0, size.1)
            .map_err(|_| invalid_data("format source size"))?;
    }
    output.push_str("|mm=");
    for (index, sheet) in sheets.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        let first = sheet.placements.first();
        if let Some(placement) = first {
            write!(output, "{}", scanplus_print::fmt_mm(placement.rect.2))
                .map_err(|_| invalid_data("format millimetres"))?;
        }
    }
    Ok(output)
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line?;
        let fields: Vec<_> = line.split('\t').collect();
        let result = run_case(&fields)?;
        writeln!(stdout, "{result}")?;
    }
    Ok(())
}
